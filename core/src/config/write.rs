//! Escribe la configuración del compositor con copia y permiso, la recarga, captura
//! combinaciones y cambia el idioma del teclado.
//!
//! Nunca se pierde la configuración de la persona: un archivo que no es de Smooty ni de
//! fábrica no se pisa sin permiso, lo que se reemplaza se copia antes (sin pisar otra
//! copia), se escribe con temporal + `rename` y el archivo personal se crea una sola vez.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{Ctx, Gen, binds, comment, generate, marker};
use crate::compositor::{self, Env, Kind, hyprland, niri, sway};
use crate::proto::Event;
use crate::sys::{cmd, date, files};

/// Cuánto dura la captura de una combinación si nadie la termina.
const CAPTURE_DEADLINE: Duration = Duration::from_secs(15);

/// El submapa (Hyprland) o modo (Sway) vacío que se usa mientras se captura.
const CAPTURE: &str = "smooty-captura";

/// Cuánto se espera a un programa externo (versión, `localectl`, `mmsg`).
const PROGRAM_TIMEOUT: Duration = Duration::from_secs(2);

/// `GET_VERSION` de i3-ipc.
const SWAY_GET_VERSION: u32 = 7;

/// La fuente de los `error` de este trabajador.
const SOURCE: &str = "config";

/// Lo que se avisa si Hyprland usa la configuración en Lua.
pub const LUA_NOT_SUPPORTED: &str =
    "Tu Hyprland usa configuración en Lua: Smooty todavía no la genera.";

/// La primera línea del archivo personal recién creado (después del comentario).
const PERSONAL_NOTE: &str = "Lo tuyo va acá. Smooty no toca este archivo.";

/// Pedidos para el trabajador de la configuración.
#[derive(Clone, Debug, PartialEq)]
pub enum ConfigMsg {
    Write { settings: Box<Gen>, force: bool },
    Capture(bool),
    SwitchLayout,
}

/// De quién es el archivo del compositor que ya está.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// No hay archivo.
    Absent,
    /// Lo escribió Smooty: empieza con la marca.
    Ours,
    /// Es igual al de fábrica del paquete.
    Factory,
    /// Tiene cambios de la persona.
    Modified,
}

/// Cómo terminó un intento de escribir.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    /// `"escrito"`, `"preguntar"` o `"no_soportado"`.
    pub state: &'static str,
    /// El archivo principal del compositor.
    pub path: PathBuf,
    /// La copia de lo que había, si se hizo.
    pub backup: Option<PathBuf>,
}

/// El nombre del compositor para los mensajes.
fn pretty(kind: Kind) -> &'static str {
    match kind {
        Kind::Hyprland => "Hyprland",
        Kind::Niri => "Niri",
        Kind::Sway => "Sway",
        Kind::Mango => "Mango",
    }
}

/// El archivo principal del compositor.
pub fn main_path(kind: Kind, home: &Path) -> PathBuf {
    home.join(match kind {
        Kind::Hyprland => ".config/hypr/hyprland.conf",
        Kind::Niri => ".config/niri/config.kdl",
        Kind::Sway => ".config/sway/config",
        Kind::Mango => ".config/mango/config.conf",
    })
}

/// El archivo personal: junto al principal si se puede incluir; si no, en la carpeta de
/// Smooty (y su contenido se copia al final del principal).
pub fn personal_path(kind: Kind, home: &Path, include: bool) -> PathBuf {
    if !include {
        return home.join(".config/smooty/personal").join(kind.name());
    }
    let name = match kind {
        Kind::Niri => "personal.kdl",
        _ => "personal.conf",
    };
    main_path(kind, home).with_file_name(name)
}

/// Dónde deja cada paquete su archivo de fábrica.
pub fn factory_paths(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Hyprland => &["/usr/share/hypr/hyprland.conf"],
        Kind::Niri => &["/usr/share/doc/niri/default-config.kdl"],
        Kind::Sway => &["/etc/sway/config"],
        Kind::Mango => &["/etc/mango/config.conf"],
    }
}

/// Los archivos de fábrica de `kind` que hay en el equipo.
fn factory_texts(kind: Kind) -> Vec<String> {
    factory_paths(kind)
        .iter()
        .filter_map(|path| fs::read_to_string(path).ok())
        .collect()
}

/// Las líneas de `text` sin los espacios del final.
fn trimmed_lines(text: &str) -> Vec<&str> {
    text.lines().map(str::trim_end).collect()
}

