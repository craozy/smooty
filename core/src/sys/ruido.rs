//! Reducción de ruido del micrófono con un `pipewire` propio.

use std::sync::mpsc::Receiver;

use crate::compositor::Env;
use crate::proto::Event;

/// Pedidos para el trabajador del filtro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuidoMsg {
    Set(bool),
}

/// Atiende los pedidos hasta que se suelta el `Sender`.
pub fn worker(_env: Env, rx: Receiver<RuidoMsg>, _emit: &dyn Fn(Event)) {
    for _msg in rx {}
}
