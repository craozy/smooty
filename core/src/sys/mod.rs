//! Lecturas y acciones sobre el sistema: uso, red, brillo, luz cálida y clima.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::proto::Event;

pub mod brightness;
pub mod cmd;
pub mod feeds;
pub mod net;
pub mod night;
pub mod stats;
pub mod weather;

/// Por dónde un hilo le manda eventos a la shell.
pub type Emit = Arc<dyn Fn(Event) + Send + Sync>;

/// Fuente que se mira mientras la shell la muestra: emite lo que lee hasta que se
/// levanta `stop`.
pub type Source = fn(&AtomicBool, &dyn Fn(Event));

/// La fuente que se llama `name`, si existe.
pub fn source(name: &str) -> Option<Source> {
    match name {
        "sys" => Some(stats::run),
        "net" => Some(net::run),
        "brightness" => Some(brightness::run),
        _ => None,
    }
}
