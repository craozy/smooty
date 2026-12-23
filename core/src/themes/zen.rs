//! Zen con los colores de Smooty en vivo.

use std::path::{Path, PathBuf};

use crate::proto::{Event, Secret};
use crate::sys::Sudo;

/// Cómo está instalado Zen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Install {
    Native(PathBuf),
    Flatpak,
}

/// El perfil de Zen en uso y cómo está instalado.
pub fn find_profile(_home: &Path) -> Option<(PathBuf, Install)> {
    None
}

/// Cómo está Zen: `sin_zen`, `flatpak`, `listo`, `falta_cargador` o `nada`.
pub fn status(_home: &Path, _which: &dyn Fn(&str) -> Option<PathBuf>) -> Event {
    Event::Zen {
        state: "sin_zen".into(),
        msg: String::new(),
    }
}

/// Prepara el perfil e instala el cargador con `sudo` (la contraseña va por stdin).
pub fn install(
    home: &Path,
    _password: &Secret,
    which: &dyn Fn(&str) -> Option<PathBuf>,
    _sudo: Sudo,
    _date: &str,
) -> Event {
    status(home, which)
}
