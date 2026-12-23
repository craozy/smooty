//! El compositor mínimo donde corre la pantalla de inicio.

use crate::compositor::Kind;

/// La configuración mínima de `kind`: el teclado `layout` y el arranque de `qml`.
pub fn config(_kind: Kind, _layout: &str, _qml: &str) -> String {
    String::new()
}
