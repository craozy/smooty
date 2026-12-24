//! Configuración del compositor que genera Smooty.

pub mod binds;
pub mod display;
pub mod hyprland;
pub mod hyprland_lua;
pub mod keys;
pub mod mango;
pub mod niri;
pub mod sway;
pub mod write;

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::compositor::Kind;

/// Lo que la shell le pide escribir.
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Gen {
    /// Los atajos que cambió la persona: id de la acción → combinación (`Super + D`).
    #[serde(default)]
    pub binds: BTreeMap<String, String>,
    #[serde(default)]
    pub apps: Apps,
    /// Los monitores guardados, por nombre.
    #[serde(default)]
    pub outputs: BTreeMap<String, OutputCfg>,
    /// Distribución del teclado en XKB (`latam`, `us,es`), o vacía.
    #[serde(default)]
    pub keyboard: String,
    #[serde(default)]
    pub blur: bool,
    /// Los colores de los bordes, si están prendidos.
    #[serde(default)]
    pub borders: Option<Borders>,
    /// El cursor del mouse, si lo maneja Smooty.
    #[serde(default)]
    pub cursor: Option<Cursor>,
}

/// Un tema de cursor y su tamaño.
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Cursor {
    pub theme: String,
    pub size: u32,
}

impl Gen {
    /// El cursor en la sintaxis de `kind`. Hyprland no lo necesita: el núcleo se lo pide con
    /// `hyprctl setcursor` al empezar la sesión y en cada cambio.
    pub fn cursor_line(&self, kind: Kind) -> Option<String> {
        let Cursor { theme, size } = self.cursor.as_ref()?;
        if !crate::cursor::is_safe(theme) {
            return None;
        }
        match kind {
            Kind::Mango => Some(format!("cursor_theme={theme}\ncursor_size={size}")),
            Kind::Sway => Some(format!("seat * xcursor_theme \"{theme}\" {size}")),
            Kind::Niri => Some(format!(
                "cursor {{\n    xcursor-theme \"{theme}\"\n    xcursor-size {size}\n}}"
            )),
            Kind::Hyprland => None,
        }
    }
}

/// Las apps predeterminadas, con su comando ya listo.
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Apps {
    pub terminal: String,
    pub browser: String,
    pub files: String,
}

/// Cómo se usa un monitor.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq, Default)]
pub struct OutputCfg {
    pub width: u32,
    pub height: u32,
    pub hz: f64,
    pub scale: f64,
    /// En grados: 0, 90, 180 o 270.
    pub transform: u16,
    /// `"no"`, `"si"` o `"juego"`.
    pub vrr: String,
}

/// Colores de los bordes de las ventanas, en `#rrggbb`.
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Borders {
    pub active: String,
    pub inactive: String,
    pub text: String,
}

/// Lo que se sabe del compositor al generar.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Ctx {
    pub version: String,
    /// Si el archivo principal puede incluir el personal.
    pub include: bool,
    pub personal: PathBuf,
    /// El contenido del personal, para copiarlo al final si no se puede incluir.
    pub personal_text: String,
    /// La distribución del teclado, ya resuelta.
    pub layout: String,
    /// Hyprland ≥ 0.53: la sintaxis nueva de `layerrule`.
    pub new_rules: bool,
    /// Hyprland ≥ 0.57: la configuración va en Lua (`hyprland.lua`).
    pub lua: bool,
}

/// Cómo empieza un comentario en el archivo del compositor.
pub fn comment(kind: Kind) -> &'static str {
    comment_for(kind, false)
}

/// Como [`comment`]; con `lua`, el de Hyprland en Lua.
pub fn comment_for(kind: Kind, lua: bool) -> &'static str {
    match kind {
        Kind::Niri => "//",
        Kind::Hyprland if lua => "--",
        _ => "#",
    }
}

/// La primera línea de todo archivo que genera Smooty: así se sabe que es suyo.
pub fn marker(kind: Kind) -> String {
    marker_for(kind, false)
}

