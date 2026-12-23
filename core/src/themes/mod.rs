//! Temas para otras apps: plantillas con la sintaxis de matugen llenas con la paleta.

pub mod apps;
pub mod matugen;
pub mod nvim;
pub mod roles;
pub mod template;
pub mod zen;

use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;

use crate::color::{self, Style};
use crate::compositor::Env;
use crate::proto::{Custom, Event, Secret};

/// La paleta en uso, con lo que hace falta para llenar plantillas.
#[derive(Clone, Debug, PartialEq)]
pub struct Pal {
    pub dark: bool,
    pub hue: f64,
    pub chroma: f64,
    pub style: Style,
    /// Los 12 colores de Smooty en `#rrggbb`, en el modo en uso.
    pub colors: BTreeMap<String, String>,
    /// Los mismos, en el otro modo.
    pub other: BTreeMap<String, String>,
    /// Solo con matugen: rol de matugen → (oscuro, claro).
    pub roles: Option<BTreeMap<String, (String, String)>>,
}

impl Pal {
    /// La paleta que calcula Smooty con una semilla.
    pub fn smooty(hue: f64, chroma: f64, style: Style, dark: bool) -> Pal {
        Pal {
            dark,
            hue,
            chroma,
            style,
            colors: color::palette_hex(hue, chroma, style, dark),
            other: color::palette_hex(hue, chroma, style, !dark),
            roles: None,
        }
    }
}

/// Pedidos para el trabajador de los temas.
#[derive(Clone, Debug, PartialEq)]
pub enum ThemeMsg {
    Palette(Pal),
    Config {
        apps: Vec<String>,
        custom: Vec<Custom>,
    },
    Link(String),
    Zen(Secret),
    Nvim(bool),
}

/// Atiende los pedidos hasta que se suelta el `Sender`.
pub fn worker(_env: Env, rx: Receiver<ThemeMsg>, _emit: &dyn Fn(Event)) {
    for _msg in rx {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooty_pal_has_both_modes() {
        let pal = Pal::smooty(302.0, 0.14, Style::Vibrante, false);
        assert_eq!(
            pal.colors,
            color::palette_hex(302.0, 0.14, Style::Vibrante, false)
        );
        assert_eq!(
            pal.other,
            color::palette_hex(302.0, 0.14, Style::Vibrante, true)
        );
        assert_eq!((pal.dark, pal.hue, pal.chroma), (false, 302.0, 0.14));
        assert_eq!(pal.roles, None);
    }
}