/// De quién es `existing` (el contenido del archivo principal, si hay). Se compara con
/// los de fábrica sin contar los espacios al final de las líneas.
pub fn owner(kind: Kind, existing: Option<&str>, factory: &[String]) -> Owner {
    let Some(text) = existing else {
        return Owner::Absent;
    };
    if text
        .lines()
        .next()
        .is_some_and(|first| first.trim_end() == marker(kind))
    {
        return Owner::Ours;
    }
    let mine = trimmed_lines(text);
    if factory.iter().any(|f| trimmed_lines(f) == mine) {
        Owner::Factory
    } else {
        Owner::Modified
    }
}

/// La `X11 Layout` de la salida de `localectl status`, o `us`.
pub fn system_layout(localectl: &str) -> String {
    localectl
        .lines()
        .find_map(|line| line.trim().strip_prefix("X11 Layout:"))
        .map(str::trim)
        .filter(|layout| !layout.is_empty())
        .unwrap_or("us")
        .to_string()
}

/// El primer `mayor.menor` que aparece en `version` (`v0.53.0` → `(0, 53)`).
fn major_minor(version: &str) -> Option<(u32, u32)> {
    version
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .find_map(|word| {
            let mut parts = word.split('.');
            Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
        })
}

/// Si `version` es `min` o más nueva. Sin versión, no.
fn at_least(version: &str, min: (u32, u32)) -> bool {
    major_minor(version).is_some_and(|v| v >= min)
}

/// Si el archivo principal puede incluir el personal: Niri desde la 25.11.
pub fn supports_include(kind: Kind, version: &str) -> bool {
    match kind {
        Kind::Niri => at_least(version, (25, 11)),
        _ => true,
    }
}

/// La primera línea de lo que escribió un programa, o `None` si falló.
fn program_version(prog: &str, arg: &str) -> Option<String> {
    let out = cmd::run(prog, &[arg], PROGRAM_TIMEOUT).ok()?;
    Some(out.lines().next().unwrap_or_default().trim().to_string())
}

/// La versión del compositor: primero se le pregunta al que corre; si no contesta, al
/// programa instalado. Vacía si nada responde.
fn version(kind: Kind, env: &Env) -> String {
    let running = match kind {
        Kind::Hyprland => hyprland::request(env, "j/version")
            .ok()
            .and_then(|reply| serde_json::from_str::<Value>(&reply).ok())
            .and_then(|v| v["tag"].as_str().map(String::from)),
        Kind::Sway => sway::connect(env)
            .and_then(|mut stream| sway::request(&mut stream, SWAY_GET_VERSION, ""))
            .ok()
            .and_then(|v| v["human_readable"].as_str().map(String::from)),
        Kind::Niri | Kind::Mango => None,
    };
    running
        .filter(|v| !v.is_empty())
        .or_else(|| match kind {
            Kind::Hyprland => program_version("Hyprland", "--version"),
            Kind::Niri => program_version("niri", "--version"),
            Kind::Sway => program_version("sway", "--version"),
            Kind::Mango => program_version("mango", "-v"),
        })
        .unwrap_or_default()
}

/// Lo que hace falta saber para generar el archivo de `kind`. `layout` es la distribución
/// pedida; vacía, la del sistema.
pub fn context(kind: Kind, env: &Env, home: &Path, layout: &str) -> Ctx {
    let version = version(kind, env);
    let include = supports_include(kind, &version);
    let personal = personal_path(kind, home, include);
    let personal_text = if include {
        String::new()
    } else {
        fs::read_to_string(&personal).unwrap_or_default()
    };
    let layout = if layout.trim().is_empty() {
        system_layout(&cmd::run("localectl", &["status"], PROGRAM_TIMEOUT).unwrap_or_default())
    } else {
        layout.to_string()
    };
    Ctx {
        new_rules: kind == Kind::Hyprland && at_least(&version, (0, 53)),
        version,
        include,
        personal,
        personal_text,
        layout,
    }
}

/// El archivo de `kind` para `settings`, lo que se supo del compositor y los problemas
/// de los atajos (los que no se pudieron escribir).
pub fn render(kind: Kind, settings: &Gen, env: &Env, home: &Path) -> (String, Ctx, Vec<String>) {
    let (lines, problems) = binds::lines(kind, &settings.binds, &settings.apps);
    let ctx = context(kind, env, home, &settings.keyboard);
    let text = generate(kind, settings, &ctx, &lines);
    (text, ctx, problems)
}

