//! Adaptador de Niri: lee el flujo de eventos de su socket y lo traduce al modelo común.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::AtomicU32;

use serde::Deserialize;
use serde_json::{Value, json};

use super::{Env, Keyboard, Output, State, Window, Workspace};

#[derive(Deserialize)]
struct NiriWorkspace {
    id: u64,
    idx: u32,
    name: Option<String>,
    output: Option<String>,
    is_active: bool,
    is_focused: bool,
}

#[derive(Deserialize)]
struct NiriWindow {
    id: u64,
    title: Option<String>,
    app_id: Option<String>,
    workspace_id: Option<u64>,
    is_focused: bool,
}

#[derive(Deserialize)]
struct NiriLayouts {
    names: Vec<String>,
    current_idx: usize,
}

/// Eventos de Niri que cambian lo que muestra la barra.
#[derive(Deserialize)]
enum Event {
    WorkspacesChanged { workspaces: Vec<NiriWorkspace> },
    WorkspaceActivated { id: u64, focused: bool },
    WindowsChanged { windows: Vec<NiriWindow> },
    WindowOpenedOrChanged { window: NiriWindow },
    WindowClosed { id: u64 },
    WindowFocusChanged { id: Option<u64> },
    KeyboardLayoutsChanged { keyboard_layouts: NiriLayouts },
    KeyboardLayoutSwitched { idx: usize },
}

/// Copia local de los espacios y ventanas de Niri.
#[derive(Default)]
pub struct Niri {
    workspaces: Vec<NiriWorkspace>,
    windows: BTreeMap<u64, NiriWindow>,
    keyboard: Option<Keyboard>,
}

impl Niri {
    /// Aplica un evento; devuelve true si cambió el estado. Los desconocidos se ignoran.
    pub fn apply(&mut self, event: &Value) -> bool {
        let Ok(event) = Event::deserialize(event) else {
            return false;
        };
        let before = self.state();
        match event {
            Event::WorkspacesChanged { workspaces } => self.workspaces = workspaces,
            Event::WorkspaceActivated { id, focused } => self.activate(id, focused),
            Event::WindowsChanged { windows } => {
                self.windows = windows.into_iter().map(|w| (w.id, w)).collect();
            }
            Event::WindowOpenedOrChanged { window } => {
                if window.is_focused {
                    self.focus_window(None);
                }
                self.windows.insert(window.id, window);
            }
            Event::WindowClosed { id } => {
                self.windows.remove(&id);
            }
            Event::WindowFocusChanged { id } => self.focus_window(id),
            Event::KeyboardLayoutsChanged { keyboard_layouts } => {
                self.keyboard = Some(Keyboard {
                    layouts: keyboard_layouts.names,
                    current: keyboard_layouts.current_idx,
                });
            }
            Event::KeyboardLayoutSwitched { idx } => {
                if let Some(keyboard) = &mut self.keyboard {
                    keyboard.current = idx;
                }
            }
        }
        self.state() != before
    }

    pub fn state(&self) -> State {
        let mut sorted: Vec<&NiriWorkspace> = self.workspaces.iter().collect();
        sorted.sort_by_key(|w| w.idx);

        let mut outputs: BTreeMap<&str, Output> = BTreeMap::new();
        for ws in sorted {
            // Sin monitor conectado, Niri manda `output: null`: no hay barra donde mostrarlo.
            let Some(name) = ws.output.as_deref() else {
                continue;
            };
            let output = outputs.entry(name).or_insert_with(|| Output {
                output: name.to_string(),
                ..Output::default()
            });
            output.focused |= ws.is_focused;
            output.workspaces.push(Workspace {
                id: ws.id.to_string(),
                index: ws.idx,
                name: ws.name.clone().unwrap_or_else(|| ws.idx.to_string()),
                active: ws.is_active,
                occupied: self.windows.values().any(|w| w.workspace_id == Some(ws.id)),
            });
        }

        State {
            outputs: outputs.into_values().collect(),
            window: self
                .windows
                .values()
                .find(|w| w.is_focused)
                .map(|w| Window {
                    app_id: w.app_id.clone().unwrap_or_default(),
                    title: w.title.clone().unwrap_or_default(),
                }),
            keyboard: self.keyboard.clone(),
            rounding: None,
        }
    }

    fn activate(&mut self, id: u64, focused: bool) {
        let Some(output) = self
            .workspaces
            .iter()
            .find(|w| w.id == id)
            .map(|w| w.output.clone())
        else {
            return;
        };
        for ws in &mut self.workspaces {
            if ws.output == output {
                ws.is_active = ws.id == id;
            }
            if focused {
                ws.is_focused = ws.id == id;
            }
        }
    }

    fn focus_window(&mut self, id: Option<u64>) {
        for window in self.windows.values_mut() {
            window.is_focused = Some(window.id) == id;
        }
    }
}