/// Como [`marker`]; con `lua`, la de Hyprland en Lua.
pub fn marker_for(kind: Kind, lua: bool) -> String {
    format!(
        "{} Generado por Smooty. No lo edites: se pisa al cambiar algo en Ajustes. Lo tuyo va en el archivo personal.",
        comment_for(kind, lua)
    )
}

/// El archivo entero del compositor, con las líneas de atajos ya armadas. Hyprland con
/// `ctx.lua` va en Lua.
pub fn generate(kind: Kind, settings: &Gen, ctx: &Ctx, binds: &[String]) -> String {
    let lua = kind == Kind::Hyprland && ctx.lua;
    let body = match kind {
        Kind::Hyprland if lua => hyprland_lua::body(settings, ctx, binds),
        Kind::Hyprland => hyprland::body(settings, ctx, binds),
        Kind::Niri => niri::body(settings, ctx, binds),
        Kind::Sway => sway::body(settings, ctx, binds),
        Kind::Mango => mango::body(settings, ctx, binds),
    };
    format!("{}\n{body}", marker_for(kind, lua))
}

/// Opción de XKB para cambiar de distribución con Alt + Mayús.
const TOGGLE: &str = "grp:alt_shift_toggle";

/// El bloque del teclado para `kind`, sin salto de línea al final. Con más de una
/// distribución (`us,es`) suma Alt + Mayús para cambiar. De `layout` quedan solo las
/// letras, los números y `,_-()`: nada que corte la línea o la cadena. Las comas de más
/// (al principio, al final o repetidas) se sacan: `us,` es una sola. Vacía, `us`.
pub fn keyboard(kind: Kind, layout: &str) -> String {
    let layout = clean_layout(layout);
    let many = layout.contains(',');
    let mut lines = Vec::new();
    match kind {
        Kind::Hyprland => {
            lines.push("input {".to_string());
            lines.push(format!("    kb_layout = {layout}"));
            if many {
                lines.push(format!("    kb_options = {TOGGLE}"));
            }
            lines.push("}".into());
        }
        Kind::Sway => {
            lines.push("input type:keyboard {".to_string());
            lines.push(format!("    xkb_layout {layout}"));
            if many {
                lines.push(format!("    xkb_options {TOGGLE}"));
            }
            lines.push("}".into());
        }
        Kind::Niri => {
            lines.extend(["input {", "    keyboard {", "        xkb {"].map(String::from));
            lines.push(format!("            layout \"{layout}\""));
            if many {
                lines.push(format!("            options \"{TOGGLE}\""));
            }
            lines.extend(["        }", "    }", "}"].map(String::from));
        }
        Kind::Mango => {
            lines.push(format!("xkb_rules_layout={layout}"));
            if many {
                lines.push(format!("xkb_rules_options={TOGGLE}"));
            }
        }
    }
    lines.join("\n")
}

/// El bloque del teclado de Hyprland en Lua, como [`keyboard`]. Lo que queda de
/// `layout` no tiene comillas ni barras: va tal cual dentro de la cadena.
pub fn keyboard_lua(layout: &str) -> String {
    let layout = clean_layout(layout);
    let mut lines = vec![
        "hl.config({".to_string(),
        "    input = {".into(),
        format!("        kb_layout = \"{layout}\","),
    ];
    if layout.contains(',') {
        lines.push(format!("        kb_options = \"{TOGGLE}\","));
    }
    lines.extend(["    },", "})"].map(String::from));
    lines.join("\n")
}