/// El contenido de `path`, o `None` si no existe.
fn read_existing(path: &Path) -> io::Result<Option<String>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Crea el archivo personal con su comentario, solo si no hay nada con ese nombre.
fn create_personal(kind: Kind, path: &Path) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    // `create_new` no sigue enlaces ni pisa nada: lo que haya es de la persona.
    match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(mut file) => file.write_all(format!("{} {PERSONAL_NOTE}\n", comment(kind)).as_bytes()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}

/// Escribe `text` como archivo principal de `kind` si se puede sin perder nada:
/// - Hyprland con `hyprland.lua`: `no_soportado`, sin tocar nada;
/// - con cambios de la persona y sin `force`: `preguntar`, sin tocar nada;
/// - si no, crea `personal` si falta, copia lo que había (si no era de Smooty) a
///   `<nombre>.bak-<date>` y escribe: `escrito`.
///
/// `factory` son los contenidos de los archivos de fábrica que hay en el equipo.
pub fn apply(
    kind: Kind,
    home: &Path,
    text: &str,
    force: bool,
    date: &str,
    factory: &[String],
    personal: &Path,
) -> Result<Outcome, String> {
    let path = main_path(kind, home);
    let shown = path.display().to_string();
    let lua = home.join(".config/hypr/hyprland.lua");
    if kind == Kind::Hyprland && fs::symlink_metadata(&lua).is_ok() {
        return Ok(Outcome {
            state: "no_soportado",
            path,
            backup: None,
        });
    }
    let existing = read_existing(&path).map_err(|e| format!("No se pudo leer {shown}: {e}"))?;
    let owner = owner(kind, existing.as_deref(), factory);
    if owner == Owner::Modified && !force {
        return Ok(Outcome {
            state: "preguntar",
            path,
            backup: None,
        });
    }
    // Antes que el principal, que lo incluye: el compositor no arranca si falta.
    create_personal(kind, personal)
        .map_err(|e| format!("No se pudo crear {}: {e}", personal.display()))?;
    let backup = match owner {
        Owner::Absent | Owner::Ours => None,
        Owner::Factory | Owner::Modified => {
            files::backup(&path, date).map_err(|e| format!("No se pudo copiar {shown}: {e}"))?
        }
    };
    files::write_atomic(&path, text.as_bytes())
        .map_err(|e| format!("No se pudo escribir {shown}: {e}"))?;
    Ok(Outcome {
        state: "escrito",
        path,
        backup,
    })
}

/// Manda `command` a Hyprland y espera `ok`.
fn hyprland_ok(env: &Env, command: &str) -> Result<(), String> {
    let reply = hyprland::request(env, command).map_err(|e| e.to_string())?;
    if reply.trim() == "ok" {
        Ok(())
    } else {
        Err(reply.trim().to_string())
    }
}

/// Corre `command` en Sway y espera que salga bien.
fn sway_ok(env: &Env, command: &str) -> Result<(), String> {
    let reply = sway::connect(env)
        .and_then(|mut stream| sway::request(&mut stream, sway::RUN_COMMAND, command))
        .map_err(|e| e.to_string())?;
    if reply[0]["success"] == true {
        Ok(())
    } else {
        Err(reply[0]["error"]
            .as_str()
            .unwrap_or("Sway rechazó el comando")
            .to_string())
    }
}

/// Le pide al compositor que vuelva a leer su configuración.
pub fn reload(kind: Kind, env: &Env) -> Result<(), String> {
    let result = match kind {
        Kind::Hyprland => hyprland_ok(env, "reload"),
        Kind::Niri => {
            // Si no la toma por acá, Niri la recarga solo al ver el archivo nuevo.
            let _ = niri::request(env, &json!({"Action":{"LoadConfigFile":{}}}));
            Ok(())
        }
        Kind::Sway => sway_ok(env, "reload"),
        Kind::Mango => cmd::run("mmsg", &["-d", "reload_config"], PROGRAM_TIMEOUT)
            .map(drop)
            .map_err(|e| e.to_string()),
    };
    result.map_err(|e| format!("No se pudo recargar {}: {e}", pretty(kind)))
}

