//! Lo que hay instalado: el sistema, matugen, el filtro de ruido, Neovim, Zen, los
//! programas de fondo ajenos y el selector de archivos.

use crate::compositor::Env;
use crate::proto::Event;

/// Lo que hay instalado, como evento `caps`.
pub fn caps(_env: &Env) -> Event {
    Event::Caps {
        os: String::new(),
        matugen: false,
        rnnoise: false,
        nvim: false,
        zen: String::new(),
        others: Vec::new(),
        chooser: String::new(),
    }
}
