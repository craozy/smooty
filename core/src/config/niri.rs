//! Configuración generada de Niri.
//!
//! Antes de la 25.11 Niri no acepta repetir `input`, `layout` ni `binds`: por eso cada
//! uno se escribe una sola vez, y la base no tiene ninguno.

use super::write::top_level_nodes;
use super::{Ctx, Gen, OutputCfg, TERMINAL_SIZE, keyboard};
use crate::compositor::Kind;

const BASE: &str = include_str!("base/niri.kdl");

/// Que las ventanas no dibujen su barra de título.
const NO_CSD: &str = "prefer-no-csd";

/// Los colores del anillo de foco de fábrica: activo e inactivo.
const FOCUS_RING: (&str, &str) = ("#7fc8ff", "#505050");

/// Todo lo que va después de la marca: arranque, monitores, teclado, base, bordes,
/// atajos y personal. Niri todavía no desenfoca las capas ni puede capturar atajos.
pub fn body(settings: &Gen, ctx: &Ctx, binds: &[String]) -> String {
    let mut parts = vec!["spawn-at-startup \"qs\" \"-c\" \"smooty\"".to_string()];
    parts.extend(settings.outputs.iter().map(|(name, cfg)| output(name, cfg)));
    parts.push(input(ctx));
    parts.push(base(ctx));
    let (active, inactive) = match &settings.borders {
        Some(b) => (b.active.as_str(), b.inactive.as_str()),
        None => FOCUS_RING,
    };
    parts.push(layout(active, inactive));
    parts.extend(settings.cursor_line(Kind::Niri));
    if let Some(id) = settings.apps.terminal_regex() {
        // Niri abre las ventanas flotantes en el medio.
        let (w, h) = TERMINAL_SIZE;
        // kitty recuerda si estaba maximizada y lo pide. `include` marca Niri 25.11 o más
        // nuevo; las viejas no conocen `open-maximized-to-edges`.
        let edges = if ctx.include {
            "\n    open-maximized-to-edges false"
        } else {
            ""
        };
        parts.push(format!(
            "window-rule {{\n    match app-id=\"{id}\"\n    open-floating true\n    open-maximized false{edges}\n    default-column-width {{ fixed {w}; }}\n    default-window-height {{ fixed {h}; }}\n}}"
        ));
    }
    // Desde la 25.11 (la que tiene `include`) Niri trae su propio selector de ventanas,
    // con Alt + Tab, Mod + Tab y Alt + `: se apaga, porque Alt + Tab es el de Smooty. Las
    // versiones viejas no conocen la sección y rechazarían el archivo.
    if ctx.include {
        parts.push("recent-windows {\n    off\n}".to_string());
    }
    let lines: String = binds.iter().map(|line| format!("    {line}\n")).collect();
    parts.push(format!("binds {{\n{lines}}}"));
    parts.push(if ctx.include {
        "include \"personal.kdl\"".to_string()
    } else {
        ctx.personal_text.trim_end().to_string()
    });
    parts.retain(|part| !part.is_empty());
    parts.join("\n\n") + "\n"
}

/// La base. Sin `include`, si el personal (que va pegado al final) ya pide
/// `prefer-no-csd`, se saca de la base: Niri anterior a la 25.11 no acepta un nodo
/// repetido.
fn base(ctx: &Ctx) -> String {
    let mine = !ctx.include
        && top_level_nodes(&ctx.personal_text)
            .iter()
            .any(|n| n == NO_CSD);
    let lines = BASE.lines().filter(|line| !mine || line.trim() != NO_CSD);
    lines.collect::<Vec<_>>().join("\n").trim_end().to_string()
}

