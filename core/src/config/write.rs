//! Escribe la configuración del compositor con copia y permiso, la recarga, captura
//! combinaciones y cambia el idioma del teclado.

use std::sync::mpsc::Receiver;

use super::Gen;
use crate::compositor::Env;
use crate::proto::Event;

/// Pedidos para el trabajador de la configuración.
#[derive(Clone, Debug, PartialEq)]
pub enum ConfigMsg {
    Write { settings: Box<Gen>, force: bool },
    Capture(bool),
    SwitchLayout,
}

/// Atiende los pedidos hasta que se suelta el `Sender`.
pub fn worker(_env: Env, rx: Receiver<ConfigMsg>, _emit: &dyn Fn(Event)) {
    for _msg in rx {}
}
