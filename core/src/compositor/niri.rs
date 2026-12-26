//! Adaptador de Niri: lee el flujo de eventos de su socket y lo traduce al modelo común.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::AtomicU32;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use super::{Env, Keyboard, Output, State, Toplevel, Window, Workspace};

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
    /// Desde Niri 25.08.
    #[serde(default)]
    layout: Option<NiriLayout>,
    /// Cuándo tuvo el foco por última vez (desde Niri 25.08).
    #[serde(default)]
    focus_timestamp: Option<Timestamp>,
}

/// Lo que se usa del lugar de una ventana.
#[derive(Deserialize, Clone, Copy)]
struct NiriLayout {
    /// El tamaño de su tesela, con los bordes, en píxeles lógicos.
    tile_size: (f64, f64),
}

/// Un momento del reloj monótono de Niri.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Timestamp {
    secs: u64,
    nanos: u32,
}

#[derive(Deserialize)]
struct NiriLayouts {
    names: Vec<String>,
    current_idx: usize,
}

/// Eventos de Niri que cambian lo que muestra la barra.
#[derive(Deserialize)]
enum Event {
    WorkspacesChanged {
        workspaces: Vec<NiriWorkspace>,
    },
    WorkspaceActivated {
        id: u64,
        focused: bool,
    },
    WindowsChanged {
        windows: Vec<NiriWindow>,
    },
    WindowOpenedOrChanged {
        window: NiriWindow,
    },
    WindowClosed {
        id: u64,
    },
    WindowFocusChanged {
        id: Option<u64>,
    },
    WindowFocusTimestampChanged {
        id: u64,
        focus_timestamp: Option<Timestamp>,
    },
    WindowLayoutsChanged {
        changes: Vec<(u64, NiriLayout)>,
    },
    KeyboardLayoutsChanged {
        keyboard_layouts: NiriLayouts,
    },
    KeyboardLayoutSwitched {
        idx: usize,
    },
}

/// Copia local de los espacios y ventanas de Niri.
#[derive(Default)]
pub struct Niri {
    workspaces: Vec<NiriWorkspace>,
    windows: BTreeMap<u64, NiriWindow>,
    keyboard: Option<Keyboard>,
    /// El tamaño lógico de cada monitor, para saber si una ventana lo ocupa entero.
    outputs: BTreeMap<String, (f64, f64)>,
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
            Event::WindowFocusTimestampChanged {
                id,
                focus_timestamp,
            } => {
                if let Some(window) = self.windows.get_mut(&id) {
                    window.focus_timestamp = focus_timestamp;
                }
            }
            Event::WindowLayoutsChanged { changes } => {
                for (id, layout) in changes {
                    if let Some(window) = self.windows.get_mut(&id) {
                        window.layout = Some(layout);
                    }
                }
            }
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
            windows: Some(self.windows()),
            keyboard: self.keyboard.clone(),
            rounding: None,
        }
    }

    /// Las ventanas, con el número de su espacio en su monitor.
    fn windows(&self) -> Vec<Toplevel> {
        // Del foco más reciente al más viejo; las que nunca lo tuvieron, al final.
        let mut by_use: Vec<&NiriWindow> = self.windows.values().collect();
        by_use.sort_by_key(|w| std::cmp::Reverse(w.focus_timestamp));
        self.windows
            .values()
            .map(|w| {
                let ws = self
                    .workspaces
                    .iter()
                    .find(|ws| Some(ws.id) == w.workspace_id);
                let output = ws.and_then(|ws| ws.output.clone()).unwrap_or_default();
                // Niri no informa la pantalla completa: la tesela ocupa el monitor entero.
                // Una maximizada hasta los bordes ocupa solo el área libre (sin la barra, que
                // reserva su lugar), así que no cuenta; con la barra escondida no se pueden
                // distinguir y también cuenta.
                let size = self.outputs.get(&output);
                let fullscreen = w
                    .layout
                    .zip(size)
                    .is_some_and(|(layout, &(width, height))| {
                        let (w, h) = layout.tile_size;
                        (w - width).abs() < 1.0 && (h - height).abs() < 1.0
                    });
                let rank = by_use.iter().position(|other| other.id == w.id);
                Toplevel {
                    id: w.id.to_string(),
                    app: w.app_id.clone().unwrap_or_default(),
                    title: w.title.clone().unwrap_or_default(),
                    workspace: ws.map(|ws| ws.idx.to_string()).unwrap_or_default(),
                    output,
                    focused: w.is_focused,
                    fullscreen,
                    used: 0,
                    rank: rank.and_then(|r| u32::try_from(r).ok()).unwrap_or(u32::MAX),
                }
            })
            .collect()
    }

    /// Guarda el tamaño lógico de cada monitor de la respuesta a `"Outputs"` (envuelta en
    /// `Ok`, en `Outputs` o el mapa solo).
    pub fn set_outputs(&mut self, reply: &Value) {
        let map = reply
            .pointer("/Ok/Outputs")
            .or_else(|| reply.get("Outputs"))
            .unwrap_or(reply);
        self.outputs = map
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(name, output)| {
                let logical = &output["logical"];
                Some((
                    name.clone(),
                    (logical["width"].as_f64()?, logical["height"].as_f64()?),
                ))
            })
            .collect();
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
    // Los monitores no vienen en el flujo (Niri no tiene un evento para ellos): se leen al
    // conectarse y cuando cambian los espacios (pasa al enchufar o desenchufar uno). Un
    // cambio de escala sin cambio de espacios se ve recién en el próximo. Sin ellos solo
    // falta la pantalla completa.
    let read_outputs = |niri: &mut Niri| {
        if let Ok(reply) = reply(env, &json!("Outputs")) {
            niri.set_outputs(&reply);
        }
    };
    read_outputs(&mut niri);
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Niri cerró la conexión",
            ));
        }
        let Ok(event) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if event.get("WorkspacesChanged").is_some() {
            read_outputs(&mut niri);
        }
        if niri.apply(&event) && !emit(niri.state()) {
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

/// La respuesta de Niri a un pedido (lo que va dentro de `Ok`), con un segundo como mucho.
fn reply(env: &Env, message: &Value) -> io::Result<Value> {
    let path = env
        .get("NIRI_SOCKET")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "falta NIRI_SOCKET"))?;
    let mut stream = UnixStream::connect(path)?;
    stream.set_read_timeout(Some(Duration::from_secs(1)))?;
    stream.write_all(format!("{message}\n").as_bytes())?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    let mut reply: Value = serde_json::from_str(&line)?;
    match reply.get_mut("Ok") {
        Some(ok) => Ok(ok.take()),
        None => Err(io::Error::other(format!(
            "Niri rechazó el pedido: {}",
            line.trim()
        ))),
    }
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

