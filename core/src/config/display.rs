//! La pantalla en vivo, con 15 s para volver atrás.
//!
//! Todo cambio queda pendiente hasta que la shell lo confirma. Si no llega la
//! confirmación a tiempo, si la shell pide volver o si se cierra la entrada del núcleo,
//! cada monitor vuelve a como estaba antes del **primer** cambio sin confirmar.

use std::cell::Cell;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::OutputCfg;
use crate::compositor::{self, Env, Kind, sway};
use crate::proto::{Event, Mode, Monitor};
use crate::sys::{cmd, panic_text};

/// Fuente de los errores del trabajador.
const SOURCE: &str = "display";
/// Cuánto se espera la confirmación de un cambio.
const WAIT: Duration = Duration::from_secs(15);
/// Cada cuánto se mira si venció el plazo.
const TICK: Duration = Duration::from_millis(250);
/// Límite para leer o escribir en el socket del compositor.
const SOCKET_WAIT: Duration = Duration::from_secs(5);
/// Hyprland con Lua aplica un monitor en el próximo cuadro: se lo vuelve a leer cada
/// tanto, hasta este límite, antes de decir que no lo aplicó.
const HYPR_POLL: Duration = Duration::from_millis(75);
const HYPR_SETTLE: Duration = Duration::from_secs(2);
/// Límite para `wlr-randr` y `wlopm`.
const PROGRAM_WAIT: Duration = Duration::from_secs(5);
/// Diferencia de Hz que se toma como el mismo modo: Hyprland redondea a 2 decimales.
const SAME_HZ: f64 = 0.006;

/// Pedidos para el trabajador de la pantalla.
#[derive(Clone, Debug, PartialEq)]
pub enum DisplayMsg {
    Query,
    Set { output: String, mode: OutputCfg },
    Confirm,
    Revert,
    Power(bool),
}

/// Los Hz con 3 decimales, como los dan Niri y Sway (en mHz).
fn hz(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn uint(v: &Value) -> u32 {
    v.as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0)
}

fn int(v: &Value) -> i32 {
    v.as_i64().and_then(|n| i32::try_from(n).ok()).unwrap_or(0)
}

fn vrr(on: bool) -> String {
    if on { "si" } else { "no" }.into()
}

/// Rotación en grados a partir de `"normal"`, `"90"`, `"flipped-180"`… (Sway y
/// wlr-randr). Lo espejado se toma como la misma rotación.
fn degrees(name: &str) -> u16 {
    match name.trim_start_matches("flipped").trim_start_matches('-') {
        "90" => 90,
        "180" => 180,
        "270" => 270,
        _ => 0,
    }
}

