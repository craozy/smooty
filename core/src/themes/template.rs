//! Plantillas con la sintaxis de matugen.

use super::Pal;

/// La plantilla llena y lo que no entendió (queda igual en el texto).
pub fn render(tpl: &str, _pal: &Pal) -> (String, Vec<String>) {
    (tpl.to_string(), Vec::new())
}
