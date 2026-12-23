//! La paleta calculada por matugen.

use std::path::PathBuf;

use super::Pal;
use crate::color::Style;

/// Corre matugen con la imagen `path`; `which` busca el programa.
pub fn palette(
    _path: &str,
    _style: Style,
    _dark: bool,
    _which: &dyn Fn(&str) -> Option<PathBuf>,
) -> Result<Pal, String> {
    Err("todavía no".into())
}