/// `"make model"`, sin espacios de más si falta alguno.
fn make_model(v: &Value) -> String {
    [&v["make"], &v["model"]]
        .iter()
        .filter_map(|s| s.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Deja los modos sin repetir y de mayor a menor, con el actual entre ellos (con sus Hz
/// exactos, aunque la lista los traiga redondeados).
fn modes(mut list: Vec<Mode>, current: &Mode) -> Vec<Mode> {
    for m in &mut list {
        m.hz = hz(m.hz);
        if m.width == current.width
            && m.height == current.height
            && (m.hz - current.hz).abs() <= SAME_HZ
        {
            m.hz = current.hz;
        }
    }
    if !list.contains(current) {
        list.push(current.clone());
    }
    list.sort_by(|a, b| {
        (b.width, b.height)
            .cmp(&(a.width, a.height))
            .then(b.hz.total_cmp(&a.hz))
    });
    list.dedup();
    list
}

fn monitor(name: &str, desc: String, list: Vec<Mode>, current: Mode) -> Monitor {
    Monitor {
        name: name.into(),
        desc,
        modes: modes(list, &current),
        mode: current,
        ..Monitor::default()
    }
}

/// Monitores de `j/monitors all` de Hyprland, sin los apagados.
pub fn parse_hyprland(v: &Value) -> Vec<Monitor> {
    let list = v.as_array().map(Vec::as_slice).unwrap_or_default();
    list.iter()
        .filter(|m| m["disabled"] != true)
        .filter_map(|m| {
            let name = m["name"].as_str()?;
            let current = Mode {
                width: uint(&m["width"]),
                height: uint(&m["height"]),
                hz: hz(m["refreshRate"].as_f64().unwrap_or(0.0)),
            };
            let available = m["availableModes"].as_array().map(Vec::as_slice);
            let list = available
                .unwrap_or_default()
                .iter()
                .filter_map(|s| hyprland_mode(s.as_str()?))
                .collect();
            let desc = m["description"].as_str().unwrap_or_default().to_string();
            Some(Monitor {
                scale: m["scale"].as_f64().unwrap_or(1.0),
                transform: (m["transform"].as_u64().unwrap_or(0) % 4) as u16 * 90,
                vrr: vrr(m["vrr"] == true),
                x: int(&m["x"]),
                y: int(&m["y"]),
                ..monitor(name, desc, list, current)
            })
        })
        .collect()
}

/// `"2560x1440@143.97Hz"`.
fn hyprland_mode(text: &str) -> Option<Mode> {
    let (size, rate) = text.split_once('@')?;
    let (width, height) = size.split_once('x')?;
    Some(Mode {
        width: width.parse().ok()?,
        height: height.parse().ok()?,
        hz: rate.trim_end_matches("Hz").parse().ok()?,
    })
}

/// Monitores de la respuesta de Niri a `"Outputs"` (envuelta en `Ok` o el mapa solo,
/// como `niri msg --json outputs`), sin los apagados.
pub fn parse_niri(v: &Value) -> Vec<Monitor> {
    let map = v
        .pointer("/Ok/Outputs")
        .or_else(|| v.get("Outputs"))
        .unwrap_or(v);
    let Some(map) = map.as_object() else {
        return Vec::new();
    };
    map.iter()
        .filter_map(|(name, o)| {
            let logical = o["logical"].as_object()?;
            let mode = |m: &Value| Mode {
                width: uint(&m["width"]),
                height: uint(&m["height"]),
                hz: hz(m["refresh_rate"].as_f64().unwrap_or(0.0) / 1000.0),
            };
            let list: Vec<Mode> = o["modes"].as_array()?.iter().map(mode).collect();
            let current = list.get(o["current_mode"].as_u64()? as usize)?.clone();
            let transform = match logical.get("transform").and_then(Value::as_str) {
                Some(t) => degrees(&t.to_lowercase().replace('_', "")),
                None => 0,
            };
            Some(Monitor {
                scale: logical.get("scale").and_then(Value::as_f64).unwrap_or(1.0),
                transform,
                vrr: vrr(o["vrr_enabled"] == true),
                x: logical.get("x").map_or(0, int),
                y: logical.get("y").map_or(0, int),
                ..monitor(name, make_model(o), list, current)
            })
        })
        .collect()
}

/// Monitores de `GET_OUTPUTS` de Sway, sin los apagados.
pub fn parse_sway(v: &Value) -> Vec<Monitor> {
    let list = v.as_array().map(Vec::as_slice).unwrap_or_default();
    let mode = |m: &Value| Mode {
        width: uint(&m["width"]),
        height: uint(&m["height"]),
        hz: hz(m["refresh"].as_f64().unwrap_or(0.0) / 1000.0),
    };
    list.iter()
        .filter(|o| o["active"] == true && o["current_mode"].is_object())
        .filter_map(|o| {
            let name = o["name"].as_str()?;
            let modes = o["modes"].as_array().map(Vec::as_slice);
            let list = modes.unwrap_or_default().iter().map(mode).collect();
            Some(Monitor {
                scale: o["scale"].as_f64().unwrap_or(1.0),
                transform: degrees(o["transform"].as_str().unwrap_or_default()),
                vrr: vrr(o["adaptive_sync_status"] == "enabled"),
                x: int(&o["rect"]["x"]),
                y: int(&o["rect"]["y"]),
                ..monitor(name, make_model(o), list, mode(&o["current_mode"]))
            })
        })
        .collect()
}

/// Monitores de `wlr-randr --json` (Mango), sin los apagados.
pub fn parse_wlr_randr(v: &Value) -> Vec<Monitor> {
    let list = v.as_array().map(Vec::as_slice).unwrap_or_default();
    let mode = |m: &Value| Mode {
        width: uint(&m["width"]),
        height: uint(&m["height"]),
        hz: hz(m["refresh"].as_f64().unwrap_or(0.0)),
    };
    list.iter()
        .filter(|o| o["enabled"] == true)
        .filter_map(|o| {
            let name = o["name"].as_str()?;
            let all = o["modes"].as_array()?;
            let current = mode(all.iter().find(|m| m["current"] == true)?);
            Some(Monitor {
                scale: o["scale"].as_f64().unwrap_or(1.0),
                transform: degrees(o["transform"].as_str().unwrap_or_default()),
                vrr: vrr(o["adaptive_sync"] == true),
                x: int(&o["position"]["x"]),
                y: int(&o["position"]["y"]),
                ..monitor(name, make_model(o), all.iter().map(mode).collect(), current)
            })
        })
        .collect()
}

/// Lo que hay que mandarle al compositor para un cambio.
#[derive(Clone, Debug, PartialEq)]
pub enum Applied {
    /// Un pedido al socket de Hyprland.
    Hypr(String),
    /// Pedidos al socket de Niri, uno por conexión.
    Niri(Vec<Value>),
    /// Un `RUN_COMMAND` de Sway.
    Sway(String),
    /// Un programa (el primero) con sus argumentos.
    Randr(Vec<String>),
}

/// Un número sin ceros de más: `144`, `1.5`, `59.951`.
fn num(value: f64) -> String {
    hz(value).to_string()
}

/// Cómo pide la rotación Sway y wlr-randr.
fn rotation(degrees: u16) -> String {
    match degrees % 360 {
        0 => "normal".into(),
        d => (d / 90 * 90).to_string(),
    }
}

/// Posición de un monitor en el escritorio: `(x, y)`.
pub type Pos = (i32, i32);

/// Cómo se le habla al compositor. Hyprland, desde la 0.57, ya no acepta `keyword` y
/// se configura con Lua por `eval`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    Hyprland,
    HyprlandLua,
    Niri,
    Sway,
    Mango,
}

impl From<Kind> for Dialect {
    /// Hyprland con la forma vieja: la de Lua se elige mirando la versión.
    fn from(kind: Kind) -> Dialect {
        match kind {
            Kind::Hyprland => Dialect::Hyprland,
            Kind::Niri => Dialect::Niri,
            Kind::Sway => Dialect::Sway,
            Kind::Mango => Dialect::Mango,
        }
    }
}

/// Si esa versión de Hyprland (`"v0.57.2"`, `"0.56.0"`…) se configura con Lua (≥ 0.57).
pub fn hyprland_lua(version: &str) -> bool {
    let mut parts = version.trim().trim_start_matches('v').split('.');
    let mut next = || parts.next().and_then(|p| p.parse::<u32>().ok());
    match (next(), next()) {
        (Some(major), Some(minor)) => (major, minor) >= (0, 57),
        _ => false,
    }
}

/// Una cadena de Lua entre comillas.
fn lua_str(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Lo que se manda para usar `output` como dice `m`, en la posición `pos` (Hyprland la
/// pide siempre; con `auto` movería el monitor a la derecha de los demás).
pub fn apply_args(dialect: Dialect, output: &str, m: &OutputCfg, (x, y): Pos) -> Applied {
    let size = format!("{}x{}", m.width, m.height);
    let on = m.vrr == "si" || m.vrr == "juego";
    let hypr_vrr = match m.vrr.as_str() {
        "si" => 1,
        "juego" => 2,
        _ => 0,
    };
    match dialect {
        Dialect::Hyprland => Applied::Hypr(format!(
            "keyword monitor {output},{size}@{},{x}x{y},{},transform,{},vrr,{hypr_vrr}",
            num(m.hz),
            num(m.scale),
            m.transform % 360 / 90,
        )),
        Dialect::HyprlandLua => Applied::Hypr(format!(
            "eval hl.monitor({{output={}, mode=\"{size}@{}\", position=\"{x}x{y}\", scale={}, transform={}, vrr={hypr_vrr}}})",
            lua_str(output),
            num(m.hz),
            num(m.scale),
            m.transform % 360 / 90,
        )),
        Dialect::Niri => {
            let transform = match m.transform % 360 / 90 {
                1 => "90",
                2 => "180",
                3 => "270",
                _ => "Normal",
            };
            let action = |action: Value| json!({"Output": {"output": output, "action": action}});
            Applied::Niri(vec![
                action(json!({"Mode": {"mode": {"Specific": {
                    "width": m.width, "height": m.height, "refresh": hz(m.hz),
                }}}})),
                action(json!({"Scale": {"scale": {"Specific": m.scale}}})),
                action(json!({"Transform": {"transform": transform}})),
                action(json!({"Vrr": {"vrr": {"vrr": on, "on_demand": m.vrr == "juego"}}})),
            ])
        }
        Dialect::Sway => Applied::Sway(format!(
            "output {output} mode {size}@{}Hz scale {} transform {} adaptive_sync {}",
            num(m.hz),
            num(m.scale),
            rotation(m.transform),
            if on { "on" } else { "off" },
        )),
        Dialect::Mango => Applied::Randr(vec![
            "wlr-randr".into(),
            "--output".into(),
            output.into(),
            "--mode".into(),
            format!("{size}@{}Hz", num(m.hz)),
            "--scale".into(),
            num(m.scale),
            "--transform".into(),
            rotation(m.transform),
            "--adaptive-sync".into(),
            if on { "enabled" } else { "disabled" }.into(),
        ]),
    }
}

/// Prende o apaga todas las pantallas.
pub fn power_args(dialect: Dialect, on: bool) -> Applied {
    let word = if on { "on" } else { "off" };
    match dialect {
        Dialect::Hyprland => Applied::Hypr(format!("dispatch dpms {word}")),
        Dialect::HyprlandLua => {
            Applied::Hypr(format!("dispatch hl.dsp.dpms({{action=\"{word}\"}})"))
        }
        Dialect::Niri => {
            let action = if on {
                "PowerOnMonitors"
            } else {
                "PowerOffMonitors"
            };
            Applied::Niri(vec![json!({"Action": {action: {}}})])
        }
        Dialect::Sway => Applied::Sway(format!("output * power {word}")),
        Dialect::Mango => Applied::Randr(vec!["wlopm".into(), format!("--{word}"), "*".into()]),
    }
}

/// Si el monitor quedó como se pidió (Hyprland con Lua contesta `ok` aunque un campo
/// esté mal). La escala vale también ajustada como la ajusta Hyprland. El VRR no se
/// mira: con "juego" se prende solo en pantalla completa.
pub fn took_effect(monitor: &Monitor, m: &OutputCfg) -> bool {
    let snapped = hyprland_scale(m.width, m.height, m.scale);
    monitor.mode.width == m.width
        && monitor.mode.height == m.height
        && (monitor.mode.hz - m.hz).abs() <= 1.0
        && [m.scale, snapped]
            .iter()
            .any(|scale| (monitor.scale - scale).abs() < 0.01)
        && monitor.transform == m.transform % 360
}

/// La escala que usa Hyprland en un modo de `width`x`height` cuando se le pide `scale`.
/// Si no da píxeles enteros, busca la k/120 válida más cercana (primero la de arriba).
/// Hace las mismas cuentas que `CMonitor::applyMonitorRule` de Hyprland 0.57.
pub fn hyprland_scale(width: u32, height: u32, scale: f64) -> f64 {
    let (width, height) = (f64::from(width), f64::from(height));
    let clean = |s: f64| {
        let (x, y) = (width / s, height / s);
        x == x.round() && y == y.round()
    };
    if clean(scale) {
        return scale;
    }
    // Hyprland lo redondea en un `float`.
    let search = f64::from((scale * 120.0).round() as f32);
    if clean(search / 120.0) {
        return search / 120.0;
    }
    for i in 1..90 {
        let up = (search + f64::from(i)) / 120.0;
        if clean(up) {
            return up;
        }
        let down = (search - f64::from(i)) / 120.0;
        if clean(down) {
            return down;
        }
    }
    scale
}

/// Un pedido al socket de Hyprland, con tiempo límite.
fn hypr_request(env: &Env, command: &str) -> io::Result<String> {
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
    let path = runtime.join("hypr").join(signature).join(".socket.sock");
    let mut stream = limited(UnixStream::connect(path)?)?;
    stream.write_all(command.as_bytes())?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply)?;
    Ok(reply)
}

/// Un pedido al socket de Niri, con tiempo límite. Da lo que contestó dentro de `Ok`.
fn niri_request(env: &Env, message: &Value) -> io::Result<Value> {
    let path = env
        .get("NIRI_SOCKET")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "falta NIRI_SOCKET"))?;
    let mut stream = limited(UnixStream::connect(path)?)?;
    stream.write_all(format!("{message}\n").as_bytes())?;
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply)?;
    let mut reply: Value = serde_json::from_str(&reply)?;
    match reply.get_mut("Ok") {
        Some(ok) => Ok(ok.take()),
        None => Err(io::Error::other(format!("Niri rechazó el pedido: {reply}"))),
    }
}

/// Un pedido al socket de Sway, con tiempo límite.
fn sway_request(env: &Env, kind: u32, payload: &str) -> io::Result<Value> {
    sway::request(&mut limited(sway::connect(env)?)?, kind, payload)
}

/// Un compositor colgado no traba al trabajador (ni su plazo de 15 s) para siempre.
fn limited(stream: UnixStream) -> io::Result<UnixStream> {
    stream.set_read_timeout(Some(SOCKET_WAIT))?;
    stream.set_write_timeout(Some(SOCKET_WAIT))?;
    Ok(stream)
}

