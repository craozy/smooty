//! Red con `nmcli`.
//!
//! Esqueleto: lo completa la Tarea 5.

use std::sync::atomic::AtomicBool;

use crate::proto::Event;

/// Fuente `net`.
pub fn run(_stop: &AtomicBool, _emit: &dyn Fn(Event)) {}

/// Estado de la red en este momento.
pub fn snapshot() -> Event {
    Event::Network {
        available: false,
        wifi: false,
        kind: "none".into(),
        ssid: String::new(),
        signal: 0,
        networks: Vec::new(),
    }
}

/// Prende o apaga el wifi.
pub fn radio(_on: bool) -> Result<(), String> {
    Ok(())
}

/// Se conecta a la red `ssid`.
pub fn connect(_ssid: &str, _password: Option<&str>) -> Result<(), String> {
    Ok(())
}

/// Se desconecta del wifi.
pub fn disconnect() -> Result<(), String> {
    Ok(())
}
