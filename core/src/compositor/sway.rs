//! Adaptador de Sway: protocolo i3-ipc sobre el socket de `SWAYSOCK`.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::Value;

use super::{Env, Keyboard, Output, State, Toplevel, Window, Workspace, fill_numbered};

const MAGIC: &[u8] = b"i3-ipc";
/// Magia + largo (u32 LE) + tipo (u32 LE).
const HEADER: usize = 14;

pub(crate) const RUN_COMMAND: u32 = 0;
const GET_WORKSPACES: u32 = 1;
const SUBSCRIBE: u32 = 2;
/// Lo usa la pantalla para leer los monitores.
pub(crate) const GET_OUTPUTS: u32 = 3;
const GET_TREE: u32 = 4;
pub(crate) const GET_INPUTS: u32 = 100;

/// Arma un mensaje i3-ipc.
pub fn encode(kind: u32, payload: &str) -> Vec<u8> {
    let mut buf = MAGIC.to_vec();
    buf.extend((payload.len() as u32).to_le_bytes());
    buf.extend(kind.to_le_bytes());
    buf.extend(payload.as_bytes());
    buf
}

/// Lee un mensaje del principio de `buf`: (tipo, payload, bytes consumidos).
/// `None` si está incompleto o no es i3-ipc.
pub fn decode(buf: &[u8]) -> Option<(u32, String, usize)> {
    let header = buf.get(..HEADER)?.strip_prefix(MAGIC)?;
    let len = u32::from_le_bytes(header[..4].try_into().ok()?) as usize;
    let kind = u32::from_le_bytes(header[4..].try_into().ok()?);
    let end = HEADER.checked_add(len)?;
    let payload = String::from_utf8_lossy(buf.get(HEADER..end)?).into_owned();
    Some((kind, payload, end))
}

/// Traduce las respuestas de `GET_WORKSPACES` y `GET_TREE` al modelo común.
/// La numeración es global: cada salida lista todos los espacios y marca el suyo visible.
pub fn build(workspaces: &Value, tree: &Value, count: u32) -> State {
    let list = workspaces.as_array().map(Vec::as_slice).unwrap_or_default();

    let mut names: Vec<&str> = Vec::new();
    for output in list.iter().filter_map(|w| w["output"].as_str()) {
        if !names.contains(&output) {
            names.push(output);
        }
    }

    let outputs = names
        .into_iter()
        .map(|output| {
            let existing: Vec<Workspace> = list
                .iter()
                .filter_map(|w| {
                    // Los espacios solo con nombre traen num -1 y quedan afuera.
                    let index = u32::try_from(w["num"].as_i64()?).ok()?;
                    let name = w["name"].as_str()?;
                    Some(Workspace {
                        id: index.to_string(),
                        index,
                        name: name.to_string(),
                        active: w["output"] == output && w["visible"] == true,
                        occupied: is_occupied(tree, name),
                    })
                })
                .collect();
            Output {
                output: output.to_string(),
                focused: list
                    .iter()
                    .any(|w| w["output"] == output && w["focused"] == true),
                workspaces: fill_numbered(&existing, count),
            }
        })
        .collect();

    State {
        outputs,
        window: focused_window(tree),
        windows: None,
        keyboard: None,
        rounding: None,
    }
}

/// El primer teclado de `GET_INPUTS` que tenga distribuciones.
pub fn keyboard(inputs: &Value) -> Option<Keyboard> {
    inputs.as_array()?.iter().find_map(|input| {
        let names = input["xkb_layout_names"]
            .as_array()
            .filter(|names| input["type"] == "keyboard" && !names.is_empty())?;
        Some(Keyboard {
            // Una distribución sin nombre viene como `null`: se conserva su lugar.
            layouts: names
                .iter()
                .map(|n| n.as_str().unwrap_or_default().to_string())
                .collect(),
            current: input["xkb_active_layout_index"].as_u64().unwrap_or(0) as usize,
        })
    })
}

/// Hijos de un nodo del árbol, en mosaico y flotantes.
fn children(node: &Value) -> impl Iterator<Item = &Value> {
    ["nodes", "floating_nodes"]
        .into_iter()
        .filter_map(|key| node[key].as_array())
        .flatten()
}