/// Le manda `applied` al compositor.
fn run(env: &Env, applied: &Applied) -> Result<(), String> {
    match applied {
        Applied::Hypr(command) => {
            let reply = hypr_request(env, command).map_err(|e| e.to_string())?;
            if reply.trim() == "ok" {
                Ok(())
            } else {
                Err(format!("Hyprland contestó: {}", reply.trim()))
            }
        }
        Applied::Niri(requests) => requests.iter().try_for_each(|request| {
            niri_request(env, request)
                .map(drop)
                .map_err(|e| e.to_string())
        }),
        Applied::Sway(command) => {
            let reply = sway_request(env, sway::RUN_COMMAND, command).map_err(|e| e.to_string())?;
            if reply[0]["success"] == true {
                Ok(())
            } else {
                let why = reply[0]["error"].as_str().unwrap_or("rechazó el pedido");
                Err(format!("Sway: {why}"))
            }
        }
        Applied::Randr(argv) => {
            let (prog, args) = argv.split_first().ok_or("no hay nada que correr")?;
            let path = cmd::which(prog, env.get("PATH").map(String::as_str))
                .ok_or_else(|| format!("no está instalado {prog}"))?;
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            cmd::run(path, &args, PROGRAM_WAIT)
                .map(drop)
                .map_err(|e| e.to_string())
        }
    }
}

/// Lee los monitores del compositor.
fn read(kind: Kind, env: &Env) -> Result<Vec<Monitor>, String> {
    let fail = |e: io::Error| e.to_string();
    let invalid = |e: serde_json::Error| format!("respuesta inválida: {e}");
    match kind {
        Kind::Hyprland => {
            let reply = hypr_request(env, "j/monitors all").map_err(fail)?;
            Ok(parse_hyprland(
                &serde_json::from_str(&reply).map_err(invalid)?,
            ))
        }
        Kind::Niri => Ok(parse_niri(
            &niri_request(env, &json!("Outputs")).map_err(fail)?,
        )),
        Kind::Sway => Ok(parse_sway(
            &sway_request(env, sway::GET_OUTPUTS, "").map_err(fail)?,
        )),
        Kind::Mango => {
            let path = cmd::which("wlr-randr", env.get("PATH").map(String::as_str))
                .ok_or("no está instalado wlr-randr")?;
            let reply = cmd::run(path, &["--json"], PROGRAM_WAIT).map_err(fail)?;
            Ok(parse_wlr_randr(
                &serde_json::from_str(&reply).map_err(invalid)?,
            ))
        }
    }
}

/// Si el Hyprland que corre se configura con Lua, mirando `j/version`.
fn hyprland_is_lua(env: &Env) -> bool {
    let Ok(reply) = hypr_request(env, "j/version") else {
        return false;
    };
    let Ok(version) = serde_json::from_str::<Value>(&reply) else {
        return false;
    };
    ["version", "tag"]
        .iter()
        .filter_map(|key| version[key].as_str())
        .any(hyprland_lua)
}

/// El compositor que corre y, para Hyprland, si usa Lua (se averigua al primer uso: al
/// arrancar no se le pregunta nada al compositor).
struct Live<'a> {
    env: &'a Env,
    kind: Option<Kind>,
    lua: Cell<Option<bool>>,
    poll: Duration,
    settle: Duration,
}

impl Live<'_> {
    fn dialect(&self) -> Result<Dialect, String> {
        let kind = self.kind.ok_or("compositor desconocido")?;
        if kind != Kind::Hyprland {
            return Ok(kind.into());
        }
        let lua = match self.lua.get() {
            Some(lua) => lua,
            None => {
                let lua = hyprland_is_lua(self.env);
                self.lua.set(Some(lua));
                lua
            }
        };
        Ok(if lua {
            Dialect::HyprlandLua
        } else {
            Dialect::Hyprland
        })
    }

    /// Manda lo que arma `args`. Si Hyprland no conoce `keyword`, pasa a Lua y reintenta.
    /// Da la forma que se usó.
    fn send(&self, args: impl Fn(Dialect) -> Applied) -> Result<Dialect, String> {
        let dialect = self.dialect()?;
        match run(self.env, &args(dialect)) {
            // `keyword` ya no existe; `dispatch` con la forma vieja da un error de Lua.
            Err(e)
                if dialect == Dialect::Hyprland
                    && (e.contains("unknown request")
                        || e.contains("dispatch in lua is a shorthand")) =>
            {
                self.lua.set(Some(true));
                run(self.env, &args(Dialect::HyprlandLua)).map(|()| Dialect::HyprlandLua)
            }
            result => result.map(|()| dialect),
        }
    }

    fn query(&self) -> Result<Vec<Monitor>, String> {
        read(self.kind.ok_or("compositor desconocido")?, self.env)
    }

    /// Aplica y, con Lua, comprueba que haya quedado así. Hyprland lo aplica en el
    /// próximo cuadro, no al contestar: se lo vuelve a leer cada `poll` hasta `settle`.
    fn apply(&self, output: &str, m: &OutputCfg, pos: Pos) -> Result<(), String> {
        if self.send(|d| apply_args(d, output, m, pos))? != Dialect::HyprlandLua {
            return Ok(());
        }
        let deadline = Instant::now() + self.settle;
        loop {
            let monitors = self.query()?;
            let monitor = monitors.iter().find(|monitor| monitor.name == output);
            if monitor.is_some_and(|monitor| took_effect(monitor, m)) {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(format!("Hyprland no aplicó el cambio en {output}"));
            }
            std::thread::sleep(self.poll);
        }
    }

    fn power(&self, on: bool) -> Result<(), String> {
        self.send(|d| power_args(d, on)).map(drop)
    }
}

/// Cómo se está usando un monitor, para poder volver a eso.
fn current(monitor: &Monitor) -> OutputCfg {
    OutputCfg {
        width: monitor.mode.width,
        height: monitor.mode.height,
        hz: monitor.mode.hz,
        scale: monitor.scale,
        transform: monitor.transform,
        vrr: monitor.vrr.clone(),
    }
}

/// Cómo estaba un monitor antes de su primer cambio sin confirmar.
#[derive(Clone, Debug, PartialEq)]
struct Before {
    output: String,
    cfg: OutputCfg,
    pos: Pos,
}

/// Lee los monitores.
pub type Query<'a> = &'a dyn Fn() -> Result<Vec<Monitor>, String>;
/// Aplica un modo en un monitor, en una posición.
pub type Apply<'a> = &'a dyn Fn(&str, &OutputCfg, Pos) -> Result<(), String>;

/// Los cambios en vivo y su vuelta atrás.
pub struct Displays<'a> {
    pub query: Query<'a>,
    pub apply: Apply<'a>,
    pub wait: Duration,
    /// Cómo estaba cada monitor antes de su primer cambio sin confirmar, en el orden en
    /// que se cambiaron. Vacío = nada pendiente.
    before: Vec<Before>,
    /// El último monitor cambiado, mientras haya algo pendiente.
    pending: String,
    deadline: Option<Instant>,
    /// El último VRR pedido para cada monitor: el compositor solo dice si está prendido.
    asked_vrr: Vec<(String, String)>,
    /// Vueltas atrás que el compositor rechazó, para avisar.
    errors: Vec<String>,
}

impl<'a> Displays<'a> {
    pub fn new(query: Query<'a>, apply: Apply<'a>, wait: Duration) -> Self {
        Displays {
            query,
            apply,
            wait,
            before: Vec::new(),
            pending: String::new(),
            deadline: None,
            asked_vrr: Vec::new(),
            errors: Vec::new(),
        }
    }

    /// Los monitores como los informa el compositor, con `"juego"` donde fue lo último
    /// pedido. La VRR que se informa es lo que eligió la persona: en "solo en pantalla
    /// completa" el compositor dice prendido o apagado según haya una ventana así, y eso
    /// no cambia la elección.
    pub fn monitors(&self) -> Result<Vec<Monitor>, String> {
        let mut monitors = (self.query)()?;
        for monitor in &mut monitors {
            let asked = self
                .asked_vrr
                .iter()
                .find(|(name, _)| *name == monitor.name);
            if asked.is_some_and(|(_, vrr)| vrr == "juego") {
                monitor.vrr = "juego".into();
            }
        }
        Ok(monitors)
    }

    /// `Display` con los monitores de ahora (ninguno si no se pudieron leer).
    pub fn event(&self) -> Event {
        self.event_confirming(Vec::new())
    }

    /// `Display` que además nombra los monitores que se acaban de conservar.
    fn event_confirming(&self, confirmed: Vec<String>) -> Event {
        Event::Display {
            outputs: self.monitors().unwrap_or_default(),
            pending: self.pending.clone(),
            confirmed,
        }
    }

    /// Al arrancar: los monitores con "juego" guardado (`saved_juego`) cuentan como si se
    /// hubiera pedido en esta corrida. Si no, tras cada inicio de sesión la fila diría lo
    /// que informa el compositor (apagada sin pantalla completa) y el próximo cambio de
    /// escala o resolución la apagaría de verdad.
    pub fn seed_vrr(&mut self, outputs: Vec<String>) {
        for output in outputs {
            self.remember_vrr(&output, "juego");
        }
    }

    fn remember_vrr(&mut self, output: &str, vrr: &str) {
        self.asked_vrr.retain(|(name, _)| name != output);
        self.asked_vrr.push((output.into(), vrr.into()));
    }

