//! Bloquear con logind (`Lock`) y antes de suspender (`PrepareForSleep`).

use std::sync::mpsc::Receiver;

use crate::compositor::Env;
use crate::proto::Event;

/// Pedidos para el trabajador de logind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogindMsg {
    /// La shell ya bloqueó: se suelta el inhibidor y se suspende.
    SleepReady,
}

/// Atiende los pedidos hasta que se suelta el `Sender`.
pub fn worker(_env: Env, rx: Receiver<LogindMsg>, _emit: &dyn Fn(Event)) {
    for _msg in rx {}
}
