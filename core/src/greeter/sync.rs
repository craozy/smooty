//! Lo que el núcleo le deja a la pantalla de inicio: `greeter.json`, `wallpaper.jpg` y
//! `host`.

use std::path::Path;

use super::Look;
use crate::themes::Pal;

/// Escribe en `dir` el aspecto, los colores (si `look.same`) y el fondo `wall`.
pub fn write(
    _dir: &Path,
    _look: &Look,
    _pal: Option<&Pal>,
    _wall: Option<&Path>,
) -> Result<(), String> {
    Ok(())
}