/// Enfoca la ventana con ese id de Niri, cambiando de espacio si hace falta.
pub fn focus_window(env: &Env, id: &str) -> io::Result<()> {
    let id = super::numeric_id(id)?;
    request(env, &json!({"Action":{"FocusWindow":{"id":id}}})).map(drop)
}

/// Le pide a la ventana con ese id de Niri que se cierre.
pub fn close_window(env: &Env, id: &str) -> io::Result<()> {
    let id = super::numeric_id(id)?;
    request(env, &json!({"Action":{"CloseWindow":{"id":id}}})).map(drop)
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

    /// La lista después de las primeras `n` líneas de `windows.jsonl`, con los monitores de
    /// `niri msg -j outputs` (DP-1 girado: 1152 × 2048 lógicos).
    fn windows_after(n: usize) -> Vec<Toplevel> {
        let mut niri = Niri::default();
        niri.set_outputs(
            &serde_json::from_str(include_str!("../../tests/fixtures/display/niri.json")).unwrap(),
        );
        for line in include_str!("../../tests/fixtures/niri/windows.jsonl")
            .lines()
            .take(n)
        {
            niri.apply(&serde_json::from_str::<Value>(line).unwrap());
        }
        niri.state().windows.unwrap()
    }

    fn column<T>(list: &[Toplevel], f: fn(&Toplevel) -> T) -> Vec<T> {
        list.iter().map(f).collect()
    }

    #[test]
    fn windows_with_workspace_and_order() {
        let list = windows_after(2);
        assert_eq!(column(&list, |w| w.id.clone()), ["21", "22", "23", "24"]);
        assert_eq!(
            column(&list, |w| w.app.clone()),
            [
                "kitty",
                "firefox",
                "steam_app_1245620",
                "org.gnome.Calculator"
            ]
        );
        assert_eq!(list[1].title, "Wayland — Mozilla Firefox");
        // El número del espacio en su monitor, no el id de Niri.
        assert_eq!(column(&list, |w| w.workspace.clone()), ["1", "2", "2", "1"]);
        assert!(list.iter().all(|w| w.output == "DP-1"));
        assert_eq!(column(&list, |w| w.focused), [true, false, false, false]);
        // Pantalla completa: la tesela ocupa todo el monitor.
        assert_eq!(column(&list, |w| w.fullscreen), [false, false, true, false]);
        // Del foco más reciente al más viejo; la que nunca tuvo el foco, al final.
        assert_eq!(column(&list, |w| w.rank), [0, 2, 1, 3]);
    }

    #[test]
    fn windows_follow_focus_layout_and_close() {
        let list = windows_after(usize::MAX);
        assert_eq!(column(&list, |w| w.id.clone()), ["21", "22", "23"]);
        assert_eq!(column(&list, |w| w.focused), [false, true, false]);
        assert_eq!(column(&list, |w| w.fullscreen), [false, true, false]);
        assert_eq!(column(&list, |w| w.rank), [1, 0, 2]);
    }

    #[test]
    fn maximized_to_edges_is_not_fullscreen() {
        // Maximizada hasta los bordes ocupa el área libre: el monitor sin la barra (40 px).
        let mut niri = Niri::default();
        niri.set_outputs(&json!({"DP-1": {"logical": {"width": 1152, "height": 2048}}}));
        niri.apply(
            &json!({"WorkspacesChanged": {"workspaces": [{"id": 1, "idx": 1,
            "name": null, "output": "DP-1", "is_active": true, "is_focused": true}]}}),
        );
        niri.apply(
            &json!({"WindowsChanged": {"windows": [{"id": 3, "title": "x",
            "app_id": "mpv", "workspace_id": 1, "is_focused": true,
            "layout": {"tile_size": [1152.0, 2008.0]}}]}}),
        );
        assert!(!niri.state().windows.unwrap()[0].fullscreen);
    }

    #[test]
    fn windows_without_outputs_or_layout() {
        // Sin los monitores (o con un Niri anterior a la 25.08, sin `layout` ni
        // `focus_timestamp`) la lista va igual, sin pantalla completa.
        let mut niri = Niri::default();
        for line in EVENTS.lines() {
            niri.apply(&serde_json::from_str::<Value>(line).unwrap());
        }
        let list = niri.state().windows.unwrap();
        assert_eq!(column(&list, |w| w.id.clone()), ["12"]);
        assert_eq!(column(&list, |w| w.workspace.clone()), ["2"]);
        assert!(list.iter().all(|w| !w.fullscreen));
        assert_eq!(Niri::default().state().windows, Some(vec![]));
    }

    #[test]
    fn watch_reads_outputs_and_events() {
        use std::io::{BufRead, Write};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("niri.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        // Un Niri de mentira: el flujo de `windows.jsonl` y, en otra conexión, los monitores.
        let server = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for _ in 0..3 {
                let (stream, _) = listener.accept().unwrap();
                let mut reader = std::io::BufReader::new(stream);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let mut stream = reader.into_inner();
                asked.push(line.trim().to_string());
                if line.contains("EventStream") {
                    stream.write_all(b"{\"Ok\":\"Handled\"}\n").unwrap();
                    for event in include_str!("../../tests/fixtures/niri/windows.jsonl").lines() {
                        stream.write_all(format!("{event}\n").as_bytes()).unwrap();
                    }
                } else {
                    let outputs = include_str!("../../tests/fixtures/display/niri.json");
                    let reply =
                        format!("{{\"Ok\":{{\"Outputs\":{}}}}}\n", outputs.replace('\n', ""));
                    stream.write_all(reply.as_bytes()).unwrap();
                }
            }
            asked
        });
        let env = Env::from([("NIRI_SOCKET".to_string(), path.display().to_string())]);
        let mut states = Vec::new();
        // Niri cierra el flujo al final: `watch` vuelve con un error para reconectarse.
        assert!(
            watch(&env, &AtomicU32::new(5), &mut |state| {
                states.push(state);
                true
            })
            .is_err()
        );
        // Los monitores, al conectarse y otra vez con los espacios.
        assert_eq!(
            server.join().unwrap(),
            ["\"EventStream\"", "\"Outputs\"", "\"Outputs\""]
        );
        let list = states.last().unwrap().windows.clone().unwrap();
        assert_eq!(column(&list, |w| w.fullscreen), [false, true, false]);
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