    /// Aplica `m` en `output` y da 15 s para confirmarlo. Si el compositor lo rechaza,
    /// todo vuelve a como estaba antes del primer cambio sin confirmar.
    pub fn set(&mut self, output: &str, m: &OutputCfg, now: Instant) -> Result<Event, String> {
        let saved = self.before.iter().find(|b| b.output == output);
        let pos = match saved {
            Some(before) => before.pos,
            None => {
                let monitors = self
                    .monitors()
                    .map_err(|e| format!("no se pudo leer la pantalla: {e}"))?;
                // Solo un monitor que existe: el nombre termina dentro de un comando.
                let monitor = monitors
                    .iter()
                    .find(|monitor| monitor.name == output)
                    .ok_or_else(|| format!("no hay un monitor {output}"))?;
                let pos = (monitor.x, monitor.y);
                self.before.push(Before {
                    output: output.into(),
                    cfg: current(monitor),
                    pos,
                });
                pos
            }
        };
        // El plazo corre desde antes de aplicar: si algo se traba a la mitad, igual vence.
        self.deadline = Some(now + self.wait);
        if let Err(e) = (self.apply)(output, m, pos) {
            self.restore();
            return Err(format!("no se pudo aplicar: {e}"));
        }
        self.remember_vrr(output, &m.vrr);
        self.pending = output.into();
        Ok(self.event())
    }

    /// Vuelve cada monitor pendiente a como estaba, del último cambiado al primero. Los
    /// saca de a uno: si algo entra en pánico a la mitad, los que faltan siguen
    /// pendientes (con el plazo vencido) y el próximo `tick` los vuelve atrás.
    fn restore(&mut self) {
        while let Some(before) = self.before.pop() {
            match (self.apply)(&before.output, &before.cfg, before.pos) {
                Ok(()) => self.remember_vrr(&before.output, &before.cfg.vrr),
                Err(e) => self
                    .errors
                    .push(format!("no se pudo volver atrás en {}: {e}", before.output)),
            }
        }
        self.pending.clear();
        self.deadline = None;
    }

    /// Se queda con los cambios: el evento nombra los monitores conservados, en el orden
    /// en que se cambiaron. Sin nada pendiente (por ejemplo, porque ya venció el plazo) es
    /// un error: no hay nada que guardar.
    pub fn confirm(&mut self) -> Result<Event, String> {
        if self.before.is_empty() {
            self.pending.clear();
            self.deadline = None;
            return Err("no hay nada para confirmar: ya se volvió atrás".into());
        }
        let confirmed = self.before.drain(..).map(|b| b.output).collect();
        self.pending.clear();
        self.deadline = None;
        Ok(self.event_confirming(confirmed))
    }

    /// Vuelve atrás lo pendiente. Sin nada pendiente no hace nada.
    pub fn revert(&mut self) -> Option<Event> {
        if self.before.is_empty() {
            self.pending.clear();
            self.deadline = None;
            return None;
        }
        self.restore();
        Some(self.event())
    }

    /// Vuelve atrás si venció el plazo.
    pub fn tick(&mut self, now: Instant) -> Option<Event> {
        if self.deadline.is_some_and(|deadline| now >= deadline) {
            return self.revert();
        }
        None
    }

    /// Al terminar: lo que nadie confirmó vuelve atrás.
    pub fn finish(&mut self) -> Option<Event> {
        self.revert()
    }

    /// Las vueltas atrás que fallaron desde la última vez.
    pub fn take_errors(&mut self) -> Vec<String> {
        std::mem::take(&mut self.errors)
    }
}

/// Los monitores con la VRR "juego" (solo en pantalla completa) guardada en `pantallas`
/// de `~/.config/smooty/config.json`, lo que escribe la shell al conservar un cambio.
/// Sin el archivo, roto o sin `pantallas`, ninguno.
pub fn saved_juego(env: &Env) -> Vec<String> {
    let Some(home) = env.get("HOME").filter(|home| !home.is_empty()) else {
        return Vec::new();
    };
    let path = PathBuf::from(home).join(".config/smooty/config.json");
    let Some(config) = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    else {
        return Vec::new();
    };
    let Some(saved) = config["pantallas"].as_object() else {
        return Vec::new();
    };
    saved
        .iter()
        .filter(|(_, output)| output["vrr"] == "juego")
        .map(|(name, _)| name.clone())
        .collect()
}

/// Al arrancar emite la pantalla vacía, sin consultar al compositor (eso se pide al
/// abrir Pantalla); después atiende los pedidos hasta que se suelta el `Sender`, y
/// entonces vuelve atrás lo que nadie confirmó. La VRR "juego" guardada se recuerda
/// desde el arranque (`saved_juego`).
pub fn worker(env: Env, rx: Receiver<DisplayMsg>, emit: &dyn Fn(Event)) {
    emit(Event::Display {
        outputs: Vec::new(),
        pending: String::new(),
        confirmed: Vec::new(),
    });
    let live = Live {
        env: &env,
        kind: compositor::detect(&env),
        lua: Cell::new(None),
        poll: HYPR_POLL,
        settle: HYPR_SETTLE,
    };
    let query = || live.query();
    let apply = |output: &str, m: &OutputCfg, pos: Pos| live.apply(output, m, pos);
    let mut displays = Displays::new(&query, &apply, WAIT);
    displays.seed_vrr(saved_juego(&env));
    loop {
        let msg = match rx.recv_timeout(TICK) {
            Ok(msg) => Some(msg),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => {
                answer(&mut displays, emit, false, |d| Ok(d.finish()));
                return;
            }
        };
        if let Some(msg) = msg {
            // Después de un `set` que falló, la pantalla pudo volver atrás: se manda cómo
            // quedó. En los demás pedidos, el error solo.
            let changes = matches!(msg, DisplayMsg::Set { .. });
            answer(&mut displays, emit, changes, |d| handle(d, &live, msg));
        }
        // También entre pedidos seguidos: el plazo no espera a que haya silencio.
        answer(&mut displays, emit, false, |d| Ok(d.tick(Instant::now())));
    }
}

fn handle(displays: &mut Displays, live: &Live, msg: DisplayMsg) -> Result<Option<Event>, String> {
    match msg {
        DisplayMsg::Query => displays
            .monitors()
            .map(|outputs| {
                Some(Event::Display {
                    outputs,
                    pending: displays.pending.clone(),
                    confirmed: Vec::new(),
                })
            })
            .map_err(|e| format!("no se pudo leer la pantalla: {e}")),
        DisplayMsg::Set { output, mode } => displays.set(&output, &mode, Instant::now()).map(Some),
        DisplayMsg::Confirm => displays.confirm().map(Some),
        DisplayMsg::Revert => Ok(displays.revert()),
        DisplayMsg::Power(on) => live
            .power(on)
            .map(|()| None)
            .map_err(|e| format!("no se pudo prender o apagar las pantallas: {e}")),
    }
}

