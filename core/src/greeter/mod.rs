//! La pantalla de inicio de sesión: lo que el núcleo le deja (colores, fondo y
//! compositor) y "Entrar sin contraseña".

pub mod auto;
pub mod host;
pub mod sync;

use std::fs::{self, OpenOptions};
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Deserializer, Serialize};

use crate::compositor::{self, Env, Kind};
use crate::proto::{Event, Secret};
use crate::sys::{Sudo, cmd, date, panic_text};
use crate::themes::Pal;

/// Donde la pantalla de inicio lee lo que le deja el núcleo.
pub const DATA: &str = "/var/lib/smooty/greeter";

/// Donde el instalador deja la shell y lo demás de Smooty.
pub const SHARE: &str = "/usr/local/share/smooty";

/// La configuración de greetd.
pub const GREETD: &str = "/etc/greetd/config.toml";

/// Las sesiones instaladas.
pub const SESSIONS: &str = "/usr/share/wayland-sessions";

/// Las cuentas del equipo.
pub const PASSWD: &str = "/etc/passwd";

/// Cuánto se espera sin pedidos nuevos antes de escribir los datos.
const WAIT: Duration = Duration::from_secs(1);

/// Cuánto puede tardar cada `sudo` (con la contraseña mala, `sudo` demora la respuesta).
const SUDO_TIMEOUT: Duration = Duration::from_secs(30);

/// Las rutas del sistema que usa la pantalla de inicio.
#[derive(Clone, Debug, PartialEq)]
pub struct Paths {
    pub data: PathBuf,
    pub share: PathBuf,
    pub greetd: PathBuf,
    pub sessions: PathBuf,
    pub passwd: PathBuf,
    /// `$XDG_RUNTIME_DIR`: el temporal de `config.toml` va en `smooty/greetd` adentro,
    /// solo si es seguro (ver `files::private_dir_in`). Sin ella no se cambia
    /// `config.toml`: un temporal que otro usuario pudiera cambiar lo instalaría `sudo`.
    pub runtime: Option<PathBuf>,
}

impl Paths {
    /// Las rutas de `env`. Con `SMOOTY_ROOT` (no vacío) cuelgan de esa carpeta en vez
    /// de `/`; vale siempre, no solo en las pruebas. `runtime` es su
    /// `XDG_RUNTIME_DIR`.
    pub fn from_env(env: &Env) -> Paths {
        let root = env
            .get("SMOOTY_ROOT")
            .filter(|root| !root.is_empty())
            .map_or(Path::new("/"), Path::new);
        let runtime = env
            .get("XDG_RUNTIME_DIR")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from);
        Paths {
            runtime,
            ..Paths::under(root)
        }
    }

    /// Las rutas de siempre, colgando de `root`, sin `XDG_RUNTIME_DIR`.
    pub fn under(root: &Path) -> Paths {
        let at = |path: &str| root.join(path.trim_start_matches('/'));
        Paths {
            data: at(DATA),
            share: at(SHARE),
            greetd: at(GREETD),
            sessions: at(SESSIONS),
            passwd: at(PASSWD),
            runtime: None,
        }
    }
}

/// El aspecto de Ajustes que copia la pantalla de inicio. Lo que falta, de fábrica.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Look {
    /// Mismo fondo y colores que el escritorio.
    pub same: bool,
    pub font: String,
    #[serde(deserialize_with = "rounded")]
    pub redondez: u32,
    #[serde(deserialize_with = "rounded")]
    pub rebote: u32,
    #[serde(deserialize_with = "rounded")]
    pub velocidad: u32,
    pub calma: bool,
    /// La sesión predeterminada (el `Name` de su `.desktop`); vacía, sin preferencia.
    pub session: String,
    /// Recordar el último usuario.
    pub remember: bool,
    /// La distribución del teclado (`teclado` de Ajustes); vacía, la del sistema.
    pub layout: String,
    /// El idioma de la shell (`es`, `en`, `pt`); vacío, el del sistema.
    pub lang: String,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            same: true,
            font: "Google Sans Flex".into(),
            redondez: 100,
            rebote: 50,
            velocidad: 100,
            calma: false,
            session: String::new(),
            remember: true,
            layout: String::new(),
            lang: String::new(),
        }
    }
}

/// Un número entero o con decimales, redondeado; lo negativo queda en 0.
fn rounded<'de, D: Deserializer<'de>>(de: D) -> Result<u32, D::Error> {
    let n = f64::deserialize(de)?;
    Ok(if n.is_finite() && n > 0.0 {
        n.round().min(f64::from(u32::MAX)) as u32
    } else {
        0
    })
}

/// Pedidos para el trabajador de la pantalla de inicio.
#[derive(Clone, Debug, PartialEq)]
pub enum GreeterMsg {
    Sync(Look),
    /// Una paleta emitida, con la imagen de la que salió.
    Palette {
        pal: Pal,
        path: Option<String>,
    },
    Auto {
        on: bool,
        user: String,
        session: String,
        password: Secret,
    },
}

/// Una sesión instalada: el `Name` y el `Exec` de su `.desktop`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Session {
    pub name: String,
    pub exec: String,
}

