//! La carpeta de fondos, vigilada mientras se mira.

use std::sync::mpsc::Receiver;

use crate::compositor::Env;
use crate::proto::Event;

/// Pedidos para el trabajador de la carpeta de fondos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WallMsg {
    /// Empieza o deja de mirar la carpeta.
    Watch(bool),
    /// La carpeta elegida (`""` es la de fábrica).
    Dir(String),
}

/// Atiende los pedidos hasta que se suelta el `Sender`.
pub fn worker(_env: Env, rx: Receiver<WallMsg>, _emit: &dyn Fn(Event)) {
    for _msg in rx {}
}
