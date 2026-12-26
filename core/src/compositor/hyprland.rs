//! Adaptador de Hyprland.

use std::io::{self, BufRead, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::Value;

use super::{
    Env, Keyboard, Output, State, Toplevel, Window, Workspace, fill_numbered, layout_name,
};

/// Eventos de `.socket2.sock` que pueden cambiar el estado.
const EVENTS: [&str; 26] = [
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
    "fullscreen",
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
        windows: None,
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
    // Se escucha antes de la primera consulta para no perder eventos entre medio. Los
    // eventos se leen en otro hilo: una ráfaga se atiende con una sola consulta.
    let (events, _shut) = super::pump(connect(env, ".socket2.sock")?, |reader| {
        let mut line = Vec::new();
        if reader.read_until(b'\n', &mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        // Un título con UTF-8 cortado no tiene que tirar la conexión.
        Ok(String::from_utf8_lossy(&line).into_owned())
    })?;
    loop {
        let monitors = query(env, "j/monitors")?;
        let active = query(env, "j/activewindow")?;
        let mut state = build(
            &monitors,
            &query(env, "j/workspaces")?,
            &active,
            count.load(Ordering::Relaxed),
        );
        // Como el teclado: si no se puede leer, los espacios siguen.
        state.windows = query(env, "j/clients")
            .ok()
            .map(|clients| windows(&clients, &monitors, &active));
        state.keyboard = query_keyboard(env);
        state.rounding = query_rounding(env);
        if !emit(state) {
            return Ok(());
        }

        super::wait_burst(&events, |line| relevant(line))?;
    }
}

/// Cambia al espacio `id`.
pub fn focus(env: &Env, id: &str) -> io::Result<()> {
    // El id termina dentro de una expresión Lua: solo se aceptan números.
    let id: u32 = id
        .parse()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    dispatch(
        env,
        &format!("workspace {id}"),
        &format!("hl.dsp.focus({{ workspace = {id} }})"),
    )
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

/// Las ventanas de `j/clients` que están en pantalla, con el nombre de su monitor (de
/// `j/monitors`) y el foco de `j/activewindow`.
pub fn windows(clients: &Value, monitors: &Value, active: &Value) -> Vec<Toplevel> {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let monitor = |id: &Value| {
        monitors
            .as_array()
            .and_then(|list| list.iter().find(|m| m["id"] == *id && id.is_i64()))
            .map(|m| text(&m["name"]))
            .unwrap_or_default()
    };
    let focused = active["address"].as_str();
    clients
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|c| c["mapped"] != false)
        .filter_map(|c| {
            let id = c["address"].as_str()?;
            Some(Toplevel {
                id: id.to_string(),
                app: text(&c["class"]),
                title: text(&c["title"]),
                // Los espacios especiales tienen id negativo (o, desde la 0.57, ninguno).
                workspace: c["workspace"]["id"]
                    .as_i64()
                    .filter(|&n| n > 0)
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
                output: monitor(&c["monitor"]),
                focused: focused == Some(id),
                // Un número desde la 0.42 (1 es maximizada; 2, pantalla completa); antes, sí o no.
                fullscreen: c["fullscreen"]
                    .as_u64()
                    .map_or(c["fullscreen"] == true, |mode| mode & 2 != 0),
                used: 0,
                rank: c["focusHistoryID"]
                    .as_i64()
                    .and_then(|n| u32::try_from(n).ok())
                    .unwrap_or(u32::MAX),
            })
        })
        .collect()
}

/// Enfoca la ventana con esa dirección (`0x…`), cambiando de espacio si hace falta.
pub fn focus_window(env: &Env, id: &str) -> io::Result<()> {
    let address = address(id)?;
    dispatch(
        env,
        &format!("focuswindow address:{address}"),
        &format!("hl.dsp.focus({{ window = \"address:{address}\" }})"),
    )
}

/// Le pide a la ventana con esa dirección que se cierre.
pub fn close_window(env: &Env, id: &str) -> io::Result<()> {
    let address = address(id)?;
    dispatch(
        env,
        &format!("closewindow address:{address}"),
        &format!("hl.dsp.window.close({{ window = \"address:{address}\" }})"),
    )
}

/// La dirección de una ventana (`0x` y dígitos hexadecimales): termina dentro de un
/// pedido y de una expresión Lua.
fn address(id: &str) -> io::Result<&str> {
    id.strip_prefix("0x")
        .filter(|hex| !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|_| id)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("ventana inválida: {id}"),
            )
        })
}