/// Entra (`on`) o sale del submapa vacío donde se captura una combinación. En Niri y
/// Mango no hay: no hace nada.
pub fn capture(kind: Kind, env: &Env, on: bool) -> Result<(), String> {
    let result = match kind {
        Kind::Hyprland if on => hyprland_ok(env, &format!("dispatch submap {CAPTURE}")),
        Kind::Hyprland => hyprland_ok(env, "dispatch submap reset"),
        Kind::Sway if on => sway_ok(env, &format!("mode {CAPTURE}")),
        Kind::Sway => sway_ok(env, "mode default"),
        Kind::Niri | Kind::Mango => Ok(()),
    };
    let what = if on { "empezar" } else { "terminar" };
    result.map_err(|e| format!("No se pudo {what} la captura de teclas: {e}"))
}

/// El texto de un pánico.
fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "pánico sin mensaje".into())
}

/// El estado del trabajador.
struct Config<'a> {
    env: Env,
    kind: Option<Kind>,
    emit: &'a dyn Fn(Event),
    /// Cuánto dura una captura.
    deadline: Duration,
    /// Hasta cuándo se captura, si se está capturando.
    capturing: Option<Instant>,
}

impl Config<'_> {
    fn handle(&mut self, msg: ConfigMsg) {
        match msg {
            ConfigMsg::Write { settings, force } => (self.emit)(self.write(&settings, force)),
            ConfigMsg::Capture(true) => {
                let Some(kind) = self.kind else { return };
                match capture(kind, &self.env, true) {
                    Ok(()) => self.capturing = Some(Instant::now() + self.deadline),
                    Err(msg) => (self.emit)(Event::error_from(SOURCE, msg)),
                }
            }
            ConfigMsg::Capture(false) => self.end_capture(),
            ConfigMsg::SwitchLayout => {
                let result = match self.kind {
                    Some(kind) => compositor::switch_layout(kind, &self.env)
                        .map_err(|e| format!("No se pudo cambiar el teclado: {e}")),
                    None => Err(
                        "No se pudo cambiar el teclado: no hay un compositor conocido.".to_string(),
                    ),
                };
                if let Err(msg) = result {
                    (self.emit)(Event::error_from(SOURCE, msg));
                }
            }
        }
    }

    /// Sale de la captura. También si no se sabía que se estaba capturando: no molesta.
    fn end_capture(&mut self) {
        self.capturing = None;
        let Some(kind) = self.kind else { return };
        if let Err(msg) = capture(kind, &self.env, false) {
            (self.emit)(Event::error_from(SOURCE, msg));
        }
    }

    fn write(&self, settings: &Gen, force: bool) -> Event {
        let report = |state: &str, path: &Path, backup: Option<&Path>, msg: String| {
            Event::CompositorConfig {
                state: state.into(),
                path: path.display().to_string(),
                backup: backup.map(|b| b.display().to_string()).unwrap_or_default(),
                msg,
            }
        };
        let none = Path::new("");
        let Some(kind) = self.kind else {
            let msg = "No hay un compositor conocido: Smooty no sabe qué configuración escribir.";
            return report("error", none, None, msg.into());
        };
        let Some(home) = self.env.get("HOME").filter(|home| !home.is_empty()) else {
            let msg = "Falta HOME: Smooty no sabe dónde está tu configuración.";
            return report("error", none, None, msg.into());
        };
        let home = Path::new(home);
        let (text, ctx, mut problems) = render(kind, settings, &self.env, home);
        let factory = factory_texts(kind);
        match apply(
            kind,
            home,
            &text,
            force,
            &date::today(),
            &factory,
            &ctx.personal,
        ) {
            Err(msg) => report("error", &main_path(kind, home), None, msg),
            Ok(outcome) => {
                match outcome.state {
                    "escrito" => {
                        if let Err(msg) = reload(kind, &self.env) {
                            problems.push(msg);
                        }
                    }
                    "no_soportado" => problems = vec![LUA_NOT_SUPPORTED.into()],
                    _ => {}
                }
                report(
                    outcome.state,
                    &outcome.path,
                    outcome.backup.as_deref(),
                    problems.join("; "),
                )
            }
        }
    }
}

/// Atiende los pedidos hasta que se suelta el `Sender`.
pub fn worker(env: Env, rx: Receiver<ConfigMsg>, emit: &dyn Fn(Event)) {
    run_with(env, rx, emit, CAPTURE_DEADLINE)
}