/// `layout` con solo letras, números y `,_-()`, sin comas de más; vacía, `us`.
fn clean_layout(layout: &str) -> String {
    let clean: String = layout
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ',' | '_' | '-' | '(' | ')'))
        .collect();
    let layout = clean
        .split(',')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(",");
    if layout.is_empty() {
        "us".into()
    } else {
        layout
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_starts_with_marker() {
        let niri = generate(Kind::Niri, &Gen::default(), &Ctx::default(), &[]);
        assert!(
            niri.starts_with("// Generado por Smooty. No lo edites: se pisa al cambiar algo en Ajustes. Lo tuyo va en el archivo personal.\n"),
            "{niri}"
        );
        let sway = generate(Kind::Sway, &Gen::default(), &Ctx::default(), &[]);
        assert!(sway.starts_with("# Generado por Smooty."), "{sway}");
        assert_eq!(comment(Kind::Hyprland), "#");
        assert_eq!(comment(Kind::Mango), "#");
    }

    #[test]
    fn cursor_in_each_compositor() {
        let gen_with = |theme: &str| Gen {
            cursor: Some(Cursor {
                theme: theme.into(),
                size: 32,
            }),
            ..Gen::default()
        };
        let line = |kind| gen_with("Smooty-1").cursor_line(kind);
        assert_eq!(
            line(Kind::Mango).unwrap(),
            "cursor_theme=Smooty-1\ncursor_size=32"
        );
        assert_eq!(
            line(Kind::Sway).unwrap(),
            "seat * xcursor_theme \"Smooty-1\" 32"
        );
        assert_eq!(
            line(Kind::Niri).unwrap(),
            "cursor {\n    xcursor-theme \"Smooty-1\"\n    xcursor-size 32\n}"
        );
        assert_eq!(line(Kind::Hyprland), None);
        assert_eq!(Gen::default().cursor_line(Kind::Mango), None);
        // Un nombre que cortaría la línea no se escribe.
        for theme in ["a\nexec=x", "a\"b", "../x", ""] {
            assert_eq!(gen_with(theme).cursor_line(Kind::Mango), None, "{theme:?}");
        }
    }

    #[test]
    fn keyboard_one_layout() {
        assert_eq!(
            keyboard(Kind::Hyprland, "latam"),
            "input {\n    kb_layout = latam\n}"
        );
        assert_eq!(
            keyboard(Kind::Sway, "latam"),
            "input type:keyboard {\n    xkb_layout latam\n}"
        );
        assert_eq!(
            keyboard(Kind::Niri, "latam"),
            "input {\n    keyboard {\n        xkb {\n            layout \"latam\"\n        }\n    }\n}"
        );
        assert_eq!(keyboard(Kind::Mango, "latam"), "xkb_rules_layout=latam");
    }

    #[test]
    fn keyboard_comma_adds_toggle() {
        assert_eq!(
            keyboard(Kind::Hyprland, "us,es"),
            "input {\n    kb_layout = us,es\n    kb_options = grp:alt_shift_toggle\n}"
        );
        assert_eq!(
            keyboard(Kind::Sway, "us,es"),
            "input type:keyboard {\n    xkb_layout us,es\n    xkb_options grp:alt_shift_toggle\n}"
        );
        assert_eq!(
            keyboard(Kind::Niri, "us,es"),
            "input {\n    keyboard {\n        xkb {\n            layout \"us,es\"\n            options \"grp:alt_shift_toggle\"\n        }\n    }\n}"
        );
        assert_eq!(
            keyboard(Kind::Mango, "us,es"),
            "xkb_rules_layout=us,es\nxkb_rules_options=grp:alt_shift_toggle"
        );
    }

    #[test]
    fn keyboard_cleans_what_the_person_typed() {
        // Los espacios sobran y nada puede cortar la línea ni la cadena de Niri.
        assert_eq!(
            keyboard(Kind::Mango, " us, es "),
            keyboard(Kind::Mango, "us,es")
        );
        assert_eq!(
            keyboard(Kind::Mango, "us\nexec_once=rm\""),
            "xkb_rules_layout=usexec_oncerm"
        );
        assert_eq!(keyboard(Kind::Mango, ""), "xkb_rules_layout=us");
    }

    #[test]
    fn keyboard_ignores_stray_commas() {
        // `us,` es una sola distribución: sin Alt + Mayús.
        assert_eq!(keyboard(Kind::Mango, "us,"), "xkb_rules_layout=us");
        assert_eq!(keyboard(Kind::Mango, ",latam"), "xkb_rules_layout=latam");
        assert_eq!(
            keyboard(Kind::Mango, ",us,,es,"),
            "xkb_rules_layout=us,es\nxkb_rules_options=grp:alt_shift_toggle"
        );
        assert_eq!(keyboard(Kind::Mango, ",,"), "xkb_rules_layout=us");
    }
}
