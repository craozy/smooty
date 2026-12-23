//! Brillo de la pantalla, por backlight o `ddcutil`.
//!
//! Esqueleto: lo completa la Tarea 6.

use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Sender};

use super::Emit;
use crate::proto::Event;

/// Fuente `brightness`.
pub fn run(_stop: &AtomicBool, _emit: &dyn Fn(Event)) {}

/// Canal por el que se pide un brillo nuevo, en porcentaje.
pub fn setter(_emit: Emit) -> Sender<u8> {
    mpsc::channel().0
}
