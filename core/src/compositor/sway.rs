//! Adaptador de Sway: protocolo i3-ipc sobre el socket de `SWAYSOCK`.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::Value;

use super::{Env, Keyboard, Output, State, Window, Workspace, fill_numbered};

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
    let mut queries = connect(env)?;
    loop {
        let workspaces = request(&mut queries, GET_WORKSPACES, "")?;
        let tree = request(&mut queries, GET_TREE, "")?;
        let inputs = request(&mut queries, GET_INPUTS, "")?;
        let mut state = build(&workspaces, &tree, count.load(Ordering::Relaxed));
        state.keyboard = keyboard(&inputs);
        if !emit(state) {
            return Ok(());
        }
        receive(&mut events)?;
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
