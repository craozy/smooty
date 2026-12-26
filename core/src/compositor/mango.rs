//! Adaptador de Mango.
//!
//! `MANGO_INSTANCE_SIGNATURE` es la ruta del socket. Cada flujo `watch ...` usa su propia
//! conexión y manda un JSON por línea: primero el estado actual y después cada cambio.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::Value;

use super::{Env, Keyboard, Output, State, Toplevel, Window, Workspace, fill_numbered};

const STREAMS: [&str; 4] = [
    "watch all-tags",
    "watch all-clients",
    "watch all-monitors",
    "watch keyboardlayout",
];

/// Lo último que informó Mango por cada flujo.
#[derive(Default)]
pub struct Mango {
    /// Tags de cada monitor, por nombre de salida.
    tags: BTreeMap<String, Vec<Workspace>>,
    window: Option<Window>,
    /// Las ventanas; `None` hasta que llega su flujo.
    windows: Option<Vec<Toplevel>>,
    focused: Option<String>,
    /// Nombre XKB de la distribución en uso; Mango no informa la lista.
    layout: Option<String>,
}

impl Mango {
    pub fn apply_tags(&mut self, msg: &Value) {
        let Some(monitors) = msg["all_tags"].as_array() else {
            return;
        };
        self.tags = monitors
            .iter()
            .filter_map(|m| {
                let output = m["monitor"].as_str()?.to_string();
                let tags = m["tags"].as_array()?.iter().filter_map(tag).collect();
                Some((output, tags))
            })
            .collect();
    }

    pub fn apply_clients(&mut self, msg: &Value) {
        let Some(clients) = msg["clients"].as_array() else {
            return;
        };
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        self.window = clients
            .iter()
            .find(|c| c["is_focused"] == true)
            .map(|c| Window {
                app_id: text(&c["appid"]),
                title: text(&c["title"]),
            });
        self.windows = Some(
            clients
                .iter()
                .filter_map(|c| c["id"].as_u64().map(|id| (id, c)))
                .enumerate()
                .map(|(rank, (id, c))| Toplevel {
                    id: id.to_string(),
                    app: text(&c["appid"]),
                    title: text(&c["title"]),
                    // Con varios tags vale el primero: es el que muestra `focusid`.
                    workspace: c["tags"]
                        .as_array()
                        .filter(|_| c["is_scratchpad"] != true)
                        .and_then(|tags| {
                            tags.iter()
                                .filter_map(Value::as_u64)
                                .filter(|&t| t > 0)
                                .min()
                        })
                        .map(|tag| tag.to_string())
                        .unwrap_or_default(),
                    output: text(&c["monitor"]),
                    focused: c["is_focused"] == true,
                    fullscreen: c["is_fullscreen"] == true,
                    used: 0,
                    // Mango no informa el orden de uso.
                    rank: u32::try_from(rank).unwrap_or(u32::MAX),
                })
                .collect(),
        );
    }

    pub fn apply_monitors(&mut self, msg: &Value) {
        let Some(monitors) = msg["monitors"].as_array() else {
            return;
        };
        self.focused = monitors
            .iter()
            .find(|m| m["active"] == true)
            .and_then(|m| m["name"].as_str())
            .map(str::to_string);
    }

    pub fn apply_keyboard(&mut self, msg: &Value) {
        let Some(layout) = msg["layout"].as_str() else {
            return;
        };
        self.layout = Some(layout.to_string()).filter(|l| !l.is_empty());
    }

    pub fn state(&self, count: u32) -> State {
        State {
            outputs: self
                .tags
                .iter()
                .map(|(output, tags)| Output {
                    output: output.clone(),
                    focused: self.focused.as_ref() == Some(output),
                    workspaces: fill_numbered(tags, count),
                })
                .collect(),
            window: self.window.clone(),
            windows: self.windows.clone(),
            keyboard: self.layout.as_ref().map(|layout| Keyboard {
                layouts: vec![layout.clone()],
                current: 0,
            }),
            rounding: None,
        }
    }
}

fn tag(t: &Value) -> Option<Workspace> {
    let index = u32::try_from(t["index"].as_u64()?).ok()?;
    Some(Workspace {
        id: index.to_string(),
        index,
        name: index.to_string(),
        active: t["is_active"] == true,
        occupied: t["client_count"].as_u64().is_some_and(|n| n > 0),
    })
}

pub(crate) fn socket_path(env: &Env) -> io::Result<&str> {
    env.get("MANGO_INSTANCE_SIGNATURE")
        .map(String::as_str)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "falta MANGO_INSTANCE_SIGNATURE"))
}

fn connect(path: &str, command: &str) -> io::Result<UnixStream> {
    let mut stream = UnixStream::connect(path)?;
    stream.write_all(format!("{command}\n").as_bytes())?;
    Ok(stream)
}