/// Manda una acción con la forma de `hyprland.conf` y, si Hyprland no la toma, con la de
/// la configuración en Lua (`lua`). Si no toma ninguna, el error es lo que contestó a la
/// primera.
fn dispatch(env: &Env, classic: &str, lua: &str) -> io::Result<()> {
    let first = request(env, &format!("dispatch {classic}"))?;
    if first == "ok" || request(env, &format!("dispatch {lua}"))? == "ok" {
        return Ok(());
    }
    // Si las dos fallan, vale el motivo de la primera: la de Lua solo es el respaldo.
    Err(io::Error::other(first))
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
        // Entrar o salir de pantalla completa cambia la lista de ventanas.
        assert!(relevant("fullscreen>>1"));
        assert!(!relevant("submap>>resize"));
    }

    #[test]
    fn windows_from_clients() {
        let list = windows(
            &json_of(include_str!("../../tests/fixtures/hyprland/clients.json")),
            &json_of(include_str!("../../tests/fixtures/hyprland/monitors.json")),
            &json!({"address": "0x55d0c8f3a910", "class": "firefox"}),
        );
        let field = |f: fn(&Toplevel) -> String| list.iter().map(f).collect::<Vec<_>>();
        // La que no está en pantalla (`mapped: false`) no cuenta.
        assert_eq!(
            field(|w| w.id.clone()),
            [
                "0x55d0c8a1b2c0",
                "0x55d0c8f3a910",
                "0x55d0c9012e40",
                "0x55d0c90a7700"
            ]
        );
        assert_eq!(
            field(|w| w.app.clone()),
            [
                "kitty",
                "firefox",
                "steam_app_1245620",
                "org.gnome.Calculator"
            ]
        );
        assert_eq!(list[1].title, "Wayland — Mozilla Firefox");
        // La del espacio especial no está en uno numerado.
        assert_eq!(field(|w| w.workspace.clone()), ["1", "6", "7", ""]);
        assert_eq!(
            field(|w| w.output.clone()),
            ["DP-1", "HDMI-A-1", "HDMI-A-1", "DP-1"]
        );
        assert_eq!(
            list.iter().map(|w| w.focused).collect::<Vec<_>>(),
            [false, true, false, false]
        );
        // Maximizada (1) no es pantalla completa; 2 sí.
        assert_eq!(
            list.iter().map(|w| w.fullscreen).collect::<Vec<_>>(),
            [false, false, true, false]
        );
        assert_eq!(
            list.iter().map(|w| w.rank).collect::<Vec<_>>(),
            [1, 0, 2, 3]
        );
        assert!(list.iter().all(|w| w.used == 0));
    }

    #[test]
    fn windows_from_other_versions() {
        // Hyprland 0.57 no da id a los espacios especiales; antes de la 0.42,
        // `fullscreen` era un booleano. Sin ventana activa (`{}`) ninguna tiene el foco.
        let clients = json!([
            {"address": "0xa1", "mapped": true, "monitor": 0, "class": "mpv", "title": "x",
             "workspace": {"address": "0x0", "type": "special", "name": "magic"},
             "fullscreen": true, "focusHistoryID": 0},
            {"address": "0xb2", "mapped": true, "monitor": -1, "class": "foot", "title": "~",
             "workspace": {"address": "0x0", "id": 4, "type": "default", "name": "4"},
             "fullscreen": false, "focusHistoryID": 1}
        ]);
        let list = windows(&clients, &json!([{"id": 0, "name": "eDP-1"}]), &json!({}));
        assert_eq!(list[0].workspace, "");
        assert!(list[0].fullscreen && !list[1].fullscreen);
        assert_eq!(
            (list[1].workspace.as_str(), list[1].output.as_str()),
            ("4", "")
        );
        assert!(list.iter().all(|w| !w.focused));
    }

    /// Un Hyprland de mentira que contesta `replies`, uno por conexión, y devuelve los
    /// pedidos. Devuelve también la carpeta y el entorno para hablarle.
    fn fake_socket(
        replies: [&'static str; 2],
    ) -> (tempfile::TempDir, Env, std::thread::JoinHandle<[String; 2]>) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("hypr/x")).unwrap();
        let listener =
            std::os::unix::net::UnixListener::bind(dir.path().join("hypr/x/.socket.sock")).unwrap();
        let server = std::thread::spawn(move || {
            replies.map(|reply| {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0; 256];
                let n = stream.read(&mut buf).unwrap();
                stream.write_all(reply.as_bytes()).unwrap();
                String::from_utf8_lossy(&buf[..n]).into_owned()
            })
        });
        let env = Env::from([
            ("HYPRLAND_INSTANCE_SIGNATURE".to_string(), "x".to_string()),
            (
                "XDG_RUNTIME_DIR".to_string(),
                dir.path().to_str().unwrap().to_string(),
            ),
        ]);
        (dir, env, server)
    }

    #[test]
    fn window_actions_fall_back_to_lua() {
        // La forma de `hyprland.conf` no la toma; la de Lua sí.
        let (_dir, env, server) = fake_socket(["Invalid dispatcher", "ok"]);
        close_window(&env, "0x55d0c8f3a910").unwrap();
        assert_eq!(
            server.join().unwrap(),
            [
                "dispatch closewindow address:0x55d0c8f3a910",
                "dispatch hl.dsp.window.close({ window = \"address:0x55d0c8f3a910\" })"
            ]
        );
    }

    #[test]
    fn a_double_rejection_keeps_the_first_reason() {
        let (_dir, env, server) = fake_socket(["No such window found", "lua: syntax error"]);
        let err = focus_window(&env, "0x55d0c8f3a910").unwrap_err();
        assert_eq!(err.to_string(), "No such window found");
        server.join().unwrap();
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
