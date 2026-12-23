//! Salida y puesta del sol, para la luz cálida "Del atardecer al amanecer".

use std::time::SystemTime;

/// Ubica ciudades y dice si allá es de noche.
#[derive(Debug, Default)]
pub struct Locator {}

impl Locator {
    pub fn new() -> Locator {
        Locator {}
    }

    /// Si es de noche en `city` en el momento `now`; `None` si no se pudo ubicar.
    pub fn is_night(&mut self, _city: &str, _now: SystemTime) -> Option<bool> {
        None
    }
}