fn is_occupied(node: &Value, workspace: &str) -> bool {
    if node["type"] == "workspace" && node["name"] == workspace {
        return children(node).next().is_some();
    }
    children(node).any(|child| is_occupied(child, workspace))
}

fn focused_window(node: &Value) -> Option<Window> {
    if node["focused"] == true && (node["type"] == "con" || node["type"] == "floating_con") {
        // Las ventanas de XWayland no tienen app_id: se usa la clase de X11.
        let app_id = node["app_id"]
            .as_str()
            .or_else(|| node["window_properties"]["class"].as_str());
        return Some(Window {
            app_id: app_id.unwrap_or_default().to_string(),
            title: node["name"].as_str().unwrap_or_default().to_string(),
        });
    }
    children(node).find_map(focused_window)
}

pub(crate) fn connect(env: &Env) -> io::Result<UnixStream> {
    let path = env
        .get("SWAYSOCK")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "falta SWAYSOCK"))?;
    UnixStream::connect(path)
}

/// Lee un mensaje entero del socket.
fn receive(stream: &mut impl Read) -> io::Result<(u32, Value)> {
    let mut buf = vec![0; HEADER];
    stream.read_exact(&mut buf)?;
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "mensaje i3-ipc inválido");
    if !buf.starts_with(MAGIC) {
        return Err(invalid());
    }
    let len = u32::from_le_bytes(buf[6..10].try_into().map_err(|_| invalid())?);
    buf.resize(HEADER + len as usize, 0);
    stream.read_exact(&mut buf[HEADER..])?;
    let (kind, payload, _) = decode(&buf).ok_or_else(invalid)?;
    Ok((kind, serde_json::from_str(&payload)?))
}

pub(crate) fn request(stream: &mut UnixStream, kind: u32, payload: &str) -> io::Result<Value> {
    stream.write_all(&encode(kind, payload))?;
    Ok(receive(stream)?.1)
}

/// Entrega el estado actual y otra vez después de cada evento (quien lo recibe descarta
/// lo repetido). Vuelve con Ok cuando `emit` devuelve false; si no, solo con un error.
pub fn watch(env: &Env, count: &AtomicU32, emit: &mut dyn FnMut(State) -> bool) -> io::Result<()> {
    // Los eventos y las consultas van por conexiones separadas para que no se mezclen.
    let mut events = connect(env)?;
    let reply = request(
        &mut events,
        SUBSCRIBE,
        r#"["workspace","window","output","input"]"#,
    )?;
    if reply["success"] != true {
        return Err(io::Error::other("Sway rechazó la suscripción"));
    }
    // Los eventos se leen en otro hilo: una ráfaga se atiende con una sola consulta.
    let (events, _shut) = super::pump(events, receive)?;
    let mut queries = connect(env)?;
    loop {
        let workspaces = request(&mut queries, GET_WORKSPACES, "")?;
        let tree = request(&mut queries, GET_TREE, "")?;
        let inputs = request(&mut queries, GET_INPUTS, "")?;
        let mut state = build(&workspaces, &tree, count.load(Ordering::Relaxed));
        state.windows = Some(windows(&tree));
        state.keyboard = keyboard(&inputs);
        if !emit(state) {
            return Ok(());
        }
        super::wait_burst(&events, |_| true)?;
    }
}

/// Cambia al espacio número `id`.
pub fn focus(env: &Env, id: &str) -> io::Result<()> {
    // Solo números: cualquier otra cosa podría colar más comandos de Sway.
    let num: u32 = id
        .parse()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "espacio inválido"))?;
    let command = format!("workspace number {num}");
    let reply = request(&mut connect(env)?, RUN_COMMAND, &command)?;
    if reply[0]["success"] != true {
        return Err(io::Error::other("Sway rechazó el cambio de espacio"));
    }
    Ok(())
}

/// Pasa todos los teclados a la próxima distribución.
pub(crate) fn switch_layout(env: &Env) -> io::Result<()> {
    let command = "input type:keyboard xkb_switch_layout next";
    let reply = request(&mut connect(env)?, RUN_COMMAND, command)?;
    if reply[0]["success"] != true {
        return Err(io::Error::other("Sway rechazó el cambio de teclado"));
    }
    Ok(())
}

