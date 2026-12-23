//! La configuración de Neovim de Omarchy, con los colores de Smooty.

use std::path::Path;

use crate::proto::Event;

/// Ruta relativa a `~/.config/nvim` → contenido.
pub const FILES: &[(&str, &str)] = &[];

/// Instala la configuración; sin `force`, pregunta antes de reemplazar una ajena.
pub fn install(_home: &Path, _force: bool, _date: &str) -> Event {
    Event::Nvim {
        state: "error".into(),
        backup: String::new(),
        msg: "todavía no".into(),
    }
}
