//! Combinaciones de teclas: la notación de Smooty (`Super + Mayús + S`) y la de cada
//! compositor.

use crate::compositor::Kind;

/// Un modificador. Una combinación los guarda en este orden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mod {
    Super,
    Ctrl,
    Alt,
    Shift,
}

/// Modificadores y tecla.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Combo {
    pub mods: Vec<Mod>,
    pub key: String,
}

/// Lee una combinación en la notación de Smooty.
pub fn parse(s: &str) -> Result<Combo, String> {
    Err(format!("combinación inválida: {s}"))
}

/// Lee solo modificadores (al menos uno).
pub fn parse_mods(s: &str) -> Result<Vec<Mod>, String> {
    Err(format!("combinación inválida: {s}"))
}

/// La combinación como la escribe `kind`.
pub fn render(_kind: Kind, _combo: &Combo) -> Result<String, String> {
    Err("todavía no".into())
}
