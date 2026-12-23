//! Grabación de pantalla con `gpu-screen-recorder` o `wf-recorder`.
//!
//! Por ahora es solo el andamiaje: el trabajador recibe los pedidos y no hace nada.

use std::sync::mpsc::Receiver;

use crate::compositor::Env;
use crate::proto::Event;

/// Pedido para el trabajador de la grabación.
pub enum RecMsg {
    /// Graba el monitor `output` en el archivo `path`.
    Start {
        output: String,
        path: String,
    },
    Stop,
}

/// Atiende los pedidos de grabación hasta que se suelta el `Sender`.
pub fn worker(_env: Env, rx: Receiver<RecMsg>, _emit: &dyn Fn(Event)) {
    for _msg in rx {}
}
