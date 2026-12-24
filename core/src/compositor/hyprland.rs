//! Adaptador de Hyprland.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::Value;

use super::{Env, Keyboard, Output, State, Window, Workspace, fill_numbered, layout_name};

/// Eventos de `.socket2.sock` que pueden cambiar el estado.
const EVENTS: [&str; 25] = [
    "workspace",
    "workspacev2",
    "focusedmon",
    "focusedmonv2",
    "createworkspace",
    "createworkspacev2",
    "destroyworkspace",
    "destroyworkspacev2",
    "moveworkspace",
    "moveworkspacev2",
    "renameworkspace",
    "openwindow",
    "closewindow",
    "movewindow",
    "movewindowv2",
    "activewindow",
    "activewindowv2",
    "windowtitle",
    "windowtitlev2",
    "monitoradded",
    "monitoraddedv2",
    "monitorremoved",
    "monitorremovedv2",
    "activelayout",
    "configreloaded",
];

/// Arma el estado con las respuestas de `j/monitors`, `j/workspaces` y `j/activewindow`.
pub fn build(monitors: &Value, workspaces: &Value, active: &Value, count: u32) -> State {
    let items = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();

    // Los espacios especiales tienen id negativo y no se muestran.
    let all: Vec<Workspace> = items(workspaces)
        .iter()
        .filter_map(|w| {
            let id = u32::try_from(w["id"].as_i64()?).ok().filter(|&id| id > 0)?;
            Some(Workspace {
                id: id.to_string(),
                index: id,
                name: text(&w["name"]),
                active: false,
                occupied: w["windows"].as_u64().unwrap_or(0) > 0,
            })
        })
        .collect();

    // La numeración es global: cada monitor recibe todos los espacios y marca el suyo.
    let outputs = items(monitors)
        .iter()
        .map(|m| {
            let current = m["activeWorkspace"]["id"].as_i64();
            let mut list = all.clone();
            for w in &mut list {
                w.active = current == Some(i64::from(w.index));
            }
            Output {
                output: text(&m["name"]),
                focused: m["focused"].as_bool().unwrap_or(false),
                workspaces: fill_numbered(&list, count),
            }
        })
        .collect();

    // Sin ventana activa Hyprland responde `{}`.
    let window = active["class"].as_str().map(|class| Window {
        app_id: class.to_string(),
        title: text(&active["title"]),
    });

    State {
        outputs,
        window,
        keyboard: None,
        rounding: None,
    }
}

/// El teclado principal de `j/devices` (o el primero). `layouts` es `input:kb_layout`:
/// códigos separados por comas. Si no se pueden alinear con el nombre en uso (un código
/// desconocido, una variante), la lista es solo ese nombre.
pub fn keyboard(devices: &Value, layouts: &str) -> Option<Keyboard> {
    let keyboards = devices["keyboards"].as_array()?;
    let main = keyboards
        .iter()
        .find(|k| k["main"] == true)
        .or_else(|| keyboards.first())?;
    let active = main["active_keymap"].as_str().filter(|n| !n.is_empty())?;

    let names: Option<Vec<&str>> = layouts
        .split(',')
        .map(|code| layout_name(code.trim()))
        .collect();
    let aligned = names.and_then(|names| {
        let current = names.iter().position(|n| *n == active)?;
        Some(Keyboard {
            layouts: names.into_iter().map(String::from).collect(),
            current,
        })
    });
    Some(aligned.unwrap_or_else(|| Keyboard {
        layouts: vec![active.to_string()],
        current: 0,
    }))
}

/// El teclado es un agregado: si no se puede consultar, el resto del estado sigue.
fn query_keyboard(env: &Env) -> Option<Keyboard> {
    let devices = query(env, "j/devices").ok()?;
    let option = query(env, "j/getoption input:kb_layout").unwrap_or_default();
    keyboard(&devices, option["str"].as_str().unwrap_or_default())
}

