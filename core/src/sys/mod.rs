//! Lecturas y acciones sobre el sistema: uso, red, brillo, luz cálida, clima,
//! portapapeles, grabación, fechas y archivos, logind, reducción de ruido, horario del
//! sol, programas instalados, carpeta de fondos, fondos de la web, paquetes,
//! actualizaciones y velocidad de internet.

use std::any::Any;
use std::io;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::proto::Event;

pub mod brightness;
pub mod caps;
pub mod clip;
pub mod cmd;
pub mod date;
pub mod feeds;
pub mod files;
pub mod logind;
pub mod net;
pub mod netspeed;
pub mod night;
pub mod pidfile;
pub mod pkg;
pub mod power;
pub mod rec;
pub mod ruido;
pub mod stats;
pub mod sun;
pub mod upd;
pub mod wallpapers;
pub mod weather;
pub mod webwall;

/// Corre `sudo` con estos argumentos y esta entrada (la contraseña va solo por ahí) y
/// devuelve su salida. En las pruebas, uno de mentira.
pub type Sudo<'a> = &'a dyn Fn(&[&str], &[u8]) -> io::Result<Vec<u8>>;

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

/// Texto de un pánico, para contarlo en un `Error`.
pub(crate) fn panic_text(payload: &(dyn Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("error desconocido")
}
