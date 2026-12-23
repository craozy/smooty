//! Fuentes que corren solo mientras la shell las mira.
//!
//! Esqueleto: lo completa la Tarea 3.

use super::{Emit, Source};

/// Las fuentes que están corriendo.
pub struct Feeds {
    _emit: Emit,
    _lookup: fn(&str) -> Option<Source>,
}

impl Feeds {
    pub fn new(emit: Emit) -> Feeds {
        Feeds::with_lookup(emit, super::source)
    }

    /// Como `new`, pero busca las fuentes con `lookup`.
    pub fn with_lookup(emit: Emit, lookup: fn(&str) -> Option<Source>) -> Feeds {
        Feeds {
            _emit: emit,
            _lookup: lookup,
        }
    }

    /// Arranca (`on`) o para la fuente `name`.
    pub fn set(&mut self, _name: &str, _on: bool) {}

    /// Para todas las fuentes.
    pub fn stop_all(&mut self) {}
}