/// Las ventanas del árbol (`GET_TREE`), de la usada más recientemente a la más vieja: cada
/// contenedor guarda en `focus` el orden en que se usaron sus hijos.
pub fn windows(tree: &Value) -> Vec<Toplevel> {
    let mut list = Vec::new();
    collect(tree, "", "", &mut list);
    for (rank, window) in list.iter_mut().enumerate() {
        window.rank = u32::try_from(rank).unwrap_or(u32::MAX);
    }
    list
}

/// Junta las ventanas de `node` en `list`. `output` y `workspace` son los de más arriba.
fn collect(node: &Value, output: &str, workspace: &str, list: &mut Vec<Toplevel>) {
    let number;
    let (output, workspace) = match node["type"].as_str() {
        // El scratchpad cuelga de la salida `__i3`, que no es un monitor.
        Some("output") => (
            node["name"]
                .as_str()
                .filter(|n| *n != "__i3")
                .unwrap_or_default(),
            "",
        ),
        // El número, como en `workspaces` (`2: web` es el 2). Los espacios solo con nombre
        // (y el scratchpad) traen num -1.
        Some("workspace") => {
            number = node["num"]
                .as_i64()
                .filter(|&n| n >= 0)
                .map(|n| n.to_string())
                .unwrap_or_default();
            (output, number.as_str())
        }
        _ => (output, workspace),
    };
    let mut kids: Vec<&Value> = children(node).collect();
    if kids.is_empty() {
        if is_view(node) {
            list.push(view(node, output, workspace));
        }
        return;
    }
    let order = node["focus"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    kids.sort_by_key(|kid| {
        order
            .iter()
            .position(|id| *id == kid["id"])
            .unwrap_or(usize::MAX)
    });
    for kid in kids {
        collect(kid, output, workspace, list);
    }
}

/// Si el nodo es una ventana: un contenedor sin hijos con su programa.
fn is_view(node: &Value) -> bool {
    (node["type"] == "con" || node["type"] == "floating_con")
        && (node["app_id"].is_string() || node["window_properties"].is_object())
}

fn view(node: &Value, output: &str, workspace: &str) -> Toplevel {
    // Las ventanas de XWayland no tienen app_id: se usa la clase de X11.
    let app = node["app_id"]
        .as_str()
        .or_else(|| node["window_properties"]["class"].as_str());
    Toplevel {
        id: node["id"]
            .as_u64()
            .map(|id| id.to_string())
            .unwrap_or_default(),
        app: app.unwrap_or_default().to_string(),
        title: node["name"].as_str().unwrap_or_default().to_string(),
        workspace: workspace.to_string(),
        output: output.to_string(),
        focused: node["focused"] == true,
        fullscreen: node["fullscreen_mode"]
            .as_u64()
            .is_some_and(|mode| mode != 0),
        used: 0,
        rank: 0,
    }
}

/// Enfoca la ventana con ese `con_id`, cambiando de espacio si hace falta.
pub fn focus_window(env: &Env, id: &str) -> io::Result<()> {
    let id = super::numeric_id(id)?;
    run(
        env,
        &format!("[con_id={id}] focus"),
        "Sway no enfocó la ventana",
    )
}

/// Le pide a la ventana con ese `con_id` que se cierre.
pub fn close_window(env: &Env, id: &str) -> io::Result<()> {
    let id = super::numeric_id(id)?;
    run(
        env,
        &format!("[con_id={id}] kill"),
        "Sway no cerró la ventana",
    )
}

/// Corre un comando de Sway; si lo rechaza, el error es `refused`.
fn run(env: &Env, command: &str, refused: &str) -> io::Result<()> {
    let reply = request(&mut connect(env)?, RUN_COMMAND, command)?;
    if reply[0]["success"] != true {
        return Err(io::Error::other(refused.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn fixture(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn frame_roundtrip() {
        let buf = encode(2, "[\"workspace\"]");
        assert_eq!(&buf[..6], b"i3-ipc");
        assert_eq!(
            decode(&buf),
            Some((2, "[\"workspace\"]".to_string(), 14 + 13))
        );
        assert_eq!(decode(&buf[..buf.len() - 1]), None);
        assert_eq!(decode(&buf[..10]), None);
    }

    #[test]
    fn build_two_monitors() {
        let state = build(
            &fixture(include_str!("../../tests/fixtures/sway/workspaces.json")),
            &fixture(include_str!("../../tests/fixtures/sway/tree.json")),
            5,
        );
        let names: Vec<_> = state.outputs.iter().map(|o| o.output.as_str()).collect();
        assert_eq!(names, ["DP-1", "HDMI-A-1"]);
        assert!(state.outputs[0].focused && !state.outputs[1].focused);
        for (output, active) in state.outputs.iter().zip([1, 6]) {
            let ws = &output.workspaces;
            assert_eq!(
                ws.iter().map(|w| w.index).collect::<Vec<_>>(),
                [1, 2, 3, 4, 5, 6]
            );
            let actives: Vec<_> = ws.iter().filter(|w| w.active).map(|w| w.index).collect();
            assert_eq!(actives, [active]);
            let occupied: Vec<_> = ws.iter().filter(|w| w.occupied).map(|w| w.index).collect();
            assert_eq!(occupied, [1, 6]);
        }
        assert_eq!(
            state.window,
            Some(Window {
                app_id: "kitty".into(),
                title: "~".into()
            })
        );
    }

    #[test]
    fn build_window_from_xwayland() {
        let tree = json!({"type": "root", "nodes": [{"type": "con", "focused": true,
            "name": "Steam", "app_id": null, "window_properties": {"class": "Steam"}}]});
        let state = build(&json!([]), &tree, 5);
        assert_eq!(state.window.unwrap().app_id, "Steam");
    }

    #[test]
    fn windows_from_tree() {
        let list = windows(&fixture(include_str!(
            "../../tests/fixtures/sway/tree-windows.json"
        )));
        let field = |f: fn(&Toplevel) -> String| list.iter().map(f).collect::<Vec<_>>();
        // En el orden en que se usaron: Sway guarda en `focus` el de cada contenedor.
        assert_eq!(field(|w| w.id.clone()), ["11", "12", "14", "17", "20"]);
        assert_eq!(
            list.iter().map(|w| w.rank).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4]
        );
        // Las de XWayland traen la clase de X11.
        assert_eq!(
            field(|w| w.app.clone()),
            [
                "kitty",
                "foot",
                "firefox",
                "steam_app_1245620",
                "org.gnome.Calculator"
            ]
        );
        assert_eq!(list[1].title, "nvim README.md");
        // El número del espacio (el 2 se llama «2: web»); la del scratchpad no está en uno
        // numerado ni en un monitor.
        assert_eq!(field(|w| w.workspace.clone()), ["1", "1", "2", "6", ""]);
        assert_eq!(
            field(|w| w.output.clone()),
            ["DP-1", "DP-1", "DP-1", "HDMI-A-1", ""]
        );
        assert_eq!(
            list.iter().map(|w| w.focused).collect::<Vec<_>>(),
            [true, false, false, false, false]
        );
        assert_eq!(
            list.iter().map(|w| w.fullscreen).collect::<Vec<_>>(),
            [false, false, true, false, false]
        );
    }

    #[test]
    fn sway_keyboard_from_inputs() {
        let inputs = json!([
            {"type":"pointer","name":"mouse"},
            // Los teclados virtuales pueden no tener mapa.
            {"type":"keyboard","xkb_layout_names":[]},
            {"type":"keyboard","xkb_layout_names":["English (US)","Spanish"],
             "xkb_active_layout_index":1},
            {"type":"keyboard","xkb_layout_names":["French"],"xkb_active_layout_index":0}
        ]);
        assert_eq!(
            keyboard(&inputs),
            Some(Keyboard {
                layouts: vec!["English (US)".into(), "Spanish".into()],
                current: 1
            })
        );
        assert_eq!(keyboard(&json!([])), None);
        assert_eq!(keyboard(&json!({"success": true})), None);
    }
}
