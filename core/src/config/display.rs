//! La pantalla en vivo, con 15 s para volver atrás.

use std::sync::mpsc::Receiver;

use super::OutputCfg;
use crate::compositor::Env;
use crate::proto::Event;

/// Pedidos para el trabajador de la pantalla.
#[derive(Clone, Debug, PartialEq)]
pub enum DisplayMsg {
    Query,
    Set { output: String, mode: OutputCfg },
    Confirm,
    Revert,
    Power(bool),
}

/// Al arrancar emite la pantalla vacía, sin consultar al compositor (eso se pide al
/// abrir Pantalla); después atiende los pedidos hasta que se suelta el `Sender`.
pub fn worker(_env: Env, rx: Receiver<DisplayMsg>, emit: &dyn Fn(Event)) {
    emit(Event::Display {
        outputs: Vec::new(),
        pending: String::new(),
    });
    for _msg in rx {}
}