/// El radio de las ventanas; otro agregado, como el teclado.
fn query_rounding(env: &Env) -> Option<u32> {
    let option = query(env, "j/getoption decoration:rounding").ok()?;
    u32::try_from(option["int"].as_i64()?).ok()
}

/// Indica si una línea `evento>>datos` obliga a volver a consultar.
pub fn relevant(line: &str) -> bool {
    line.split_once(">>")
        .is_some_and(|(event, _)| EVENTS.contains(&event))
}

/// Entrega el estado al conectarse y después de cada evento que pueda cambiarlo (quien
/// lo recibe descarta lo repetido). Vuelve con Ok cuando `emit` devuelve false; si no,
/// solo con un error.
pub fn watch(env: &Env, count: &AtomicU32, emit: &mut dyn FnMut(State) -> bool) -> io::Result<()> {
    // Se escucha antes de la primera consulta para no perder eventos entre medio.
    let mut events = BufReader::new(connect(env, ".socket2.sock")?);
    let mut line = Vec::new();
    loop {
        let mut state = build(
            &query(env, "j/monitors")?,
            &query(env, "j/workspaces")?,
            &query(env, "j/activewindow")?,
            count.load(Ordering::Relaxed),
        );
        state.keyboard = query_keyboard(env);
        state.rounding = query_rounding(env);
        if !emit(state) {
            return Ok(());
        }

        loop {
            line.clear();
            if events.read_until(b'\n', &mut line)? == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            // Un título con UTF-8 cortado no tiene que tirar la conexión.
            if relevant(&String::from_utf8_lossy(&line)) {
                break;
            }
        }
    }
}

/// Cambia al espacio `id`.
pub fn focus(env: &Env, id: &str) -> io::Result<()> {
    // El id termina dentro de una expresión Lua: solo se aceptan números.
    let id: u32 = id
        .parse()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    if request(env, &format!("dispatch workspace {id}"))? == "ok" {
        return Ok(());
    }
    // Forma de la configuración en Lua.
    let reply = request(
        env,
        &format!("dispatch hl.dsp.focus({{ workspace = {id} }})"),
    )?;
    if reply == "ok" {
        Ok(())
    } else {
        Err(io::Error::other(reply))
    }
}

/// Pasa todos los teclados a la próxima distribución.
pub(crate) fn switch_layout(env: &Env) -> io::Result<()> {
    let reply = request(env, "switchxkblayout all next")?;
    if reply == "ok" {
        Ok(())
    } else {
        Err(io::Error::other(reply))
    }
}

/// Abre uno de los sockets de la instancia en curso.
fn connect(env: &Env, socket: &str) -> io::Result<UnixStream> {
    let signature = env.get("HYPRLAND_INSTANCE_SIGNATURE").ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "falta HYPRLAND_INSTANCE_SIGNATURE")
    })?;
    let runtime = match env.get("XDG_RUNTIME_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(format!(
            "/run/user/{}",
            std::fs::metadata("/proc/self")?.uid()
        )),
    };
    UnixStream::connect(runtime.join("hypr").join(signature).join(socket))
}

/// Un pedido por conexión: la respuesta termina cuando Hyprland la cierra.
pub(crate) fn request(env: &Env, command: &str) -> io::Result<String> {
    let mut stream = connect(env, ".socket.sock")?;
    stream.write_all(command.as_bytes())?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply)?;
    Ok(reply)
}