/// Entrega el estado con cada mensaje, desde que llegaron los 4 flujos (quien lo recibe
/// descarta lo repetido). Vuelve con Ok cuando `emit` devuelve false; si no, solo con
/// error: quien llama reconecta.
pub fn watch(env: &Env, count: &AtomicU32, emit: &mut dyn FnMut(State) -> bool) -> io::Result<()> {
    let path = socket_path(env)?;
    let streams = STREAMS
        .iter()
        .map(|command| connect(path, command))
        .collect::<io::Result<Vec<_>>>()?;

    let (tx, rx) = mpsc::channel();
    for (i, stream) in streams.iter().enumerate() {
        let reader = BufReader::new(stream.try_clone()?);
        let tx = tx.clone();
        thread::spawn(move || {
            for line in reader.lines() {
                let failed = line.is_err();
                if tx.send((i, line)).is_err() || failed {
                    return;
                }
            }
            let eof = io::Error::new(io::ErrorKind::UnexpectedEof, "Mango cerró el socket");
            let _ = tx.send((i, Err(eof)));
        });
    }

    let result = follow(&rx, count, emit);
    // Destraba a los hilos que siguen leyendo, para no acumularlos en cada reconexión.
    for stream in &streams {
        let _ = stream.shutdown(Shutdown::Both);
    }
    result
}

fn follow(
    rx: &mpsc::Receiver<(usize, io::Result<String>)>,
    count: &AtomicU32,
    emit: &mut dyn FnMut(State) -> bool,
) -> io::Result<()> {
    let mut mango = Mango::default();
    let mut seen = [false; STREAMS.len()];
    loop {
        let (i, line) = rx.recv().map_err(io::Error::other)?;
        let Ok(msg) = serde_json::from_str::<Value>(&line?) else {
            continue;
        };
        match i {
            0 => mango.apply_tags(&msg),
            1 => mango.apply_clients(&msg),
            2 => mango.apply_monitors(&msg),
            _ => mango.apply_keyboard(&msg),
        }
        seen[i] = true;
        // Hasta tener los 4 flujos no se emite, para no mandar un estado a medias.
        if seen != [true; STREAMS.len()] {
            continue;
        }
        if !emit(mango.state(count.load(Ordering::Relaxed))) {
            return Ok(());
        }
    }
}

/// Muestra el tag `id` en el monitor enfocado.
pub fn focus(env: &Env, id: &str) -> io::Result<()> {
    let n: u32 = id
        .parse()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "tag inválido"))?;
    let command = format!("dispatch view,{n}");
    if dispatch(socket_path(env)?, &command).is_ok() {
        return Ok(());
    }
    // Si el socket no acepta `dispatch`, se prueba con la herramienta de Mango.
    let status = Command::new("mmsg")
        .args(["dispatch", &format!("view,{n}")])
        .envs(env)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("mmsg falló: {status}")))
    }
}

/// Pasa a la próxima distribución del teclado.
pub(crate) fn switch_layout(env: &Env) -> io::Result<()> {
    dispatch(socket_path(env)?, "dispatch switch_keyboard_layout")
}

pub(crate) fn dispatch(path: &str, command: &str) -> io::Result<()> {
    let stream = connect(path, command)?;
    stream.set_read_timeout(Some(Duration::from_millis(500)))?;
    let mut reply = String::new();
    // Sin respuesta se da por aceptado: repetir `view` podría volver al tag anterior.
    let _ = BufReader::new(stream).read_line(&mut reply);
    if rejected(&reply) {
        return Err(io::Error::other(format!("Mango rechazó: {}", reply.trim())));
    }
    Ok(())
}

fn rejected(reply: &str) -> bool {
    match serde_json::from_str::<Value>(reply) {
        Ok(v) => v.get("error").is_some() || v["success"] == false,
        Err(_) => reply.trim_start().starts_with("error"),
    }
}

/// Enfoca la ventana con ese id de Mango, mostrando su tag si hace falta.
pub fn focus_window(env: &Env, id: &str) -> io::Result<()> {
    let id = super::numeric_id(id)?;
    dispatch(socket_path(env)?, &format!("dispatch focusid client,{id}"))
}

