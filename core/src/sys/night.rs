//! Luz cálida con `wlsunset` o `hyprsunset`.
//!
//! Esqueleto: lo completa la Tarea 7.

use std::path::PathBuf;

use crate::compositor::Kind;
use crate::proto::Event;

/// El programa de luz cálida que está corriendo, si hay uno.
pub struct Night;

impl Night {
    pub fn new() -> Night {
        Night
    }

    /// Prende (`on`) la luz cálida con la calidez `warm` (0 a 100), o la apaga.
    /// `which` busca los programas.
    pub fn apply(
        &mut self,
        _kind: Option<Kind>,
        on: bool,
        _warm: u8,
        _which: &dyn Fn(&str) -> Option<PathBuf>,
    ) -> Result<Event, String> {
        Ok(Event::Night {
            on,
            tool: String::new(),
        })
    }
}

impl Default for Night {
    fn default() -> Night {
        Night::new()
    }
}
