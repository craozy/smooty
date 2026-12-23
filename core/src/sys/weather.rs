//! Clima de Open-Meteo, consultado con `curl`.
//!
//! Esqueleto: lo completa la Tarea 8.

use std::time::Instant;

use crate::proto::Event;

/// Consulta el clima de `city`.
pub fn fetch(city: &str) -> Result<Event, String> {
    Ok(Event::Weather {
        city: city.to_string(),
        temp: 0,
        max: 0,
        icon: String::new(),
        desc: String::new(),
    })
}

/// Últimas respuestas, por ciudad.
pub struct Cache;

impl Cache {
    pub fn new() -> Cache {
        Cache
    }

    /// El clima de `city` en el momento `now`; lo pide con `fetch` si hace falta.
    pub fn get(
        &mut self,
        city: &str,
        _now: Instant,
        fetch: &dyn Fn(&str) -> Result<Event, String>,
    ) -> Result<Event, String> {
        fetch(city)
    }
}

impl Default for Cache {
    fn default() -> Cache {
        Cache::new()
    }
}