/// Le pide a la ventana con ese id de Mango que se cierre.
pub fn close_window(env: &Env, id: &str) -> io::Result<()> {
    let id = super::numeric_id(id)?;
    dispatch(
        socket_path(env)?,
        &format!("dispatch killclient client,{id}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    fn loaded() -> Mango {
        let mut m = Mango::default();
        m.apply_tags(&json(include_str!("../../tests/fixtures/mango/tags.json")));
        m.apply_clients(&json(include_str!(
            "../../tests/fixtures/mango/clients.json"
        )));
        m
    }

    fn indices(o: &Output, pred: fn(&Workspace) -> bool) -> Vec<u32> {
        o.workspaces
            .iter()
            .filter(|w| pred(w))
            .map(|w| w.index)
            .collect()
    }

    #[test]
    fn state_two_monitors() {
        let mut m = loaded();
        m.apply_monitors(&json(include_str!(
            "../../tests/fixtures/mango/monitors.json"
        )));
        let state = m.state(5);
        let [dp, hdmi] = &state.outputs[..] else {
            panic!("se esperaban 2 salidas: {:?}", state.outputs);
        };

        assert_eq!(dp.output, "DP-1");
        assert!(dp.focused);
        assert_eq!(indices(dp, |_| true), [1, 2, 3, 4, 5, 8]);
        assert_eq!(indices(dp, |w| w.active), [2]);
        assert_eq!(indices(dp, |w| w.occupied), [1, 8]);
        assert!(
            dp.workspaces
                .iter()
                .all(|w| w.id == w.index.to_string() && w.name == w.id)
        );

        assert_eq!(hdmi.output, "HDMI-A-1");
        assert!(!hdmi.focused);
        assert_eq!(indices(hdmi, |_| true), [1, 2, 3, 4, 5]);
        assert_eq!(indices(hdmi, |w| w.active), [1]);
        assert_eq!(indices(hdmi, |w| w.occupied), [1]);

        assert_eq!(
            state.window,
            Some(Window {
                app_id: "kitty".into(),
                title: "~".into()
            })
        );
    }

    #[test]
    fn state_before_monitors() {
        let state = loaded().state(5);
        assert_eq!(state.outputs.len(), 2);
        assert!(state.outputs.iter().all(|o| !o.focused));
    }

    #[test]
    fn windows_from_all_clients() {
        let mut m = Mango::default();
        m.apply_clients(&json(include_str!(
            "../../tests/fixtures/mango/all-clients.json"
        )));
        let list = m.state(5).windows.unwrap();
        let field = |f: fn(&Toplevel) -> String| list.iter().map(f).collect::<Vec<_>>();
        assert_eq!(field(|w| w.id.clone()), ["375", "376", "380", "382"]);
        assert_eq!(
            field(|w| w.app.clone()),
            [
                "kitty",
                "firefox",
                "steam_app_1245620",
                "org.gnome.Calculator"
            ]
        );
        assert_eq!(list[2].title, "ELDEN RING™");
        // Con varios tags vale el primero, como al enfocarla; la del scratchpad no está en uno.
        assert_eq!(field(|w| w.workspace.clone()), ["1", "1", "8", ""]);
        assert_eq!(
            field(|w| w.output.clone()),
            ["DP-1", "HDMI-A-1", "DP-1", "DP-1"]
        );
        assert_eq!(
            list.iter().map(|w| w.focused).collect::<Vec<_>>(),
            [true, false, false, false]
        );
        assert_eq!(
            list.iter().map(|w| w.fullscreen).collect::<Vec<_>>(),
            [false, false, true, false]
        );
        // Mango no informa el orden de uso: vale el de la lista.
        assert_eq!(
            list.iter().map(|w| w.rank).collect::<Vec<_>>(),
            [0, 1, 2, 3]
        );
        assert_eq!(
            m.state(5).window,
            Some(Window {
                app_id: "kitty".into(),
                title: "~/smooty".into()
            })
        );
    }

    #[test]
    fn tag_zero_is_not_a_workspace() {
        // El tag 0 no existe (Mango lo usa para la vista general): no es un número de espacio.
        let mut m = Mango::default();
        m.apply_clients(&json(
            r#"{"clients":[{"id":5,"appid":"a","title":"","tags":[0]},
                {"id":6,"appid":"b","title":"","tags":[0,4]}]}"#,
        ));
        let list = m.state(5).windows.unwrap();
        assert_eq!(list[0].workspace, "");
        assert_eq!(list[1].workspace, "4");
    }

    #[test]
    fn windows_before_the_clients_stream() {
        // Hasta que llega el flujo de las ventanas no hay lista.
        assert_eq!(Mango::default().state(5).windows, None);
        // Un Mango que no manda tags ni monitor: la lista va igual, sin espacio.
        let list = loaded().state(5).windows.unwrap();
        assert_eq!(list.len(), 2);
        assert!(
            list.iter()
                .all(|w| w.workspace.is_empty() && w.output.is_empty())
        );
    }

    #[test]
    fn rejected_only_on_explicit_failure() {
        assert!(rejected(r#"{"error":"unknown command"}"#));
        assert!(rejected(r#"{"success":false}"#));
        assert!(rejected("error: unknown command"));
        assert!(!rejected(r#"{"success":true}"#));
        assert!(!rejected(""));
    }

    #[test]
    fn mango_keyboard_from_layout_stream() {
        let mut m = Mango::default();
        assert_eq!(m.state(5).keyboard, None);
        m.apply_keyboard(&json(r#"{"layout":"Spanish"}"#));
        assert_eq!(
            m.state(5).keyboard,
            Some(Keyboard {
                layouts: vec!["Spanish".into()],
                current: 0
            })
        );
        m.apply_keyboard(&json(r#"{"layout":""}"#));
        assert_eq!(m.state(5).keyboard, None);
    }
}
