//! Uso de CPU, GPU, RAM y temperatura.
//!
//! Esqueleto: lo completa la Tarea 4.

use std::sync::atomic::AtomicBool;

use crate::proto::Event;

/// Fuente `sys`.
pub fn run(_stop: &AtomicBool, _emit: &dyn Fn(Event)) {}
