//! La pantalla en vivo, con 15 s para volver atrás.
//!
//! Todo cambio queda pendiente hasta que la shell lo confirma. Si no llega la
//! confirmación a tiempo, si la shell pide volver o si se cierra la entrada del núcleo,
//! cada monitor vuelve a como estaba antes del **primer** cambio sin confirmar.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::OutputCfg;
use crate::compositor::{self, Env, Kind, hyprland, niri, sway};
use crate::proto::{Event, Mode, Monitor};
use crate::sys::{cmd, panic_text};

/// Fuente de los errores del trabajador.
const SOURCE: &str = "display";
/// Cuánto se espera la confirmación de un cambio.
const WAIT: Duration = Duration::from_secs(15);
/// Cada cuánto se mira si venció el plazo.
const TICK: Duration = Duration::from_millis(250);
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

/// Lo que se manda para usar `output` como dice `m`.
pub fn apply_args(kind: Kind, output: &str, m: &OutputCfg) -> Applied {
    let size = format!("{}x{}", m.width, m.height);
    let on = m.vrr == "si" || m.vrr == "juego";
    match kind {
        Kind::Hyprland => {
            let vrr = match m.vrr.as_str() {
                "si" => 1,
                "juego" => 2,
                _ => 0,
            };
            Applied::Hypr(format!(
                "keyword monitor {output},{size}@{},auto,{},transform,{},vrr,{vrr}",
                num(m.hz),
                num(m.scale),
                m.transform % 360 / 90,
            ))
        }
        Kind::Niri => {
            let transform = match m.transform % 360 / 90 {
                1 => "_90",
                2 => "_180",
                3 => "_270",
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
        Kind::Sway => Applied::Sway(format!(
            "output {output} mode {size}@{}Hz scale {} transform {} adaptive_sync {}",
            num(m.hz),
            num(m.scale),
            rotation(m.transform),
            if on { "on" } else { "off" },
        )),
        Kind::Mango => Applied::Randr(vec![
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
pub fn power_args(kind: Kind, on: bool) -> Applied {
    let word = if on { "on" } else { "off" };
    match kind {
        Kind::Hyprland => Applied::Hypr(format!("dispatch dpms {word}")),
        Kind::Niri => {
            let action = if on {
                "PowerOnMonitors"
            } else {
                "PowerOffMonitors"
            };
            Applied::Niri(vec![json!({"Action": {action: {}}})])
        }
        Kind::Sway => Applied::Sway(format!("output * power {word}")),
        Kind::Mango => Applied::Randr(vec!["wlopm".into(), format!("--{word}"), "*".into()]),
    }
}

/// Le manda `applied` al compositor.
fn run(env: &Env, applied: &Applied) -> Result<(), String> {
    match applied {
        Applied::Hypr(command) => {
            let reply = hyprland::request(env, command).map_err(|e| e.to_string())?;
            if reply.trim() == "ok" {
                Ok(())
            } else {
                Err(format!("Hyprland contestó: {}", reply.trim()))
            }
        }
        Applied::Niri(requests) => requests.iter().try_for_each(|request| {
            niri::request(env, request)
                .map(drop)
                .map_err(|e| e.to_string())
        }),
        Applied::Sway(command) => {
            let mut stream = sway::connect(env).map_err(|e| e.to_string())?;
            let reply = sway::request(&mut stream, sway::RUN_COMMAND, command)
                .map_err(|e| e.to_string())?;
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
    let fail = |e: std::io::Error| e.to_string();
    let invalid = |e: serde_json::Error| format!("respuesta inválida: {e}");
    match kind {
        Kind::Hyprland => {
            let reply = hyprland::request(env, "j/monitors all").map_err(fail)?;
            Ok(parse_hyprland(
                &serde_json::from_str(&reply).map_err(invalid)?,
            ))
        }
        Kind::Niri => Ok(parse_niri(&niri_outputs(env).map_err(fail)?)),
        Kind::Sway => {
            let mut stream = sway::connect(env).map_err(fail)?;
            let reply = sway::request(&mut stream, sway::GET_OUTPUTS, "").map_err(fail)?;
            Ok(parse_sway(&reply))
        }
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

/// La respuesta de Niri a `"Outputs"` (`niri::request` se queda con la línea).
fn niri_outputs(env: &Env) -> std::io::Result<Value> {
    let path = env
        .get("NIRI_SOCKET")
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "falta NIRI_SOCKET"))?;
    let mut stream = UnixStream::connect(path)?;
    stream.write_all(b"\"Outputs\"\n")?;
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply)?;
    Ok(serde_json::from_str(&reply)?)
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

/// Los cambios en vivo y su vuelta atrás.
pub struct Displays<'a> {
    pub query: &'a dyn Fn() -> Result<Vec<Monitor>, String>,
    pub apply: &'a dyn Fn(&str, &OutputCfg) -> Result<(), String>,
    pub wait: Duration,
    /// Cómo estaba cada monitor antes de su primer cambio sin confirmar, en el orden en
    /// que se cambiaron. Vacío = nada pendiente.
    before: Vec<(String, OutputCfg)>,
    /// El último monitor cambiado, mientras haya algo pendiente.
    pending: String,
    deadline: Option<Instant>,
    /// El último VRR pedido para cada monitor: el compositor solo dice si está prendido.
    asked_vrr: Vec<(String, String)>,
    /// Vueltas atrás que el compositor rechazó, para avisar.
    errors: Vec<String>,
}

impl<'a> Displays<'a> {
    pub fn new(
        query: &'a dyn Fn() -> Result<Vec<Monitor>, String>,
        apply: &'a dyn Fn(&str, &OutputCfg) -> Result<(), String>,
        wait: Duration,
    ) -> Self {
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

    /// Los monitores como los informa el compositor, con `"juego"` donde se pidió y
    /// el VRR está prendido.
    pub fn monitors(&self) -> Result<Vec<Monitor>, String> {
        let mut monitors = (self.query)()?;
        for monitor in &mut monitors {
            let asked = self
                .asked_vrr
                .iter()
                .find(|(name, _)| *name == monitor.name);
            if monitor.vrr == "si" && asked.is_some_and(|(_, vrr)| vrr == "juego") {
                monitor.vrr = "juego".into();
            }
        }
        Ok(monitors)
    }

    /// `Display` con los monitores de ahora (ninguno si no se pudieron leer).
    pub fn event(&self) -> Event {
        Event::Display {
            outputs: self.monitors().unwrap_or_default(),
            pending: self.pending.clone(),
        }
    }

    fn remember_vrr(&mut self, output: &str, vrr: &str) {
        self.asked_vrr.retain(|(name, _)| name != output);
        self.asked_vrr.push((output.into(), vrr.into()));
    }

    /// Aplica `m` en `output` y da 15 s para confirmarlo. Si el compositor lo rechaza,
    /// todo vuelve a como estaba antes del primer cambio sin confirmar.
    pub fn set(&mut self, output: &str, m: &OutputCfg, now: Instant) -> Result<Event, String> {
        if !self.before.iter().any(|(name, _)| name == output) {
            let monitors = self
                .monitors()
                .map_err(|e| format!("no se pudo leer la pantalla: {e}"))?;
            // Solo un monitor que existe: el nombre termina dentro de un comando.
            let monitor = monitors
                .iter()
                .find(|monitor| monitor.name == output)
                .ok_or_else(|| format!("no hay un monitor {output}"))?;
            self.before.push((output.into(), current(monitor)));
        }
        if let Err(e) = (self.apply)(output, m) {
            self.restore();
            return Err(format!("no se pudo aplicar: {e}"));
        }
        self.remember_vrr(output, &m.vrr);
        self.pending = output.into();
        self.deadline = Some(now + self.wait);
        Ok(self.event())
    }

    /// Vuelve cada monitor pendiente a como estaba, del último cambiado al primero.
    fn restore(&mut self) {
        for (output, m) in std::mem::take(&mut self.before).into_iter().rev() {
            match (self.apply)(&output, &m) {
                Ok(()) => self.remember_vrr(&output, &m.vrr),
                Err(e) => self
                    .errors
                    .push(format!("no se pudo volver atrás en {output}: {e}")),
            }
        }
        self.pending.clear();
        self.deadline = None;
    }

    /// Se queda con los cambios.
    pub fn confirm(&mut self) -> Event {
        self.before.clear();
        self.pending.clear();
        self.deadline = None;
        self.event()
    }

    /// Vuelve atrás lo pendiente. Sin nada pendiente no hace nada.
    pub fn revert(&mut self) -> Option<Event> {
        if self.before.is_empty() {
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

/// Al arrancar emite la pantalla vacía, sin consultar al compositor (eso se pide al
/// abrir Pantalla); después atiende los pedidos hasta que se suelta el `Sender`, y
/// entonces vuelve atrás lo que nadie confirmó.
pub fn worker(env: Env, rx: Receiver<DisplayMsg>, emit: &dyn Fn(Event)) {
    emit(Event::Display {
        outputs: Vec::new(),
        pending: String::new(),
    });
    let kind = compositor::detect(&env);
    let unknown = || "compositor desconocido".to_string();
    let query = || read(kind.ok_or_else(unknown)?, &env);
    let apply =
        |output: &str, m: &OutputCfg| run(&env, &apply_args(kind.ok_or_else(unknown)?, output, m));
    let mut displays = Displays::new(&query, &apply, WAIT);
    loop {
        let msg = match rx.recv_timeout(TICK) {
            Ok(msg) => Some(msg),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => {
                answer(&mut displays, emit, |d| Ok(d.finish()));
                return;
            }
        };
        if let Some(msg) = msg {
            answer(&mut displays, emit, |d| handle(d, kind, &env, msg));
        }
        // También entre pedidos seguidos: el plazo no espera a que haya silencio.
        answer(&mut displays, emit, |d| Ok(d.tick(Instant::now())));
    }
}

fn handle(
    displays: &mut Displays,
    kind: Option<Kind>,
    env: &Env,
    msg: DisplayMsg,
) -> Result<Option<Event>, String> {
    match msg {
        DisplayMsg::Query => displays
            .monitors()
            .map(|outputs| {
                Some(Event::Display {
                    outputs,
                    pending: displays.pending.clone(),
                })
            })
            .map_err(|e| format!("no se pudo leer la pantalla: {e}")),
        DisplayMsg::Set { output, mode } => displays.set(&output, &mode, Instant::now()).map(Some),
        DisplayMsg::Confirm => Ok(Some(displays.confirm())),
        DisplayMsg::Revert => Ok(displays.revert()),
        DisplayMsg::Power(on) => {
            let kind = kind.ok_or("no se pueden apagar las pantallas: compositor desconocido")?;
            run(env, &power_args(kind, on)).map(|()| None)
        }
    }
}

/// Corre `job` y emite lo que dé. Un error va seguido de las vueltas atrás que
/// fallaron y del estado (pudo quedar vuelto atrás). Si entra en pánico se avisa y se
/// sigue: lo pendiente se conserva para poder volver atrás igual.
fn answer(
    displays: &mut Displays,
    emit: &dyn Fn(Event),
    job: impl FnOnce(&mut Displays) -> Result<Option<Event>, String>,
) {
    let result = panic::catch_unwind(AssertUnwindSafe(|| job(displays)))
        .unwrap_or_else(|payload| Err(format!("falló la pantalla: {}", panic_text(&*payload))));
    let (failed, event) = match result {
        Ok(event) => (None, event),
        Err(msg) => (Some(msg), Some(displays.event())),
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
            apply_args(Kind::Hyprland, "DP-1", &m),
            Applied::Hypr("keyword monitor DP-1,2560x1440@144,auto,1.5,transform,1,vrr,2".into())
        );
        assert_eq!(
            apply_args(Kind::Niri, "DP-1", &m),
            Applied::Niri(vec![
                json!({"Output":{"output":"DP-1","action":{"Mode":{"mode":{"Specific":{"width":2560,"height":1440,"refresh":144.0}}}}}}),
                json!({"Output":{"output":"DP-1","action":{"Scale":{"scale":{"Specific":1.5}}}}}),
                json!({"Output":{"output":"DP-1","action":{"Transform":{"transform":"_90"}}}}),
                json!({"Output":{"output":"DP-1","action":{"Vrr":{"vrr":{"vrr":true,"on_demand":true}}}}}),
            ])
        );
        assert_eq!(
            apply_args(Kind::Sway, "DP-1", &m),
            Applied::Sway(
                "output DP-1 mode 2560x1440@144Hz scale 1.5 transform 90 adaptive_sync on".into()
            )
        );
        assert_eq!(
            apply_args(Kind::Mango, "DP-1", &m),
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
            apply_args(Kind::Hyprland, "HDMI-A-1", &m),
            Applied::Hypr(
                "keyword monitor HDMI-A-1,1920x1080@59.951,auto,1.25,transform,0,vrr,0".into()
            )
        );
        let Applied::Niri(niri) = apply_args(Kind::Niri, "HDMI-A-1", &m) else {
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
            apply_args(Kind::Sway, "HDMI-A-1", &m),
            Applied::Sway(
                "output HDMI-A-1 mode 1920x1080@59.951Hz scale 1.25 transform normal adaptive_sync off"
                    .into()
            )
        );
        let Applied::Randr(randr) = apply_args(Kind::Mango, "HDMI-A-1", &m) else {
            panic!("Mango da wlr-randr");
        };
        assert_eq!(randr[8..], ["normal", "--adaptive-sync", "disabled"]);

        // "Siempre": VRR sin el modo de pantalla completa.
        let m = cfg(2560, 1440, 144.0, 1.0, 270, "si");
        assert_eq!(
            apply_args(Kind::Hyprland, "DP-1", &m),
            Applied::Hypr("keyword monitor DP-1,2560x1440@144,auto,1,transform,3,vrr,1".into())
        );
        let Applied::Niri(niri) = apply_args(Kind::Niri, "DP-1", &m) else {
            panic!("Niri da pedidos de Niri");
        };
        assert_eq!(
            niri[2]["Output"]["action"]["Transform"]["transform"],
            "_270"
        );
        assert_eq!(
            niri[3]["Output"]["action"]["Vrr"]["vrr"],
            json!({"vrr":true,"on_demand":false})
        );
    }

    #[test]
    fn power_args_each_compositor() {
        assert_eq!(
            power_args(Kind::Hyprland, false),
            Applied::Hypr("dispatch dpms off".into())
        );
        assert_eq!(
            power_args(Kind::Hyprland, true),
            Applied::Hypr("dispatch dpms on".into())
        );
        assert_eq!(
            power_args(Kind::Niri, false),
            Applied::Niri(vec![json!({"Action":{"PowerOffMonitors":{}}})])
        );
        assert_eq!(
            power_args(Kind::Niri, true),
            Applied::Niri(vec![json!({"Action":{"PowerOnMonitors":{}}})])
        );
        assert_eq!(
            power_args(Kind::Sway, false),
            Applied::Sway("output * power off".into())
        );
        assert_eq!(
            power_args(Kind::Mango, true),
            Applied::Randr(["wlopm", "--on", "*"].map(String::from).to_vec())
        );
    }

    #[test]
    fn missing_program_is_reported() {
        let env = Env::from([("PATH".to_string(), String::new())]);
        assert_eq!(
            run(&env, &power_args(Kind::Mango, false)),
            Err("no está instalado wlopm".to_string())
        );
    }

    /// Un compositor de mentira: anota lo que se le aplica y lo refleja en lo que
    /// informa (sin "juego", como los de verdad). Rechaza los modos de ancho 1.
    struct Fake {
        monitors: RefCell<Vec<Monitor>>,
        applied: RefCell<Vec<(String, OutputCfg)>>,
        broken: RefCell<bool>,
    }

    impl Fake {
        fn new() -> Fake {
            Fake {
                monitors: RefCell::new(vec![dell(), tv()]),
                applied: RefCell::default(),
                broken: RefCell::new(false),
            }
        }

        fn query(&self) -> Result<Vec<Monitor>, String> {
            Ok(self.monitors.borrow().clone())
        }

        fn apply(&self, output: &str, m: &OutputCfg) -> Result<(), String> {
            self.applied.borrow_mut().push((output.into(), m.clone()));
            if m.width == 1 || *self.broken.borrow() {
                return Err("modo no admitido".into());
            }
            let mut monitors = self.monitors.borrow_mut();
            let monitor = monitors.iter_mut().find(|x| x.name == output).unwrap();
            monitor.mode = mode(m.width, m.height, m.hz);
            monitor.scale = m.scale;
            monitor.transform = m.transform;
            monitor.vrr = if m.vrr == "no" { "no" } else { "si" }.into();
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
        let (query, apply) = (|| fake.query(), |o: &str, m: &OutputCfg| fake.apply(o, m));
        let mut displays = Displays::new(&query, &apply, WAIT);
        let t0 = Instant::now();

        let event = displays.set("DP-1", &fhd(), t0).unwrap();
        assert_eq!(pending(&event), "DP-1");
        assert_eq!(outputs(&event)[0].mode, mode(1920, 1080, 60.0));

        assert_eq!(displays.tick(t0 + secs(14.9)), None);
        assert_eq!(fake.applied(), vec![on("DP-1", fhd())]);

        let event = displays.tick(t0 + secs(15.1)).expect("venció el plazo");
        assert_eq!(pending(&event), "");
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
        let (query, apply) = (|| fake.query(), |o: &str, m: &OutputCfg| fake.apply(o, m));
        let mut displays = Displays::new(&query, &apply, WAIT);
        let t0 = Instant::now();

        displays.set("DP-1", &fhd(), t0).unwrap();
        let event = displays.confirm();
        assert_eq!(pending(&event), "");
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
        let (query, apply) = (|| fake.query(), |o: &str, m: &OutputCfg| fake.apply(o, m));
        let mut displays = Displays::new(&query, &apply, WAIT);
        let t0 = Instant::now();
        let second = cfg(2560, 1440, 60.0, 1.5, 180, "si");

        displays.set("DP-1", &fhd(), t0).unwrap();
        displays.set("DP-1", &second, t0 + secs(5.0)).unwrap();
        // El segundo cambio vuelve a dar 15 s.
        assert_eq!(displays.tick(t0 + secs(16.0)), None);

        let event = displays.revert().expect("había algo pendiente");
        assert_eq!(pending(&event), "");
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
        let (query, apply) = (|| fake.query(), |o: &str, m: &OutputCfg| fake.apply(o, m));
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
    fn revert_without_pending_does_nothing() {
        let fake = Fake::new();
        let (query, apply) = (|| fake.query(), |o: &str, m: &OutputCfg| fake.apply(o, m));
        let mut displays = Displays::new(&query, &apply, WAIT);

        assert_eq!(displays.revert(), None);
        displays.set("DP-1", &fhd(), Instant::now()).unwrap();
        displays.confirm();
        assert_eq!(displays.revert(), None);
        assert_eq!(displays.finish(), None);
        assert_eq!(fake.applied(), vec![on("DP-1", fhd())]);
    }

    #[test]
    fn apply_error_reports_and_clears() {
        let fake = Fake::new();
        let (query, apply) = (|| fake.query(), |o: &str, m: &OutputCfg| fake.apply(o, m));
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
        let (query, apply) = (|| fake.query(), |o: &str, m: &OutputCfg| fake.apply(o, m));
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
        let (query, apply) = (|| fake.query(), |o: &str, m: &OutputCfg| fake.apply(o, m));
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
        let (query, apply) = (|| fake.query(), |o: &str, m: &OutputCfg| fake.apply(o, m));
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
        let (query, apply) = (|| fake.query(), |o: &str, m: &OutputCfg| fake.apply(o, m));
        let mut displays = Displays::new(&query, &apply, WAIT);
        let t0 = Instant::now();
        let game = cfg(2560, 1440, 143.998, 1.25, 90, "juego");

        let event = displays.set("DP-1", &game, t0).unwrap();
        // El compositor solo dice "prendido"; como lo último pedido fue "juego", queda así.
        assert_eq!(outputs(&event)[0].vrr, "juego");
        assert_eq!(outputs(&event)[1].vrr, "no");
        let event = displays.confirm();
        assert_eq!(outputs(&event)[0].vrr, "juego");

        // Lo de antes de otro cambio también se guarda con "juego".
        displays.set("DP-1", &fhd(), t0).unwrap();
        assert_eq!(outputs(&displays.event())[0].vrr, "no");
        displays.revert().unwrap();
        assert_eq!(fake.applied().last(), Some(&on("DP-1", game)));
        assert_eq!(outputs(&displays.event())[0].vrr, "juego");

        // Si el compositor dice apagado, es "no" aunque se haya pedido "juego".
        fake.monitors.borrow_mut()[0].vrr = "no".into();
        assert_eq!(outputs(&displays.event())[0].vrr, "no");
    }
}