fn query(env: &Env, command: &str) -> io::Result<Value> {
    Ok(serde_json::from_str(&request(env, command)?)?)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn json_of(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    fn fixture(active: Value) -> State {
        build(
            &json_of(include_str!("../../tests/fixtures/hyprland/monitors.json")),
            &json_of(include_str!(
                "../../tests/fixtures/hyprland/workspaces.json"
            )),
            &active,
            5,
        )
    }

    #[test]
    fn build_two_monitors() {
        let state = fixture(json_of(include_str!(
            "../../tests/fixtures/hyprland/activewindow.json"
        )));

        let names: Vec<_> = state.outputs.iter().map(|o| o.output.as_str()).collect();
        assert_eq!(names, ["DP-1", "HDMI-A-1"]);
        assert!(state.outputs[0].focused && !state.outputs[1].focused);

        for (output, active) in state.outputs.iter().zip([3, 6]) {
            let ws = &output.workspaces;
            let indices: Vec<_> = ws.iter().map(|w| w.index).collect();
            assert_eq!(indices, [1, 2, 3, 4, 5, 6, 7]);
            let actives: Vec<_> = ws.iter().filter(|w| w.active).map(|w| w.index).collect();
            assert_eq!(actives, [active]);
            let occupied: Vec<_> = ws.iter().filter(|w| w.occupied).map(|w| w.index).collect();
            assert_eq!(occupied, [1, 6, 7]);
        }

        assert_eq!(
            state.window,
            Some(Window {
                app_id: "kitty".into(),
                title: "~/smooty".into()
            })
        );
    }

    #[test]
    fn build_no_window() {
        assert_eq!(fixture(json!({})).window, None);
    }

    #[test]
    fn build_ignores_special_workspaces() {
        let state = build(
            &json!([{"name":"DP-1","focused":true,"activeWorkspace":{"id":1}}]),
            &json!([{"id":-98,"name":"special:magic","windows":1},{"id":0,"name":"0","windows":1}]),
            &json!({}),
            2,
        );
        let ws = &state.outputs[0].workspaces;
        assert_eq!(ws.iter().map(|w| w.index).collect::<Vec<_>>(), [1, 2]);
        assert!(ws.iter().all(|w| !w.occupied));
    }

    #[test]
    fn relevant_events() {
        assert!(relevant("workspacev2>>3,3"));
        assert!(relevant("activewindow>>kitty,~"));
        // Mover o renombrar un espacio y los cambios de monitor también cambian el estado.
        for line in [
            "moveworkspace>>3,HDMI-A-1",
            "moveworkspacev2>>3,3,HDMI-A-1",
            "renameworkspace>>3,código",
            "focusedmonv2>>DP-1,3",
            "monitorremovedv2>>1,HDMI-A-1,Pantalla",
        ] {
            assert!(relevant(line), "{line}");
        }
        assert!(!relevant("submap>>resize"));
    }

    #[test]
    fn focus_rejects_non_numeric_id() {
        let err = focus(&Env::new(), "1 }) os.exit(").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn hyprland_keyboard_from_devices() {
        let devices = |active: &str| {
            json!({"keyboards":[
                {"name":"power-button","main":false,"active_keymap":"English (US)"},
                {"name":"teclado","main":true,"active_keymap":active}
            ]})
        };
        let got = |active: &str, layouts: &str| {
            keyboard(&devices(active), layouts).map(|k| (k.layouts, k.current))
        };
        let list = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();

        assert_eq!(
            got("English (US)", "es, us"),
            Some((list(&["Spanish", "English (US)"]), 1))
        );
        // Un código que no se conoce o un nombre que no está en la lista (una variante):
        // solo la distribución en uso.
        assert_eq!(got("Spanish", "es,xx"), Some((list(&["Spanish"]), 0)));
        assert_eq!(
            got("English (Dvorak)", "us,es"),
            Some((list(&["English (Dvorak)"]), 0))
        );
        assert_eq!(got("German", ""), Some((list(&["German"]), 0)));
        // Sin teclado principal vale el primero; sin teclados no hay dato.
        let first = json!({"keyboards":[{"main":false,"active_keymap":"French"}]});
        assert_eq!(keyboard(&first, "fr").unwrap().layouts, ["French"]);
        assert_eq!(keyboard(&json!({"keyboards":[]}), "fr"), None);
        assert_eq!(keyboard(&json!({}), "fr"), None);
        assert!(relevant("activelayout>>teclado,Spanish"));
    }
}
