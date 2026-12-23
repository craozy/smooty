//! La pantalla de inicio de sesión: lo que el núcleo le deja (colores, fondo y
//! compositor) y "Entrar sin contraseña".

pub mod auto;
pub mod host;
pub mod sync;

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use serde::{Deserialize, Serialize};

use crate::compositor::Env;
use crate::proto::{Event, Secret};
use crate::themes::Pal;

/// Donde la pantalla de inicio lee lo que le deja el núcleo.
pub const DATA: &str = "/var/lib/smooty/greeter";

/// Donde el instalador deja la shell y lo demás de Smooty.
pub const SHARE: &str = "/usr/local/share/smooty";

/// La configuración de greetd.
pub const GREETD: &str = "/etc/greetd/config.toml";

/// Las sesiones instaladas.
pub const SESSIONS: &str = "/usr/share/wayland-sessions";

/// Las rutas del sistema que usa la pantalla de inicio. Con `SMOOTY_ROOT` (solo en
/// las pruebas) cuelgan de esa carpeta en vez de `/`.
#[derive(Clone, Debug, PartialEq)]
pub struct Paths {
    pub data: PathBuf,
    pub share: PathBuf,
    pub greetd: PathBuf,
    pub sessions: PathBuf,
}

impl Paths {
    pub fn from_env(env: &Env) -> Paths {
        let root = env
            .get("SMOOTY_ROOT")
            .filter(|root| !root.is_empty())
            .map_or(Path::new("/"), Path::new);
        Paths::under(root)
    }

    /// Las rutas de siempre, colgando de `root`.
    pub fn under(root: &Path) -> Paths {
        let at = |path: &str| root.join(path.trim_start_matches('/'));
        Paths {
            data: at(DATA),
            share: at(SHARE),
            greetd: at(GREETD),
            sessions: at(SESSIONS),
        }
    }
}

/// El aspecto de Ajustes que copia la pantalla de inicio.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Look {
    /// Mismo fondo y colores que el escritorio.
    pub same: bool,
    pub font: String,
    pub redondez: u32,
    pub rebote: u32,
    pub velocidad: u32,
    pub calma: bool,
    /// La sesión predeterminada (el `Name` de su `.desktop`).
    pub session: String,
    /// Recordar el último usuario.
    pub remember: bool,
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

/// Cómo está la pantalla de inicio.
pub fn status(_paths: &Paths) -> Event {
    Event::Greeter {
        installed: false,
        writable: false,
        auto_user: String::new(),
        msg: String::new(),
        sessions: Vec::new(),
    }
}

/// Atiende los pedidos hasta que se suelta el `Sender`.
pub fn worker(_env: Env, rx: Receiver<GreeterMsg>, _emit: &dyn Fn(Event)) {
    for _msg in rx {}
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
        assert_eq!(
            Paths::from_env(&Env::from([("SMOOTY_ROOT".to_string(), String::new())])),
            real
        );
    }
}