/// Las sesiones de `dir`: primero los 4 compositores (Hyprland, Niri, MangoWC, Sway),
/// después las demás por nombre. Las ocultas (`Hidden=true`) no cuentan.
pub(crate) fn sessions(dir: &Path) -> Vec<Session> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<Session> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "desktop"))
        .filter_map(|path| desktop_entry(&fs::read_to_string(path).ok()?))
        .collect();
    let rank = |s: &Session| match Kind::parse(&s.name) {
        Some(Kind::Hyprland) => 0,
        Some(Kind::Niri) => 1,
        Some(Kind::Mango) => 2,
        Some(Kind::Sway) => 3,
        None => 4,
    };
    found.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.name.cmp(&b.name)));
    found.dedup_by(|a, b| a.name == b.name);
    found
}

/// `Name` y `Exec` del grupo `[Desktop Entry]`, si los tiene y no está oculta.
fn desktop_entry(text: &str) -> Option<Session> {
    let (mut name, mut exec, mut hidden) = (None, None, false);
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| inside) else {
            continue;
        };
        let value = value.trim().to_string();
        match key.trim() {
            "Name" => name = name.or(Some(value)),
            "Exec" => exec = exec.or(Some(value)),
            "Hidden" => hidden = value == "true",
            _ => {}
        }
    }
    let name = name.filter(|name| !name.is_empty() && !hidden)?;
    Some(Session {
        name,
        exec: exec.filter(|exec| !exec.is_empty())?,
    })
}

/// La sesión que nombra `name`: por su `Name` sin importar mayúsculas o por el id del
/// compositor (`niri` es "Niri").
pub(crate) fn find_session(dir: &Path, name: &str) -> Option<Session> {
    let all = sessions(dir);
    let wanted = name.trim().to_lowercase();
    if wanted.is_empty() {
        return None;
    }
    let by_name = all.iter().position(|s| s.name.to_lowercase() == wanted);
    let by_kind = || {
        let kind = Kind::parse(&wanted)?;
        all.iter().position(|s| Kind::parse(&s.name) == Some(kind))
    };
    by_name.or_else(by_kind).map(|i| all[i].clone())
}

/// Si `user` es una persona del equipo según `passwd` (formato de `/etc/passwd`): UID
/// de 1000 a 59999 y un shell que no sea `nologin` ni `false`, como los usuarios que
/// muestra la pantalla de inicio.
pub(crate) fn is_person(passwd: &str, user: &str) -> bool {
    passwd.lines().any(|line| {
        let fields: Vec<&str> = line.split(':').collect();
        let [name, _, uid, _, _, _, shell] = fields[..] else {
            return false;
        };
        let real_shell =
            !shell.is_empty() && !shell.ends_with("/nologin") && !shell.ends_with("/false");
        name == user
            && uid
                .parse()
                .is_ok_and(|uid: u32| (1000..60000).contains(&uid))
            && real_shell
    })
}

/// Para que dos pruebas a la vez no usen el mismo nombre.
static PROBES: AtomicUsize = AtomicUsize::new(0);

/// Si `dir` es una carpeta donde se pueden crear archivos. Lo prueba de verdad con un
/// archivo que borra enseguida.
pub(crate) fn can_write(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let n = PROBES.fetch_add(1, Ordering::Relaxed);
    let probe = dir.join(format!(".smooty-probe-{}-{n}", std::process::id()));
    match OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Cómo está la pantalla de inicio.
pub fn status(paths: &Paths) -> Event {
    status_with(paths, String::new())
}

/// `status` con un mensaje para la shell.
pub(crate) fn status_with(paths: &Paths, msg: String) -> Event {
    let config = fs::read_to_string(&paths.greetd).unwrap_or_default();
    let installed = paths.share.join("shell/greeter.qml").is_file()
        && auto::value(&config, "default_session", "command")
            .is_some_and(|command| command.contains("smooty-greeter"));
    Event::Greeter {
        installed,
        writable: can_write(&paths.data),
        auto_user: auto::auto_user(&config),
        msg,
        sessions: sessions(&paths.sessions)
            .into_iter()
            .map(|s| s.name)
            .collect(),
    }
}

/// Lo que el trabajador recuerda entre pedidos.
#[derive(Default)]
struct State {
    look: Option<Look>,
    pal: Option<Pal>,
    /// La imagen del fondo del escritorio.
    wall: Option<PathBuf>,
    /// La imagen (y su fecha) que ya está en `wallpaper.jpg`.
    written: Option<(PathBuf, SystemTime)>,
}

/// La ruta de `path` con la fecha de su última modificación.
fn stamp(path: &Path) -> Option<(PathBuf, SystemTime)> {
    let modified = fs::metadata(path).and_then(|m| m.modified()).ok()?;
    Some((path.to_path_buf(), modified))
}

impl State {
    /// Escribe los datos si ya hay un aspecto y la carpeta se puede escribir, y avisa.
    /// El fondo solo se vuelve a achicar si cambió la imagen o falta `wallpaper.jpg`.
    fn flush(&mut self, paths: &Paths, emit: &dyn Fn(Event)) {
        let Some(look) = &self.look else { return };
        if !can_write(&paths.data) {
            return;
        }
        let now = self.wall.as_deref().and_then(stamp);
        let fresh = look.same
            && self.wall.is_some()
            && (now != self.written || !paths.data.join(sync::WALLPAPER).exists());
        let wall = self.wall.as_deref().filter(|_| fresh);
        let result = sync::write(&paths.data, look, self.pal.as_ref(), wall);
        if result.is_ok() {
            if !look.same {
                self.written = None;
            } else if fresh {
                self.written = now;
            }
        }
        emit(status_with(paths, result.err().unwrap_or_default()));
    }
}

/// Corre `job`; si entra en pánico, lo cuenta y sigue.
fn shielded(emit: &dyn Fn(Event), what: &str, job: impl FnOnce()) {
    if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(job)) {
        emit(Event::error_from(
            "greeter",
            format!("falló {what}: {}", panic_text(&*payload)),
        ));
    }
}