/// Escucha el flujo de eventos y entrega cada estado nuevo. Vuelve con Ok cuando `emit`
/// devuelve false; si no, solo con error (también si Niri cierra la conexión), para que
/// quien llama reconecte. Niri no usa `count`: sus espacios son dinámicos.
pub fn watch(env: &Env, _count: &AtomicU32, emit: &mut dyn FnMut(State) -> bool) -> io::Result<()> {
    let mut reader = request(env, &json!("EventStream"))?;
    let mut niri = Niri::default();
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Niri cerró la conexión",
            ));
        }
        if let Ok(event) = serde_json::from_str(&line)
            && niri.apply(&event)
            && !emit(niri.state())
        {
            return Ok(());
        }
    }
}

/// Enfoca el espacio con ese id de Niri.
pub fn focus(env: &Env, id: &str) -> io::Result<()> {
    let id: u64 = id.parse().map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("id de espacio inválido: {id}"),
        )
    })?;
    let action = json!({"Action":{"FocusWorkspace":{"reference":{"Id":id}}}});
    request(env, &action).map(drop)
}

/// Pasa a la próxima distribución del teclado.
pub(crate) fn switch_layout(env: &Env) -> io::Result<()> {
    let action = json!({"Action":{"SwitchLayout":{"layout":"Next"}}});
    request(env, &action).map(drop)
}

/// Abre una conexión, manda un pedido y comprueba que Niri conteste `Ok`.
pub(crate) fn request(env: &Env, message: &Value) -> io::Result<BufReader<UnixStream>> {
    let path = env
        .get("NIRI_SOCKET")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "falta NIRI_SOCKET"))?;
    let mut stream = UnixStream::connect(path)?;
    stream.write_all(format!("{message}\n").as_bytes())?;

    let mut reader = BufReader::new(stream);
    let mut reply = String::new();
    reader.read_line(&mut reply)?;
    if serde_json::from_str::<Value>(&reply).is_ok_and(|r| r.get("Ok").is_some()) {
        Ok(reader)
    } else {
        Err(io::Error::other(format!(
            "Niri rechazó el pedido: {}",
            reply.trim()
        )))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const EVENTS: &str = include_str!("../../tests/fixtures/niri/events.jsonl");

    fn after(n: usize) -> State {
        let mut niri = Niri::default();
        for line in EVENTS.lines().take(n) {
            niri.apply(&serde_json::from_str::<Value>(line).unwrap());
        }
        niri.state()
    }

    fn indexes(o: &Output) -> Vec<u32> {
        o.workspaces.iter().map(|w| w.index).collect()
    }

    fn flags(o: &Output, f: fn(&Workspace) -> bool) -> Vec<u32> {
        o.workspaces
            .iter()
            .filter(|w| f(w))
            .map(|w| w.index)
            .collect()
    }

    fn window(app_id: &str, title: &str) -> Option<Window> {
        Some(Window {
            app_id: app_id.into(),
            title: title.into(),
        })
    }

    #[test]
    fn after_first_two() {
        let state = after(2);
        let [dp, hdmi] = &state.outputs[..] else {
            panic!("se esperaban 2 salidas: {state:?}");
        };
        assert_eq!(
            (dp.output.as_str(), hdmi.output.as_str()),
            ("DP-1", "HDMI-A-1")
        );
        assert!(dp.focused && !hdmi.focused);
        assert_eq!(indexes(dp), [1, 2]);
        assert_eq!(indexes(hdmi), [1]);
        let names: Vec<_> = dp.workspaces.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, ["1", "web"]);
        let ids: Vec<_> = dp.workspaces.iter().map(|w| w.id.as_str()).collect();
        assert_eq!(ids, ["5", "6"]);
        assert_eq!(flags(dp, |w| w.active), [1]);
        assert_eq!(flags(dp, |w| w.occupied), [1]);
        assert_eq!(state.window, window("kitty", "~"));
    }

    #[test]
    fn after_all() {
        let state = after(usize::MAX);
        let dp = &state.outputs[0];
        assert_eq!(flags(dp, |w| w.active), [2]);
        assert_eq!(flags(dp, |w| w.occupied), [2]);
        assert_eq!(flags(&state.outputs[1], |w| w.active), [1]);
        assert_eq!(state.window, window("firefox", "Smooty"));
    }

    #[test]
    fn unknown_event_ignored() {
        assert!(!Niri::default().apply(&json!({"KeyboardLayoutsChanged":{}})));
    }

    #[test]
    fn niri_layout_events() {
        let mut niri = Niri::default();
        assert_eq!(niri.state().keyboard, None);
        let switched = |idx: u8| json!({"KeyboardLayoutSwitched":{"idx":idx}});
        // Sin la lista todavía no hay a qué cambiar.
        assert!(!niri.apply(&switched(1)));

        assert!(
            niri.apply(&json!({"KeyboardLayoutsChanged":{"keyboard_layouts":
            {"names":["Spanish","English (US)"],"current_idx":0}}}))
        );
        let expected = |current| {
            Some(Keyboard {
                layouts: vec!["Spanish".into(), "English (US)".into()],
                current,
            })
        };
        assert_eq!(niri.state().keyboard, expected(0));

        assert!(niri.apply(&switched(1)));
        assert_eq!(niri.state().keyboard, expected(1));
        assert!(!niri.apply(&switched(1)));
    }
}