/// Corre `job` y emite lo que dé: primero el error, si hubo, y los de las vueltas atrás
/// que fallaron. Con `state_after_error`, o si `job` entró en pánico, sigue el estado
/// (pudo quedar vuelto atrás). Después de un pánico se sigue: lo pendiente se conserva
/// para poder volver atrás igual.
fn answer(
    displays: &mut Displays,
    emit: &dyn Fn(Event),
    state_after_error: bool,
    job: impl FnOnce(&mut Displays) -> Result<Option<Event>, String>,
) {
    let (failed, event) = match panic::catch_unwind(AssertUnwindSafe(|| job(displays))) {
        Ok(Ok(event)) => (None, event),
        Ok(Err(msg)) => (Some(msg), state_after_error.then(|| displays.event())),
        Err(payload) => (
            Some(format!("falló la pantalla: {}", panic_text(&*payload))),
            Some(displays.event()),
        ),
    };
    for msg in failed.into_iter().chain(displays.take_errors()) {
        emit(Event::error_from(SOURCE, msg));
    }
    if let Some(event) = event {
        emit(event);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::os::unix::net::UnixListener;
    use std::sync::{Arc, Mutex};

    use serde_json::json;

    use super::*;
    use crate::proto::Mode;

    fn mode(width: u32, height: u32, hz: f64) -> Mode {
        Mode { width, height, hz }
    }

    fn cfg(width: u32, height: u32, hz: f64, scale: f64, transform: u16, vrr: &str) -> OutputCfg {
        OutputCfg {
            width,
            height,
            hz,
            scale,
            transform,
            vrr: vrr.into(),
        }
    }

    /// El monitor de los 4 fixtures.
    fn dell() -> Monitor {
        Monitor {
            name: "DP-1".into(),
            desc: "Dell Inc. DELL U2723QE".into(),
            modes: vec![
                mode(2560, 1440, 143.998),
                mode(2560, 1440, 60.0),
                mode(1920, 1080, 60.0),
            ],
            mode: mode(2560, 1440, 143.998),
            scale: 1.25,
            transform: 90,
            vrr: "si".into(),
            x: 1920,
            y: 0,
        }
    }

    fn tv() -> Monitor {
        Monitor {
            name: "HDMI-A-1".into(),
            desc: "LG TV".into(),
            modes: vec![mode(1920, 1080, 60.0)],
            mode: mode(1920, 1080, 60.0),
            scale: 1.0,
            transform: 0,
            vrr: "no".into(),
            x: 0,
            y: 0,
        }
    }

    /// Cómo estaba el Dell antes de tocar nada.
    fn dell_before() -> OutputCfg {
        cfg(2560, 1440, 143.998, 1.25, 90, "si")
    }

    fn fixture(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn parse_each_compositor() {
        let hyprland = fixture(include_str!("../../tests/fixtures/display/hyprland.json"));
        let niri = fixture(include_str!("../../tests/fixtures/display/niri.json"));
        let sway = fixture(include_str!("../../tests/fixtures/display/sway.json"));
        let randr = fixture(include_str!("../../tests/fixtures/display/wlr-randr.json"));
        assert_eq!(parse_hyprland(&hyprland), vec![dell()]);
        assert_eq!(parse_niri(&niri), vec![dell()]);
        assert_eq!(parse_sway(&sway), vec![dell()]);
        assert_eq!(parse_wlr_randr(&randr), vec![dell()]);
        // La respuesta del socket de Niri trae el mapa envuelto.
        let reply = json!({"Ok": {"Outputs": niri}});
        assert_eq!(parse_niri(&reply), vec![dell()]);
    }

    #[test]
    fn apply_args_each_compositor() {
        let m = cfg(2560, 1440, 144.0, 1.5, 90, "juego");
        assert_eq!(
            apply_args(Dialect::Hyprland, "DP-1", &m, (1920, 0)),
            Applied::Hypr("keyword monitor DP-1,2560x1440@144,1920x0,1.5,transform,1,vrr,2".into())
        );
        assert_eq!(
            apply_args(Dialect::Niri, "DP-1", &m, (1920, 0)),
            Applied::Niri(vec![
                json!({"Output":{"output":"DP-1","action":{"Mode":{"mode":{"Specific":{"width":2560,"height":1440,"refresh":144.0}}}}}}),
                json!({"Output":{"output":"DP-1","action":{"Scale":{"scale":{"Specific":1.5}}}}}),
                json!({"Output":{"output":"DP-1","action":{"Transform":{"transform":"90"}}}}),
                json!({"Output":{"output":"DP-1","action":{"Vrr":{"vrr":{"vrr":true,"on_demand":true}}}}}),
            ])
        );
        assert_eq!(
            apply_args(Dialect::Sway, "DP-1", &m, (1920, 0)),
            Applied::Sway(
                "output DP-1 mode 2560x1440@144Hz scale 1.5 transform 90 adaptive_sync on".into()
            )
        );
        assert_eq!(
            apply_args(Dialect::Mango, "DP-1", &m, (1920, 0)),
            Applied::Randr(
                [
                    "wlr-randr",
                    "--output",
                    "DP-1",
                    "--mode",
                    "2560x1440@144Hz",
                    "--scale",
                    "1.5",
                    "--transform",
                    "90",
                    "--adaptive-sync",
                    "enabled",
                ]
                .map(String::from)
                .to_vec()
            )
        );

        // Sin rotar, con decimales y sin VRR.
        let m = cfg(1920, 1080, 59.951, 1.25, 0, "no");
        assert_eq!(
            apply_args(Dialect::Hyprland, "HDMI-A-1", &m, (1920, 0)),
            Applied::Hypr(
                "keyword monitor HDMI-A-1,1920x1080@59.951,1920x0,1.25,transform,0,vrr,0".into()
            )
        );
        let Applied::Niri(niri) = apply_args(Dialect::Niri, "HDMI-A-1", &m, (1920, 0)) else {
            panic!("Niri da pedidos de Niri");
        };
        assert_eq!(
            niri[2]["Output"]["action"]["Transform"]["transform"],
            "Normal"
        );
        assert_eq!(
            niri[3]["Output"]["action"]["Vrr"]["vrr"],
            json!({"vrr":false,"on_demand":false})
        );
        assert_eq!(
            apply_args(Dialect::Sway, "HDMI-A-1", &m, (1920, 0)),
            Applied::Sway(
                "output HDMI-A-1 mode 1920x1080@59.951Hz scale 1.25 transform normal adaptive_sync off"
                    .into()
            )
        );
        let Applied::Randr(randr) = apply_args(Dialect::Mango, "HDMI-A-1", &m, (1920, 0)) else {
            panic!("Mango da wlr-randr");
        };
        assert_eq!(randr[8..], ["normal", "--adaptive-sync", "disabled"]);

        // "Siempre": VRR sin el modo de pantalla completa.
        let m = cfg(2560, 1440, 144.0, 1.0, 270, "si");
        assert_eq!(
            apply_args(Dialect::Hyprland, "DP-1", &m, (1920, 0)),
            Applied::Hypr("keyword monitor DP-1,2560x1440@144,1920x0,1,transform,3,vrr,1".into())
        );
        let Applied::Niri(niri) = apply_args(Dialect::Niri, "DP-1", &m, (1920, 0)) else {
            panic!("Niri da pedidos de Niri");
        };
        assert_eq!(niri[2]["Output"]["action"]["Transform"]["transform"], "270");
        assert_eq!(
            niri[3]["Output"]["action"]["Vrr"]["vrr"],
            json!({"vrr":true,"on_demand":false})
        );
    }

    #[test]
    fn apply_args_hyprland_lua() {
        let m = cfg(2560, 1440, 144.0, 1.5, 90, "juego");
        assert_eq!(
            apply_args(Dialect::HyprlandLua, "DP-1", &m, (1920, 0)),
            Applied::Hypr(
                r#"eval hl.monitor({output="DP-1", mode="2560x1440@144", position="1920x0", scale=1.5, transform=1, vrr=2})"#
                    .into()
            )
        );
        let m = cfg(1920, 1080, 59.951, 1.0, 0, "no");
        assert_eq!(
            apply_args(Dialect::HyprlandLua, "HDMI-A-1", &m, (-1920, 360)),
            Applied::Hypr(
                r#"eval hl.monitor({output="HDMI-A-1", mode="1920x1080@59.951", position="-1920x360", scale=1, transform=0, vrr=0})"#
                    .into()
            )
        );
        // Un nombre raro no rompe la cadena de Lua.
        let Applied::Hypr(eval) = apply_args(Dialect::HyprlandLua, r#"a"b\c"#, &m, (0, 0)) else {
            panic!("Hyprland da un pedido de Hyprland");
        };
        assert!(eval.contains(r#"output="a\"b\\c""#), "{eval}");
    }

    #[test]
    fn hyprland_lua_by_version() {
        assert!(hyprland_lua("v0.57.2"));
        assert!(hyprland_lua("0.57.0"));
        assert!(hyprland_lua("0.60.1"));
        assert!(hyprland_lua("1.0.0"));
        assert!(!hyprland_lua("v0.56.3"));
        assert!(!hyprland_lua("0.53.1"));
        assert!(!hyprland_lua(""));
        assert!(!hyprland_lua("raro"));
    }

    #[test]
    fn took_effect_compares_mode_scale_and_rotation() {
        // Pedido a 144 Hz, quedó en 143,998: es lo mismo.
        assert!(took_effect(
            &dell(),
            &cfg(2560, 1440, 144.0, 1.25, 90, "no")
        ));
        assert!(!took_effect(
            &dell(),
            &cfg(1920, 1080, 60.0, 1.25, 90, "si")
        ));
        assert!(!took_effect(
            &dell(),
            &cfg(2560, 1440, 60.0, 1.25, 90, "si")
        ));
        assert!(!took_effect(
            &dell(),
            &cfg(2560, 1440, 143.998, 1.5, 90, "si")
        ));
        assert!(!took_effect(
            &dell(),
            &cfg(2560, 1440, 143.998, 1.25, 0, "si")
        ));
    }

    #[test]
    fn power_args_each_compositor() {
        assert_eq!(
            power_args(Dialect::Hyprland, false),
            Applied::Hypr("dispatch dpms off".into())
        );
        assert_eq!(
            power_args(Dialect::Hyprland, true),
            Applied::Hypr("dispatch dpms on".into())
        );
        assert_eq!(
            power_args(Dialect::Niri, false),
            Applied::Niri(vec![json!({"Action":{"PowerOffMonitors":{}}})])
        );
        assert_eq!(
            power_args(Dialect::Niri, true),
            Applied::Niri(vec![json!({"Action":{"PowerOnMonitors":{}}})])
        );
        assert_eq!(
            power_args(Dialect::Sway, false),
            Applied::Sway("output * power off".into())
        );
        assert_eq!(
            power_args(Dialect::Mango, true),
            Applied::Randr(["wlopm", "--on", "*"].map(String::from).to_vec())
        );
        assert_eq!(
            power_args(Dialect::HyprlandLua, false),
            Applied::Hypr(r#"dispatch hl.dsp.dpms({action="off"})"#.into())
        );
        assert_eq!(
            power_args(Dialect::HyprlandLua, true),
            Applied::Hypr(r#"dispatch hl.dsp.dpms({action="on"})"#.into())
        );
    }

    #[test]
    fn missing_program_is_reported() {
        let env = Env::from([("PATH".to_string(), String::new())]);
        assert_eq!(
            run(&env, &power_args(Dialect::Mango, false)),
            Err("no está instalado wlopm".to_string())
        );
    }

    /// Un compositor de mentira: anota lo que se le aplica y lo refleja en lo que
    /// informa. Como Hyprland, de la VRR dice si está activa ahora: con "juego" y sin
    /// una ventana en pantalla completa, apagada. Rechaza los modos de ancho 1.
    struct Fake {
        monitors: RefCell<Vec<Monitor>>,
        applied: RefCell<Vec<(String, OutputCfg)>>,
        /// La posición de cada `apply`, en el mismo orden.
        positions: RefCell<Vec<Pos>>,
        broken: RefCell<bool>,
        /// Entra en pánico al aplicar en este monitor.
        panics_on: RefCell<String>,
    }

    impl Fake {
        fn new() -> Fake {
            Fake {
                monitors: RefCell::new(vec![dell(), tv()]),
                applied: RefCell::default(),
                positions: RefCell::default(),
                broken: RefCell::new(false),
                panics_on: RefCell::default(),
            }
        }

        fn query(&self) -> Result<Vec<Monitor>, String> {
            Ok(self.monitors.borrow().clone())
        }

        fn apply(&self, output: &str, m: &OutputCfg, pos: Pos) -> Result<(), String> {
            self.applied.borrow_mut().push((output.into(), m.clone()));
            self.positions.borrow_mut().push(pos);
            assert_ne!(*self.panics_on.borrow(), output, "pánico de prueba");
            if m.width == 1 || *self.broken.borrow() {
                return Err("modo no admitido".into());
            }
            let mut monitors = self.monitors.borrow_mut();
            let monitor = monitors.iter_mut().find(|x| x.name == output).unwrap();
            monitor.mode = mode(m.width, m.height, m.hz);
            monitor.scale = m.scale;
            monitor.transform = m.transform;
            monitor.vrr = if m.vrr == "si" { "si" } else { "no" }.into();
            Ok(())
        }

        fn applied(&self) -> Vec<(String, OutputCfg)> {
            self.applied.borrow().clone()
        }
    }

    fn on(output: &str, m: OutputCfg) -> (String, OutputCfg) {
        (output.into(), m)
    }

    fn pending(event: &Event) -> &str {
        let Event::Display { pending, .. } = event else {
            panic!("se esperaba display: {event:?}");
        };
        pending
    }

    fn confirmed(event: &Event) -> &[String] {
        let Event::Display { confirmed, .. } = event else {
            panic!("se esperaba display: {event:?}");
        };
        confirmed
    }

    fn outputs(event: &Event) -> &[Monitor] {
        let Event::Display { outputs, .. } = event else {
            panic!("se esperaba display: {event:?}");
        };
        outputs
    }

    const WAIT: Duration = Duration::from_secs(15);

    fn secs(s: f64) -> Duration {
        Duration::from_secs_f64(s)
    }

    fn fhd() -> OutputCfg {
        cfg(1920, 1080, 60.0, 1.0, 0, "no")
    }

    #[test]
    fn revert_after_deadline() {
        let fake = Fake::new();
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);
        let t0 = Instant::now();

        let event = displays.set("DP-1", &fhd(), t0).unwrap();
        assert_eq!(pending(&event), "DP-1");
        assert!(confirmed(&event).is_empty());
        assert_eq!(outputs(&event)[0].mode, mode(1920, 1080, 60.0));

        assert_eq!(displays.tick(t0 + secs(14.9)), None);
        assert_eq!(fake.applied(), vec![on("DP-1", fhd())]);

        let event = displays.tick(t0 + secs(15.1)).expect("venció el plazo");
        assert_eq!(pending(&event), "");
        // Volver atrás no conserva nada.
        assert!(confirmed(&event).is_empty());
        assert_eq!(outputs(&event), [dell(), tv()]);
        assert_eq!(
            fake.applied(),
            vec![on("DP-1", fhd()), on("DP-1", dell_before())]
        );
        // Ya no queda nada por revertir.
        assert_eq!(displays.tick(t0 + secs(40.0)), None);
        assert_eq!(fake.applied().len(), 2);
    }

    #[test]
    fn confirm_keeps() {
        let fake = Fake::new();
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);
        let t0 = Instant::now();

        displays.set("DP-1", &fhd(), t0).unwrap();
        let event = displays.confirm().unwrap();
        assert_eq!(pending(&event), "");
        assert_eq!(confirmed(&event), ["DP-1"]);
        let dp = &outputs(&event)[0];
        assert_eq!(
            (dp.mode.clone(), dp.scale, dp.transform),
            (mode(1920, 1080, 60.0), 1.0, 0)
        );
        assert_eq!(dp.vrr, "no");

        assert_eq!(displays.tick(t0 + secs(20.0)), None);
        assert_eq!(displays.finish(), None);
        assert_eq!(fake.applied(), vec![on("DP-1", fhd())]);
    }

    #[test]
    fn second_set_keeps_first_previous() {
        let fake = Fake::new();
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);
        let t0 = Instant::now();
        let second = cfg(2560, 1440, 60.0, 1.5, 180, "si");

        displays.set("DP-1", &fhd(), t0).unwrap();
        displays.set("DP-1", &second, t0 + secs(5.0)).unwrap();
        // El segundo cambio vuelve a dar 15 s.
        assert_eq!(displays.tick(t0 + secs(16.0)), None);

        let event = displays.revert().expect("había algo pendiente");
        assert_eq!(pending(&event), "");
        assert!(confirmed(&event).is_empty());
        assert_eq!(
            fake.applied(),
            vec![
                on("DP-1", fhd()),
                on("DP-1", second),
                on("DP-1", dell_before())
            ]
        );
        assert_eq!(outputs(&event)[0], dell());
    }

    #[test]
    fn two_monitors_revert_all() {
        let fake = Fake::new();
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);
        let t0 = Instant::now();
        let tv_new = cfg(1920, 1080, 60.0, 2.0, 0, "no");

        displays.set("DP-1", &fhd(), t0).unwrap();
        let event = displays.set("HDMI-A-1", &tv_new, t0 + secs(1.0)).unwrap();
        assert_eq!(pending(&event), "HDMI-A-1");

        let event = displays.tick(t0 + secs(16.5)).expect("venció el plazo");
        assert_eq!(pending(&event), "");
        assert_eq!(outputs(&event), [dell(), tv()]);
        assert_eq!(
            fake.applied(),
            vec![
                on("DP-1", fhd()),
                on("HDMI-A-1", tv_new),
                on("HDMI-A-1", cfg(1920, 1080, 60.0, 1.0, 0, "no")),
                on("DP-1", dell_before()),
            ]
        );
    }

    #[test]
    fn confirm_names_every_kept_monitor() {
        let fake = Fake::new();
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);
        let t0 = Instant::now();

        displays.set("DP-1", &fhd(), t0).unwrap();
        displays
            .set("DP-1", &cfg(1920, 1080, 60.0, 1.5, 0, "no"), t0)
            .unwrap();
        displays
            .set("HDMI-A-1", &cfg(1920, 1080, 60.0, 2.0, 0, "no"), t0)
            .unwrap();
        let event = displays.confirm().unwrap();
        assert_eq!(confirmed(&event), ["DP-1", "HDMI-A-1"]);
        assert_eq!(outputs(&event)[1].scale, 2.0);
        // Lo próximo ya no nombra nada: lo conservado no se vuelve a conservar.
        let event = displays.set("DP-1", &fhd(), t0).unwrap();
        assert!(confirmed(&event).is_empty());
        assert_eq!(confirmed(&displays.confirm().unwrap()), ["DP-1"]);
    }

    #[test]
    fn rejected_set_is_never_confirmed() {
        let fake = Fake::new();
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);
        let t0 = Instant::now();

        // Un monitor que no existe se rechaza sin quedar pendiente.
        assert!(displays.set("DP-9", &fhd(), t0).is_err());
        displays
            .set("HDMI-A-1", &cfg(1920, 1080, 60.0, 2.0, 0, "no"), t0)
            .unwrap();
        assert_eq!(confirmed(&displays.confirm().unwrap()), ["HDMI-A-1"]);
    }

    #[test]
    fn revert_without_pending_does_nothing() {
        let fake = Fake::new();
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);

        assert_eq!(displays.revert(), None);
        displays.set("DP-1", &fhd(), Instant::now()).unwrap();
        displays.confirm().unwrap();
        assert_eq!(displays.revert(), None);
        assert_eq!(displays.finish(), None);
        assert_eq!(fake.applied(), vec![on("DP-1", fhd())]);
    }

    #[test]
    fn apply_error_reports_and_clears() {
        let fake = Fake::new();
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);
        let t0 = Instant::now();
        let bad = cfg(1, 1, 60.0, 1.0, 0, "no");

        // Un cambio bueno y después uno que el compositor rechaza: vuelve a lo de antes
        // del primero.
        displays.set("DP-1", &fhd(), t0).unwrap();
        assert_eq!(
            displays.set("DP-1", &bad, t0 + secs(1.0)),
            Err("no se pudo aplicar: modo no admitido".to_string())
        );
        assert_eq!(
            fake.applied(),
            vec![
                on("DP-1", fhd()),
                on("DP-1", bad.clone()),
                on("DP-1", dell_before())
            ]
        );
        let event = displays.event();
        assert_eq!(pending(&event), "");
        assert_eq!(outputs(&event)[0], dell());
        assert_eq!(displays.tick(t0 + secs(30.0)), None);
        assert_eq!(fake.applied().len(), 3);

        // Solo el cambio malo: se vuelve igual a lo de antes.
        assert!(displays.set("DP-1", &bad, t0).is_err());
        assert_eq!(
            fake.applied()[3..],
            [on("DP-1", bad), on("DP-1", dell_before())]
        );
        assert!(displays.take_errors().is_empty());
    }

    #[test]
    fn failed_revert_is_reported() {
        let fake = Fake::new();
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);

        displays.set("DP-1", &fhd(), Instant::now()).unwrap();
        *fake.broken.borrow_mut() = true;
        let event = displays.revert().expect("había algo pendiente");
        assert_eq!(pending(&event), "");
        assert_eq!(
            displays.take_errors(),
            vec!["no se pudo volver atrás en DP-1: modo no admitido".to_string()]
        );
        assert!(displays.take_errors().is_empty());
    }

    #[test]
    fn unknown_monitor_is_not_touched() {
        let fake = Fake::new();
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);

        assert_eq!(
            displays.set("DP-9; exec rm", &fhd(), Instant::now()),
            Err("no hay un monitor DP-9; exec rm".to_string())
        );
        assert_eq!(fake.applied(), vec![]);
        assert_eq!(displays.revert(), None);
    }

    #[test]
    fn finish_reverts_pending() {
        let fake = Fake::new();
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);

        displays.set("DP-1", &fhd(), Instant::now()).unwrap();
        let event = displays.finish().expect("había algo pendiente");
        assert_eq!(pending(&event), "");
        assert_eq!(
            fake.applied(),
            vec![on("DP-1", fhd()), on("DP-1", dell_before())]
        );
    }

    #[test]
    fn juego_is_kept_when_on() {
        let fake = Fake::new();
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);
        let t0 = Instant::now();
        let game = cfg(2560, 1440, 143.998, 1.25, 90, "juego");

        let event = displays.set("DP-1", &game, t0).unwrap();
        // Sin una ventana en pantalla completa el compositor la da apagada; como lo
        // último pedido fue "juego", se informa "juego".
        assert_eq!(fake.query().unwrap()[0].vrr, "no");
        assert_eq!(outputs(&event)[0].vrr, "juego");
        assert_eq!(outputs(&event)[1].vrr, "no");
        let event = displays.confirm().unwrap();
        assert_eq!(confirmed(&event), ["DP-1"]);
        assert_eq!(outputs(&event)[0].vrr, "juego");

        // Con un juego en pantalla completa la prende: sigue siendo "juego".
        fake.monitors.borrow_mut()[0].vrr = "si".into();
        assert_eq!(outputs(&displays.event())[0].vrr, "juego");

        // Lo de antes de otro cambio también se guarda con "juego".
        displays.set("DP-1", &fhd(), t0).unwrap();
        assert_eq!(outputs(&displays.event())[0].vrr, "no");
        displays.revert().unwrap();
        assert_eq!(fake.applied().last(), Some(&on("DP-1", game)));
        assert_eq!(outputs(&displays.event())[0].vrr, "juego");

        // Lo pedido explícito se informa como lo dice el compositor.
        displays
            .set("DP-1", &cfg(2560, 1440, 143.998, 1.25, 90, "si"), t0)
            .unwrap();
        assert_eq!(outputs(&displays.event())[0].vrr, "si");
        // Sin pedidos, como lo dice el compositor.
        assert_eq!(outputs(&displays.event())[1].vrr, "no");
    }

    #[test]
    fn saved_juego_survives_a_restart() {
        // El núcleo arranca de nuevo (cada sesión): el compositor dice "no" porque no hay
        // una ventana en pantalla completa, pero lo guardado es "juego".
        let fake = Fake::new();
        fake.monitors.borrow_mut()[0].vrr = "no".into();
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);
        displays.seed_vrr(vec!["DP-1".to_string()]);
        let t0 = Instant::now();
        let event = displays.event();
        assert_eq!(outputs(&event)[0].vrr, "juego");
        assert_eq!(outputs(&event)[1].vrr, "no");

        // Un cambio de escala que copia la fila (como `display.js`) conserva "juego".
        let scaled = cfg(2560, 1440, 143.998, 1.5, 90, "juego");
        displays.set("DP-1", &scaled, t0).unwrap();
        assert_eq!(outputs(&displays.event())[0].vrr, "juego");
        let event = displays.confirm().unwrap();
        assert_eq!(outputs(&event)[0].vrr, "juego");

        // Pasar a "no" y volver atrás devuelve "juego", no lo que informaba el compositor.
        displays
            .set("DP-1", &cfg(2560, 1440, 143.998, 1.5, 90, "no"), t0)
            .unwrap();
        assert_eq!(outputs(&displays.event())[0].vrr, "no");
        displays.revert().unwrap();
        assert_eq!(
            fake.applied().last(),
            Some(&on("DP-1", cfg(2560, 1440, 143.998, 1.5, 90, "juego")))
        );
        assert_eq!(outputs(&displays.event())[0].vrr, "juego");
    }

    #[test]
    fn saved_vrr_reads_pantallas() {
        let home = tempfile::tempdir().unwrap();
        let env = Env::from([(
            "HOME".to_string(),
            home.path().to_string_lossy().into_owned(),
        )]);
        // Sin config.json, nada.
        assert!(saved_juego(&env).is_empty());
        let dir = home.path().join(".config/smooty");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("config.json"),
            r#"{"pantallas":{"DP-1":{"w":2560,"vrr":"juego"},"HDMI-A-1":{"vrr":"si"},"eDP-1":{"vrr":"no"},"X":7}}"#,
        )
        .unwrap();
        assert_eq!(saved_juego(&env), ["DP-1"]);
        // Roto o sin pantallas: nada.
        std::fs::write(dir.join("config.json"), "{roto").unwrap();
        assert!(saved_juego(&env).is_empty());
        std::fs::write(dir.join("config.json"), r#"{"pantallas":[]}"#).unwrap();
        assert!(saved_juego(&env).is_empty());
        assert!(saved_juego(&Env::new()).is_empty());
    }

    #[test]
    fn confirm_without_pending_is_an_error() {
        let fake = Fake::new();
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);
        let t0 = Instant::now();
        let late = Err("no hay nada para confirmar: ya se volvió atrás".to_string());

        assert_eq!(displays.confirm(), late);
        // Venció el plazo y volvió atrás: un "Mantener" tardío no guarda nada.
        displays.set("DP-1", &fhd(), t0).unwrap();
        assert!(displays.tick(t0 + secs(15.1)).is_some());
        assert_eq!(displays.confirm(), late);
        assert_eq!(
            fake.applied(),
            vec![on("DP-1", fhd()), on("DP-1", dell_before())]
        );
    }

    #[test]
    fn position_is_kept_on_apply_and_revert() {
        let fake = Fake::new();
        {
            // DP-1 a la izquierda, la tele a la derecha.
            let mut monitors = fake.monitors.borrow_mut();
            (monitors[0].x, monitors[0].y) = (0, 0);
            (monitors[1].x, monitors[1].y) = (2560, 180);
        }
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);
        let t0 = Instant::now();

        displays.set("DP-1", &fhd(), t0).unwrap();
        displays
            .set("DP-1", &cfg(2560, 1440, 60.0, 1.0, 0, "no"), t0)
            .unwrap();
        displays.set("HDMI-A-1", &fhd(), t0).unwrap();
        displays.revert().unwrap();
        assert_eq!(
            fake.applied(),
            vec![
                on("DP-1", fhd()),
                on("DP-1", cfg(2560, 1440, 60.0, 1.0, 0, "no")),
                on("HDMI-A-1", fhd()),
                on("HDMI-A-1", cfg(1920, 1080, 60.0, 1.0, 0, "no")),
                on("DP-1", dell_before()),
            ]
        );
        assert_eq!(
            *fake.positions.borrow(),
            [(0, 0), (0, 0), (2560, 180), (2560, 180), (0, 0)]
        );
        // Y así lo pide Hyprland: con la posición, no con `auto`.
        assert_eq!(
            apply_args(Dialect::Hyprland, "DP-1", &dell_before(), (0, 0)),
            Applied::Hypr(
                "keyword monitor DP-1,2560x1440@143.998,0x0,1.25,transform,1,vrr,1".into()
            )
        );
    }

    #[test]
    fn panic_while_reverting_keeps_the_rest() {
        let fake = Fake::new();
        let (query, apply) = (
            || fake.query(),
            |o: &str, m: &OutputCfg, p: Pos| fake.apply(o, m, p),
        );
        let mut displays = Displays::new(&query, &apply, WAIT);
        let t0 = Instant::now();

        displays.set("DP-1", &fhd(), t0).unwrap();
        displays
            .set("HDMI-A-1", &cfg(1920, 1080, 60.0, 2.0, 0, "no"), t0)
            .unwrap();
        *fake.panics_on.borrow_mut() = "HDMI-A-1".into();
        let reverted = panic::catch_unwind(AssertUnwindSafe(|| displays.revert()));
        assert!(reverted.is_err());
        fake.panics_on.borrow_mut().clear();

        // DP-1 sigue pendiente y vuelve con el próximo `tick` (el plazo ya corría).
        let event = displays.tick(t0 + secs(15.1)).expect("quedaba DP-1");
        assert_eq!(pending(&event), "");
        assert_eq!(fake.applied().last(), Some(&on("DP-1", dell_before())));
        assert_eq!(displays.tick(t0 + secs(30.0)), None);
    }

    /// Un Hyprland de mentira que nunca muestra el cambio.
    const NEVER: usize = usize::MAX;

    /// Un Hyprland de mentira en `<dir>/hypr/sig/.socket.sock`. Anota cada pedido y
    /// contesta con `version`. Con `lua`, no conoce `keyword` y un `dispatch` con la
    /// forma vieja da el error de Lua con la nota. `j/monitors all` da el fixture hasta
    /// que se leyó `changes_after` veces; desde ahí, el Dell como `fhd()` (así se ve que
    /// Hyprland aplica en el próximo cuadro, no al contestar).
    fn fake_hyprland(
        version: &str,
        lua: bool,
        changes_after: usize,
    ) -> (tempfile::TempDir, Env, Arc<Mutex<Vec<String>>>) {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("hypr/sig");
        std::fs::create_dir_all(&socket).unwrap();
        let listener = UnixListener::bind(socket.join(".socket.sock")).unwrap();
        let log = Arc::new(Mutex::new(Vec::new()));
        let version = json!({"version": version}).to_string();
        let before = include_str!("../../tests/fixtures/display/hyprland.json").to_string();
        let mut after: Value = serde_json::from_str(&before).unwrap();
        for (key, value) in [
            ("width", json!(1920)),
            ("height", json!(1080)),
            ("refreshRate", json!(60.0)),
            ("scale", json!(1.0)),
            ("transform", json!(0)),
        ] {
            after[0][key] = value;
        }
        let after = after.to_string();
        {
            let log = log.clone();
            std::thread::spawn(move || {
                let mut reads = 0;
                for stream in listener.incoming() {
                    let Ok(mut stream) = stream else { return };
                    let mut buf = [0; 4096];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let request = String::from_utf8_lossy(&buf[..n]).into_owned();
                    let reply = match request.as_str() {
                        "j/version" => version.as_str(),
                        "j/monitors all" => {
                            reads += 1;
                            if reads > changes_after {
                                &after
                            } else {
                                &before
                            }
                        }
                        r if r.starts_with("keyword") && lua => "unknown request",
                        r if r.starts_with("dispatch ") && !r.contains('(') && lua => {
                            "[string \"return hl.dispatch(dpms off)\"]:1: ')' expected near 'off'\n\n → Note: dispatch in lua is a shorthand for hl.dispatch(...), your syntax might need to be updated."
                        }
                        _ => "ok",
                    };
                    log.lock().unwrap().push(request);
                    let _ = stream.write_all(reply.as_bytes());
                }
            });
        }
        let env = Env::from([
            ("HYPRLAND_INSTANCE_SIGNATURE".to_string(), "sig".to_string()),
            (
                "XDG_RUNTIME_DIR".to_string(),
                dir.path().to_string_lossy().into_owned(),
            ),
        ]);
        (dir, env, log)
    }

    /// Con esperas cortas, para que la suite no tarde.
    fn live(env: &Env) -> Live<'_> {
        Live {
            env,
            kind: Some(Kind::Hyprland),
            lua: Cell::new(None),
            poll: Duration::from_millis(5),
            settle: Duration::from_millis(300),
        }
    }

    fn reads(log: &[String]) -> usize {
        log.iter().filter(|r| *r == "j/monitors all").count()
    }

    #[test]
    fn hyprland_old_uses_keyword() {
        let (_dir, env, log) = fake_hyprland("0.56.1", false, NEVER);
        let live = live(&env);
        assert_eq!(live.apply("DP-1", &fhd(), (1920, 0)), Ok(()));
        assert_eq!(live.power(false), Ok(()));
        assert_eq!(
            *log.lock().unwrap(),
            [
                "j/version",
                "keyword monitor DP-1,1920x1080@60,1920x0,1,transform,0,vrr,0",
                "dispatch dpms off",
            ]
        );
    }

    #[test]
    fn hyprland_lua_checks_that_it_took_effect() {
        let (_dir, env, log) = fake_hyprland("v0.57.2", true, NEVER);
        let live = live(&env);
        // El fixture no cambia: lo de antes "quedó" a la primera.
        assert_eq!(live.apply("DP-1", &dell_before(), (1920, 0)), Ok(()));
        assert_eq!(
            *log.lock().unwrap(),
            [
                "j/version",
                r#"eval hl.monitor({output="DP-1", mode="2560x1440@143.998", position="1920x0", scale=1.25, transform=1, vrr=1})"#,
                "j/monitors all",
            ]
        );
        // El modo nuevo nunca aparece: después de esperar, falla.
        let start = Instant::now();
        assert_eq!(
            live.apply("DP-1", &fhd(), (1920, 0)),
            Err("Hyprland no aplicó el cambio en DP-1".to_string())
        );
        assert!(start.elapsed() >= Duration::from_millis(300));
        let log = log.lock().unwrap().clone();
        assert_eq!(
            log[3],
            r#"eval hl.monitor({output="DP-1", mode="1920x1080@60", position="1920x0", scale=1, transform=0, vrr=0})"#
        );
        assert!(reads(&log[4..]) >= 3, "{log:?}");
        assert_eq!(reads(&log[4..]), log.len() - 4, "{log:?}");
    }

    #[test]
    fn hyprland_lua_waits_for_the_next_frame() {
        // Hyprland aplica en el próximo cuadro: la tercera lectura ya lo muestra.
        let (_dir, env, log) = fake_hyprland("v0.57.2", true, 2);
        let live = live(&env);
        assert_eq!(live.apply("DP-1", &fhd(), (1920, 0)), Ok(()));
        let log = log.lock().unwrap();
        assert!(log[1].starts_with("eval hl.monitor("), "{log:?}");
        assert_eq!(log[2..], ["j/monitors all"; 3]);
    }

    #[test]
    fn hyprland_scale_snaps_like_hyprland() {
        // 2560 / 1,5 no da píxeles enteros: Hyprland usa 1,6.
        assert_eq!(hyprland_scale(2560, 1440, 1.5), 1.6);
        assert_eq!(hyprland_scale(2560, 1440, 1.25), 1.25);
        assert_eq!(hyprland_scale(1920, 1080, 1.5), 1.5);
        assert_eq!(hyprland_scale(1920, 1080, 2.0), 2.0);
        // Lo que pidió la persona quedó, ajustado.
        let snapped = Monitor {
            scale: 1.6,
            ..dell()
        };
        assert!(took_effect(
            &snapped,
            &cfg(2560, 1440, 143.998, 1.5, 90, "si")
        ));
        assert!(!took_effect(
            &snapped,
            &cfg(2560, 1440, 143.998, 2.0, 90, "si")
        ));
    }

    #[test]
    fn hyprland_dispatch_note_switches_to_lua() {
        // 0.57 sin versión reconocible: la forma vieja de `dispatch` da un error de Lua
        // con la nota, no "unknown request".
        let (_dir, env, log) = fake_hyprland("git", true, NEVER);
        let live = live(&env);
        assert_eq!(live.power(false), Ok(()));
        assert_eq!(
            *log.lock().unwrap(),
            [
                "j/version",
                "dispatch dpms off",
                r#"dispatch hl.dsp.dpms({action="off"})"#,
            ]
        );
    }

    #[test]
    fn hyprland_without_keyword_switches_to_lua() {
        // La versión no dice nada útil, pero `keyword` ya no existe.
        let (_dir, env, log) = fake_hyprland("git", true, NEVER);
        let live = live(&env);
        assert_eq!(live.apply("DP-1", &dell_before(), (1920, 0)), Ok(()));
        assert_eq!(live.power(false), Ok(()));
        let log = log.lock().unwrap();
        assert_eq!(log[0], "j/version");
        assert!(log[1].starts_with("keyword monitor DP-1,"), "{log:?}");
        assert!(log[2].starts_with("eval hl.monitor("), "{log:?}");
        assert_eq!(log[3], "j/monitors all");
        // Ya sabe que es Lua: no vuelve a probar la forma vieja.
        assert_eq!(log[4..], [r#"dispatch hl.dsp.dpms({action="off"})"#]);
    }
}