/// `sudo` de verdad, con sus mensajes en inglés para reconocer la contraseña mala.
fn real_sudo(args: &[&str], input: &[u8]) -> io::Result<Vec<u8>> {
    let mut argv = vec!["LC_ALL=C", "sudo"];
    argv.extend_from_slice(args);
    cmd::pipe("env", &argv, input, SUDO_TIMEOUT)
}

/// Atiende los pedidos hasta que se suelta el `Sender`.
pub fn worker(env: Env, rx: Receiver<GreeterMsg>, emit: &dyn Fn(Event)) {
    let current = compositor::detect(&env);
    run_with(&Paths::from_env(&env), WAIT, current, &real_sudo, rx, emit);
}

/// Como `worker`, con las rutas, la espera y el `sudo` que se le pasen. Cada `Sync` o
/// paleta espera `wait` sin pedidos nuevos antes de escribir; nada se escribe hasta
/// tener un aspecto. Lo pendiente se escribe al soltarse el `Sender`. "Entrar sin
/// contraseña" se atiende enseguida; con la sesión vacía (sin preferencia en Ajustes)
/// usa la de `current`, el compositor que está corriendo.
pub fn run_with(
    paths: &Paths,
    wait: Duration,
    current: Option<Kind>,
    sudo: Sudo,
    rx: Receiver<GreeterMsg>,
    emit: &dyn Fn(Event),
) {
    let mut state = State::default();
    let mut pending = false;
    loop {
        let msg = if pending {
            match rx.recv_timeout(wait) {
                Ok(msg) => msg,
                Err(timeout) => {
                    pending = false;
                    shielded(emit, "la pantalla de inicio", || state.flush(paths, emit));
                    if timeout == RecvTimeoutError::Disconnected {
                        return;
                    }
                    continue;
                }
            }
        } else {
            match rx.recv() {
                Ok(msg) => msg,
                Err(_) => return,
            }
        };
        match msg {
            GreeterMsg::Sync(look) => {
                state.look = Some(look);
                pending = true;
            }
            GreeterMsg::Palette { pal, path } => {
                state.pal = Some(pal);
                if let Some(path) = path {
                    state.wall = Some(PathBuf::from(path));
                }
                pending = true;
            }
            GreeterMsg::Auto {
                on,
                user,
                session,
                password,
            } => shielded(emit, "entrar sin contraseña", || {
                let session = match (session.trim(), current) {
                    ("", Some(kind)) => kind.name().to_string(),
                    _ => session,
                };
                emit(auto::set(
                    on,
                    &user,
                    &session,
                    &password,
                    paths,
                    sudo,
                    &date::today(),
                ))
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_hang_from_smooty_root() {
        let real = Paths::from_env(&Env::new());
        assert_eq!(real.data, Path::new(DATA));
        assert_eq!(real.share, Path::new(SHARE));
        assert_eq!(real.greetd, Path::new(GREETD));
        assert_eq!(real.sessions, Path::new(SESSIONS));

        let env = Env::from([("SMOOTY_ROOT".to_string(), "/tmp/raiz".to_string())]);
        let test = Paths::from_env(&env);
        assert_eq!(test.data, Path::new("/tmp/raiz/var/lib/smooty/greeter"));
        assert_eq!(test.greetd, Path::new("/tmp/raiz/etc/greetd/config.toml"));
        assert_eq!(test.passwd, Path::new("/tmp/raiz/etc/passwd"));
        assert_eq!(
            Paths::from_env(&Env::from([("SMOOTY_ROOT".to_string(), String::new())])),
            real
        );
        assert_eq!(real.runtime, None);

        // Los temporales, en la carpeta de la sesión.
        let env = Env::from([
            ("XDG_RUNTIME_DIR".to_string(), "/run/user/1000".to_string()),
            ("SMOOTY_ROOT".to_string(), "/tmp/raiz".to_string()),
        ]);
        assert_eq!(
            Paths::from_env(&env).runtime,
            Some(PathBuf::from("/run/user/1000"))
        );
        let env = Env::from([("XDG_RUNTIME_DIR".to_string(), String::new())]);
        assert_eq!(Paths::from_env(&env).runtime, None);
    }
}