/// El contenido de una cadena KDL, sin las comillas.
fn escape(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

fn output(name: &str, cfg: &OutputCfg) -> String {
    let transform = match cfg.transform {
        90 => "90",
        180 => "180",
        270 => "270",
        _ => "normal",
    };
    let vrr = match cfg.vrr.as_str() {
        "si" => "    variable-refresh-rate\n",
        "juego" => "    variable-refresh-rate on-demand=true\n",
        _ => "",
    };
    format!(
        "output \"{}\" {{\n    mode \"{}x{}@{:.3}\"\n    scale {}\n    transform \"{transform}\"\n{vrr}}}",
        escape(name),
        cfg.width,
        cfg.height,
        cfg.hz,
        cfg.scale,
    )
}

/// El teclado y el panel táctil, en un solo bloque `input`.
fn input(ctx: &Ctx) -> String {
    let block = keyboard(Kind::Niri, &ctx.layout);
    // Se abre el bloque: se sacan los cierres de `keyboard` y de `input`.
    let mut text = block.trim_end_matches("\n    }\n}").to_string();
    // `include` marca Niri 25.11 o más nuevo; las viejas no conocen `numlock`.
    if ctx.include {
        text.push_str("\n        numlock");
    }
    text + "\n    }\n    touchpad {\n        tap\n        natural-scroll\n    }\n}"
}

/// El diseño de las ventanas, con los valores de fábrica y los colores pedidos.
fn layout(active: &str, inactive: &str) -> String {
    format!(
        r#"layout {{
    gaps 16
    center-focused-column "never"
    preset-column-widths {{
        proportion 0.33333
        proportion 0.5
        proportion 0.66667
    }}
    default-column-width {{ proportion 0.5; }}
    focus-ring {{
        width 4
        active-color "{}"
        inactive-color "{}"
    }}
}}"#,
        escape(active),
        escape(inactive),
    )
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::config::{Borders, OutputCfg};

    fn output(transform: u16, vrr: &str) -> OutputCfg {
        OutputCfg {
            width: 2560,
            height: 1440,
            hz: 144.0,
            scale: 1.5,
            transform,
            vrr: vrr.into(),
        }
    }

    fn with_output(name: &str, cfg: OutputCfg) -> Gen {
        Gen {
            outputs: BTreeMap::from([(name.to_string(), cfg)]),
            ..Gen::default()
        }
    }

    fn borders() -> Gen {
        Gen {
            borders: Some(Borders {
                active: "#aabbcc".into(),
                inactive: "#112233".into(),
                text: "#ffffff".into(),
            }),
            ..Gen::default()
        }
    }

    #[test]
    fn niri_output_block() {
        let text = body(
            &with_output("DP-1", output(90, "juego")),
            &Ctx::default(),
            &[],
        );
        assert!(
            text.contains("output \"DP-1\" {\n    mode \"2560x1440@144.000\"\n    scale 1.5\n    transform \"90\"\n    variable-refresh-rate on-demand=true\n}\n"),
            "{text}"
        );
    }

    #[test]
    fn niri_output_transform_and_vrr_variants() {
        for (degrees, name) in [(0, "normal"), (180, "180"), (270, "270")] {
            let text = body(
                &with_output("DP-1", output(degrees, "no")),
                &Ctx::default(),
                &[],
            );
            assert!(
                text.contains(&format!("    transform \"{name}\"\n}}\n")),
                "{text}"
            );
            assert!(!text.contains("variable-refresh-rate"), "{text}");
        }
        let always = body(&with_output("DP-1", output(0, "si")), &Ctx::default(), &[]);
        assert!(
            always.contains("    variable-refresh-rate\n}\n"),
            "{always}"
        );
    }

    #[test]
    fn niri_output_name_cannot_break_the_string() {
        let text = body(
            &with_output("a\"b\\c\nd", output(0, "no")),
            &Ctx::default(),
            &[],
        );
        assert!(text.contains("output \"a\\\"b\\\\cd\" {\n"), "{text}");
    }

    #[test]
    fn niri_single_layout_block() {
        let plain = body(&Gen::default(), &Ctx::default(), &[]);
        let colored = body(&borders(), &Ctx::default(), &[]);
        for text in [&plain, &colored] {
            assert_eq!(text.matches("layout {").count(), 1, "{text}");
            assert_eq!(text.matches("\nlayout {").count(), 1, "{text}");
            assert!(text.contains("    gaps 16\n"), "{text}");
            assert!(text.contains("        width 4\n"), "{text}");
        }
        assert!(
            plain
                .contains("        active-color \"#7fc8ff\"\n        inactive-color \"#505050\"\n"),
            "{plain}"
        );
        assert!(
            colored
                .contains("        active-color \"#aabbcc\"\n        inactive-color \"#112233\"\n"),
            "{colored}"
        );
    }

    #[test]
    fn niri_single_input_block_with_keyboard_and_touchpad() {
        let ctx = Ctx {
            layout: "us,es".into(),
            ..Ctx::default()
        };
        let old = body(&Gen::default(), &ctx, &[]);
        assert!(
            old.contains("input {\n    keyboard {\n        xkb {\n            layout \"us,es\"\n            options \"grp:alt_shift_toggle\"\n        }\n    }\n    touchpad {\n        tap\n        natural-scroll\n    }\n}\n"),
            "{old}"
        );
        assert_eq!(old.matches("input {").count(), 1, "{old}");
        // `numlock` solo se escribe en las versiones nuevas (las que incluyen).
        assert!(!old.contains("numlock"), "{old}");
        let new = body(
            &Gen::default(),
            &Ctx {
                include: true,
                ..ctx
            },
            &[],
        );
        assert!(
            new.contains("        }\n        numlock\n    }\n    touchpad {\n"),
            "{new}"
        );
    }

    /// Desde la 25.11 Niri trae su propio Alt + Tab (y Mod + Tab, Alt + `…), que se pisaría
    /// con el de Smooty: se apaga. Las versiones viejas no conocen la sección.
    #[test]
    fn niri_recent_windows_off_only_when_known() {
        let old = body(&Gen::default(), &Ctx::default(), &[]);
        assert!(!old.contains("recent-windows"), "{old}");
        let ctx = Ctx {
            include: true,
            ..Ctx::default()
        };
        let new = body(&Gen::default(), &ctx, &["Alt+Tab { spawn \"x\"; }".into()]);
        assert!(
            new.contains("\nrecent-windows {\n    off\n}\n\nbinds {\n"),
            "{new}"
        );
    }

    #[test]
    fn niri_binds_block_wraps_lines() {
        let lines = [
            "Super+Q { close-window; }".to_string(),
            "Super+F { fullscreen-window; }".to_string(),
        ];
        let text = body(&Gen::default(), &Ctx::default(), &lines);
        assert!(
            text.contains(
                "\nbinds {\n    Super+Q { close-window; }\n    Super+F { fullscreen-window; }\n}\n"
            ),
            "{text}"
        );
    }

    #[test]
    fn niri_include_or_inline() {
        let ctx = Ctx {
            include: true,
            personal: "/home/a/.config/niri/personal.kdl".into(),
            personal_text: "screenshot-path null".into(),
            ..Ctx::default()
        };
        let included = body(&Gen::default(), &ctx, &[]);
        assert!(
            included.ends_with("\ninclude \"personal.kdl\"\n"),
            "{included}"
        );
        assert!(!included.contains("screenshot-path"), "{included}");
        let inline = body(
            &Gen::default(),
            &Ctx {
                include: false,
                ..ctx
            },
            &[],
        );
        assert!(inline.ends_with("}\n\nscreenshot-path null\n"), "{inline}");
        assert!(!inline.contains("include"), "{inline}");
    }

    fn no_csd_count(text: &str) -> usize {
        let nodes = crate::config::write::top_level_nodes(text);
        nodes.iter().filter(|node| *node == "prefer-no-csd").count()
    }

    /// Las ventanas, sin la barra de título que dibujan ellas (cerrar, minimizar…).
    #[test]
    fn niri_windows_without_title_bars() {
        for include in [false, true] {
            let ctx = Ctx {
                include,
                ..Ctx::default()
            };
            let text = body(&Gen::default(), &ctx, &[]);
            assert!(text.contains("\nprefer-no-csd\n"), "{text}");
            assert_eq!(no_csd_count(&text), 1, "{text}");
        }
    }

    /// Sin `include`, si el personal (que va pegado al final) ya lo dice, no se repite:
    /// Niri anterior a la 25.11 rechaza el archivo con un nodo repetido.
    #[test]
    fn niri_no_csd_not_repeated_with_the_personal() {
        let ctx = Ctx {
            personal_text: "// mío\nprefer-no-csd\n".into(),
            ..Ctx::default()
        };
        let text = body(&Gen::default(), &ctx, &[]);
        assert_eq!(no_csd_count(&text), 1, "{text}");
        assert!(text.ends_with("\nprefer-no-csd\n"), "{text}");
        assert!(
            crate::config::write::repeated_sections(&text, &ctx.personal_text).is_empty(),
            "{text}"
        );
        // En un comentario o dentro de un bloque no cuenta.
        let ctx = Ctx {
            personal_text: "// prefer-no-csd\nwindow-rule {\n    prefer-no-csd\n}\n".into(),
            ..Ctx::default()
        };
        let text = body(&Gen::default(), &ctx, &[]);
        assert_eq!(no_csd_count(&text), 1, "{text}");
    }

    #[test]
    fn niri_parts_in_order_without_blur() {
        let settings = Gen {
            blur: true,
            ..with_output("DP-1", output(0, "no"))
        };
        let text = body(&settings, &Ctx::default(), &[]);
        let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("falta {s}: {text}"));
        let order = [
            at("spawn-at-startup \"qs\" \"-c\" \"smooty\"\n"),
            at("output \"DP-1\""),
            at("input {"),
            at("window-rule {"),
            at("layout {\n    gaps"),
            at("binds {"),
        ];
        assert!(order.is_sorted(), "{order:?} {text}");
        assert!(!text.contains("blur"), "{text}");
    }
}