/// Como `worker`, con la duración de la captura (`deadline`) a elección de los tests.
fn run_with(env: Env, rx: Receiver<ConfigMsg>, emit: &dyn Fn(Event), deadline: Duration) {
    let kind = compositor::detect(&env);
    emit(Event::Binds {
        actions: binds::actions(kind),
    });
    let mut config = Config {
        env,
        kind,
        emit,
        deadline,
        capturing: None,
    };
    loop {
        let msg = match config.capturing {
            None => match rx.recv() {
                Ok(msg) => msg,
                Err(_) => break,
            },
            Some(until) => match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(msg) => msg,
                Err(RecvTimeoutError::Timeout) => {
                    config.end_capture();
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            },
        };
        // Un pánico no deja al trabajador sin atender los pedidos que vengan.
        if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(|| config.handle(msg))) {
            emit(Event::error_from(
                SOURCE,
                format!(
                    "falló la configuración del compositor: {}",
                    panic_text(&*payload)
                ),
            ));
        }
    }
    // Se cerró la shell en medio de una captura: el teclado no puede quedar mudo.
    if config.capturing.is_some() {
        config.end_capture();
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write as _};
    use std::os::unix::net::UnixListener;
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::thread;

    use super::*;

    const DATE: &str = "2026-12-23";

    /// Lo que escribe Smooty: siempre empieza con la marca.
    fn marked(kind: Kind) -> String {
        format!("{}\nlo de Smooty\n", marker(kind))
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    /// Las copias `*.bak-*` que hay en la carpeta de `path`.
    fn backups(path: &Path) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|p| p.to_string_lossy().contains(".bak-"))
            .collect();
        found.sort();
        found
    }

    fn apply_in(kind: Kind, home: &Path, force: bool, factory: &[String]) -> Outcome {
        let personal = personal_path(kind, home, true);
        apply(kind, home, &marked(kind), force, DATE, factory, &personal).unwrap()
    }

    #[test]
    fn paths_per_compositor() {
        let home = Path::new("/h");
        assert_eq!(
            main_path(Kind::Hyprland, home),
            PathBuf::from("/h/.config/hypr/hyprland.conf")
        );
        assert_eq!(
            main_path(Kind::Niri, home),
            PathBuf::from("/h/.config/niri/config.kdl")
        );
        assert_eq!(
            main_path(Kind::Sway, home),
            PathBuf::from("/h/.config/sway/config")
        );
        assert_eq!(
            main_path(Kind::Mango, home),
            PathBuf::from("/h/.config/mango/config.conf")
        );
        assert_eq!(
            personal_path(Kind::Hyprland, home, true),
            PathBuf::from("/h/.config/hypr/personal.conf")
        );
        assert_eq!(
            personal_path(Kind::Niri, home, true),
            PathBuf::from("/h/.config/niri/personal.kdl")
        );
        assert_eq!(
            personal_path(Kind::Sway, home, true),
            PathBuf::from("/h/.config/sway/personal.conf")
        );
        assert_eq!(
            personal_path(Kind::Mango, home, true),
            PathBuf::from("/h/.config/mango/personal.conf")
        );
        assert_eq!(
            personal_path(Kind::Niri, home, false),
            PathBuf::from("/h/.config/smooty/personal/niri")
        );
        assert_eq!(
            personal_path(Kind::Mango, home, false),
            PathBuf::from("/h/.config/smooty/personal/mango")
        );
        assert_eq!(
            factory_paths(Kind::Hyprland),
            &["/usr/share/hypr/hyprland.conf"]
        );
        assert_eq!(factory_paths(Kind::Sway), &["/etc/sway/config"]);
        assert_eq!(factory_paths(Kind::Mango), &["/etc/mango/config.conf"]);
        assert_eq!(
            factory_paths(Kind::Niri),
            &["/usr/share/doc/niri/default-config.kdl"]
        );
    }

    #[test]
    fn owner_detects_ours_factory_modified() {
        let factory = vec!["gaps_in = 5\ngaps_out = 20\n".to_string()];
        assert_eq!(owner(Kind::Hyprland, None, &factory), Owner::Absent);
        assert_eq!(
            owner(Kind::Hyprland, Some(&marked(Kind::Hyprland)), &factory),
            Owner::Ours
        );
        // La marca de Niri empieza con `//`: la de otro compositor no cuenta.
        assert_eq!(
            owner(Kind::Niri, Some(&marked(Kind::Niri)), &[]),
            Owner::Ours
        );
        assert_eq!(
            owner(Kind::Niri, Some(&marked(Kind::Sway)), &[]),
            Owner::Modified
        );
        // Los espacios al final de las líneas no cuentan.
        assert_eq!(
            owner(
                Kind::Hyprland,
                Some("gaps_in = 5  \ngaps_out = 20\t\n"),
                &factory
            ),
            Owner::Factory
        );
        assert_eq!(
            owner(
                Kind::Hyprland,
                Some("gaps_in = 6\ngaps_out = 20\n"),
                &factory
            ),
            Owner::Modified
        );
        // Sin el archivo de fábrica a mano, todo lo que no es de Smooty es de la persona.
        assert_eq!(
            owner(Kind::Hyprland, Some("gaps_in = 5\ngaps_out = 20\n"), &[]),
            Owner::Modified
        );
    }

    #[test]
    fn absent_is_written_without_backup() {
        let home = tempfile::tempdir().unwrap();
        let outcome = apply_in(Kind::Sway, home.path(), false, &[]);
        let path = home.path().join(".config/sway/config");
        assert_eq!(
            outcome,
            Outcome {
                state: "escrito",
                path: path.clone(),
                backup: None
            }
        );
        assert_eq!(read(&path), marked(Kind::Sway));
        assert!(backups(&path).is_empty());
    }

    #[test]
    fn factory_is_backed_up_once() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join(".config/hypr/hyprland.conf");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "de fábrica\n").unwrap();
        let factory = vec!["de fábrica\n".to_string()];

        let outcome = apply_in(Kind::Hyprland, home.path(), false, &factory);
        let copy = home
            .path()
            .join(".config/hypr/hyprland.conf.bak-2026-12-23");
        assert_eq!(outcome.state, "escrito");
        assert_eq!(outcome.backup, Some(copy.clone()));
        assert_eq!(read(&copy), "de fábrica\n");
        assert_eq!(read(&path), marked(Kind::Hyprland));

        // Ya es de Smooty: la segunda vez no hay otra copia.
        let text = marked(Kind::Hyprland);
        let personal = personal_path(Kind::Hyprland, home.path(), true);
        let again = apply(
            Kind::Hyprland,
            home.path(),
            &text,
            false,
            DATE,
            &factory,
            &personal,
        )
        .unwrap();
        assert_eq!(again.state, "escrito");
        assert_eq!(again.backup, None);
        let third = apply(
            Kind::Hyprland,
            home.path(),
            &text,
            false,
            DATE,
            &factory,
            &personal,
        )
        .unwrap();
        assert_eq!(third.backup, None);
        assert_eq!(backups(&path), vec![copy]);
    }

    #[test]
    fn modified_asks_without_force() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join(".config/sway/config");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "lo mío\n").unwrap();

        let outcome = apply_in(Kind::Sway, home.path(), false, &[]);
        assert_eq!(
            outcome,
            Outcome {
                state: "preguntar",
                path: path.clone(),
                backup: None
            }
        );
        assert_eq!(read(&path), "lo mío\n");
        assert!(backups(&path).is_empty());
        // Sin permiso no se toca nada: tampoco se crea el personal.
        assert!(!home.path().join(".config/sway/personal.conf").exists());
    }

    #[test]
    fn force_backs_up_once() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join(".config/mango/config.conf");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "lo mío\n").unwrap();
        // Una copia de otro día que no se pisa.
        let old = home.path().join(".config/mango/config.conf.bak-2026-12-23");
        fs::write(&old, "copia vieja\n").unwrap();

        let outcome = apply_in(Kind::Mango, home.path(), true, &[]);
        let copy = home
            .path()
            .join(".config/mango/config.conf.bak-2026-12-23-2");
        assert_eq!(outcome.state, "escrito");
        assert_eq!(outcome.backup, Some(copy.clone()));
        assert_eq!(read(&copy), "lo mío\n");
        assert_eq!(read(&old), "copia vieja\n");
        assert_eq!(read(&path), marked(Kind::Mango));

        let personal = personal_path(Kind::Mango, home.path(), true);
        let text = marked(Kind::Mango);
        let again = apply(Kind::Mango, home.path(), &text, true, DATE, &[], &personal).unwrap();
        assert_eq!(again.backup, None);
        let third = apply(Kind::Mango, home.path(), &text, true, DATE, &[], &personal).unwrap();
        assert_eq!(third.backup, None);
        assert_eq!(backups(&path), vec![old, copy]);
        assert_eq!(read(&path), text);
    }

    #[test]
    fn ours_rewritten_without_backup() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join(".config/niri/config.kdl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, format!("{}\nlo de antes\n", marker(Kind::Niri))).unwrap();

        let outcome = apply_in(Kind::Niri, home.path(), false, &[]);
        assert_eq!(
            outcome,
            Outcome {
                state: "escrito",
                path: path.clone(),
                backup: None
            }
        );
        assert_eq!(read(&path), marked(Kind::Niri));
        assert!(backups(&path).is_empty());
    }

    #[test]
    fn personal_created_once_never_overwritten() {
        let home = tempfile::tempdir().unwrap();
        let personal = home.path().join(".config/hypr/personal.conf");
        apply_in(Kind::Hyprland, home.path(), false, &[]);
        assert_eq!(
            read(&personal),
            "# Lo tuyo va acá. Smooty no toca este archivo.\n"
        );

        fs::write(&personal, "mio").unwrap();
        apply_in(Kind::Hyprland, home.path(), false, &[]);
        apply_in(Kind::Hyprland, home.path(), true, &[]);
        assert_eq!(read(&personal), "mio");

        // Sin incluir, el personal vive en la carpeta de Smooty, con el comentario del
        // compositor.
        let inline = personal_path(Kind::Niri, home.path(), false);
        apply(
            Kind::Niri,
            home.path(),
            &marked(Kind::Niri),
            false,
            DATE,
            &[],
            &inline,
        )
        .unwrap();
        assert_eq!(
            read(&home.path().join(".config/smooty/personal/niri")),
            "// Lo tuyo va acá. Smooty no toca este archivo.\n"
        );
        fs::write(&inline, "mio").unwrap();
        apply(
            Kind::Niri,
            home.path(),
            &marked(Kind::Niri),
            false,
            DATE,
            &[],
            &inline,
        )
        .unwrap();
        assert_eq!(read(&inline), "mio");
    }

    #[test]
    fn hyprland_lua_is_not_supported() {
        let home = tempfile::tempdir().unwrap();
        let lua = home.path().join(".config/hypr/hyprland.lua");
        fs::create_dir_all(lua.parent().unwrap()).unwrap();
        fs::write(&lua, "-- mío").unwrap();

        // Ni con permiso.
        let outcome = apply_in(Kind::Hyprland, home.path(), true, &[]);
        assert_eq!(outcome.state, "no_soportado");
        assert_eq!(outcome.backup, None);
        let mut left: Vec<_> = fs::read_dir(lua.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        left.sort();
        assert_eq!(left, vec!["hyprland.lua"]);
        assert_eq!(read(&lua), "-- mío");
    }

    #[test]
    fn system_layout_parses_localectl() {
        let status = "   System Locale: LANG=es_AR.UTF-8\n       VC Keymap: la-latin1\n   X11 Layout: latam\n";
        assert_eq!(system_layout(status), "latam");
        assert_eq!(system_layout("   X11 Layout: latam\n"), "latam");
        assert_eq!(
            system_layout("   X11 Layout: us,es\n    X11 Model: pc105\n"),
            "us,es"
        );
        assert_eq!(system_layout("   System Locale: LANG=C\n"), "us");
        assert_eq!(system_layout(""), "us");
    }

    #[test]
    fn niri_include_from_25_11() {
        assert!(supports_include(Kind::Niri, "niri 25.11 (abc)"));
        assert!(supports_include(Kind::Niri, "niri 26.04"));
        assert!(!supports_include(Kind::Niri, "niri 25.08"));
        assert!(!supports_include(Kind::Niri, "niri 25.05.1 (abc)"));
        // Sin versión no se sabe: se copia el personal al final.
        assert!(!supports_include(Kind::Niri, ""));
        for kind in [Kind::Hyprland, Kind::Sway, Kind::Mango] {
            assert!(supports_include(kind, ""));
        }
    }

    #[test]
    fn hyprland_new_rules_from_0_53() {
        assert!(at_least("v0.53.0", (0, 53)));
        assert!(at_least("Hyprland 0.54.1 built from branch main", (0, 53)));
        assert!(!at_least("v0.52.2-15-gabc", (0, 53)));
        assert!(!at_least("", (0, 53)));
    }

    /// Sway de mentira que anota los comandos y contesta que salieron bien.
    fn fake_sway() -> (tempfile::TempDir, Env, Arc<Mutex<Vec<String>>>) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sway.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let log = Arc::new(Mutex::new(Vec::new()));
        let commands = log.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let commands = commands.clone();
                thread::spawn(move || {
                    loop {
                        let mut header = [0; 14];
                        if stream.read_exact(&mut header).is_err() {
                            return;
                        }
                        let len = u32::from_le_bytes(header[6..10].try_into().unwrap());
                        let kind = u32::from_le_bytes(header[10..].try_into().unwrap());
                        let mut payload = vec![0; len as usize];
                        if stream.read_exact(&mut payload).is_err() {
                            return;
                        }
                        if kind == sway::RUN_COMMAND {
                            let command = String::from_utf8_lossy(&payload).into_owned();
                            commands.lock().unwrap().push(command);
                        }
                        let reply = sway::encode(kind, r#"[{"success":true}]"#);
                        if stream.write_all(&reply).is_err() {
                            return;
                        }
                    }
                });
            }
        });
        let env = Env::from([("SWAYSOCK".into(), path.to_string_lossy().into_owned())]);
        (dir, env, log)
    }

    type Events = Arc<Mutex<Vec<Event>>>;

    /// `run_with` en un hilo, con su canal de pedidos y lo que emite.
    fn start(
        env: Env,
        deadline: Duration,
    ) -> (mpsc::Sender<ConfigMsg>, thread::JoinHandle<()>, Events) {
        let (tx, rx) = mpsc::channel();
        let events = Events::default();
        let emitted = events.clone();
        let worker = thread::spawn(move || {
            run_with(env, rx, &|e| emitted.lock().unwrap().push(e), deadline);
        });
        (tx, worker, events)
    }

    /// Espera hasta que el registro tenga `n` comandos (o 3 s).
    fn wait_for(log: &Arc<Mutex<Vec<String>>>, n: usize) {
        let limit = Instant::now() + Duration::from_secs(3);
        while log.lock().unwrap().len() < n && Instant::now() < limit {
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn capture_resets_after_timeout() {
        let (_dir, env, log) = fake_sway();
        let (tx, worker, _) = start(env, Duration::from_millis(300));
        let started = Instant::now();
        tx.send(ConfigMsg::Capture(true)).unwrap();
        wait_for(&log, 2);
        let waited = started.elapsed();
        assert_eq!(
            *log.lock().unwrap(),
            ["mode smooty-captura", "mode default"]
        );
        assert!(waited >= Duration::from_millis(300), "{waited:?}");
        // El canal sigue abierto: salió por el plazo. Al cerrarlo no vuelve a salir.
        drop(tx);
        worker.join().unwrap();
        assert_eq!(
            *log.lock().unwrap(),
            ["mode smooty-captura", "mode default"]
        );
    }

    #[test]
    fn capture_off_ends_it_before_the_deadline() {
        let (_dir, env, log) = fake_sway();
        let (tx, worker, _) = start(env, Duration::from_secs(60));
        tx.send(ConfigMsg::Capture(true)).unwrap();
        tx.send(ConfigMsg::Capture(false)).unwrap();
        wait_for(&log, 2);
        assert_eq!(
            *log.lock().unwrap(),
            ["mode smooty-captura", "mode default"]
        );
        drop(tx);
        worker.join().unwrap();
        assert_eq!(log.lock().unwrap().len(), 2);
    }

    #[test]
    fn write_without_home_is_an_error() {
        let (_dir, env, _log) = fake_sway();
        let (tx, worker, events) = start(env, CAPTURE_DEADLINE);
        tx.send(ConfigMsg::Write {
            settings: Box::default(),
            force: false,
        })
        .unwrap();
        drop(tx);
        worker.join().unwrap();
        let events = events.lock().unwrap();
        assert!(matches!(events[0], Event::Binds { .. }), "{events:?}");
        assert_eq!(
            events[1],
            Event::CompositorConfig {
                state: "error".into(),
                path: String::new(),
                backup: String::new(),
                msg: "Falta HOME: Smooty no sabe dónde está tu configuración.".into(),
            }
        );
    }

    #[test]
    fn write_without_compositor_is_an_error() {
        let home = tempfile::tempdir().unwrap();
        let env = Env::from([("HOME".into(), home.path().to_string_lossy().into_owned())]);
        let (tx, worker, events) = start(env, CAPTURE_DEADLINE);
        tx.send(ConfigMsg::Write {
            settings: Box::default(),
            force: false,
        })
        .unwrap();
        drop(tx);
        worker.join().unwrap();
        let events = events.lock().unwrap();
        assert_eq!(
            events[1],
            Event::CompositorConfig {
                state: "error".into(),
                path: String::new(),
                backup: String::new(),
                msg: "No hay un compositor conocido: Smooty no sabe qué configuración escribir."
                    .into(),
            }
        );
        // No escribió nada.
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
    }
}
