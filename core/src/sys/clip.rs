//! Portapapeles con `cliphist`: el historial, sus miniaturas y los fijados.
//!
//! Por ahora es solo el andamiaje: el trabajador recibe los pedidos y no hace nada.

use std::sync::mpsc::Receiver;

use crate::compositor::Env;
use crate::proto::Event;

/// Pedido para el trabajador del portapapeles. `pinned` dice si `id` es un fijado.
pub enum ClipMsg {
    /// La shell empieza (`true`) o deja (`false`) de mirar el historial.
    Watch(bool),
    Copy {
        id: String,
        pinned: bool,
    },
    Delete {
        id: String,
        pinned: bool,
    },
    /// Fija la entrada, o la desfija si `pinned`.
    Pin {
        id: String,
        pinned: bool,
    },
}

/// Atiende los pedidos del portapapeles hasta que se suelta el `Sender`.
pub fn worker(_env: Env, rx: Receiver<ClipMsg>, _emit: &dyn Fn(Event)) {
    for _msg in rx {}
}
