//! Configuración generada de Hyprland.

use super::{Ctx, Gen, OutputCfg, TERMINAL_SIZE, keyboard};
use crate::compositor::Kind;

/// Lo propio de Smooty: huecos, bordes, animaciones, diseño de ventanas y mouse.
const BASE: &str = include_str!("base/hyprland.conf");

/// Submapa sin atajos en uso, para capturar combinaciones. Hyprland no deja entrar a
/// un submapa vacío: lleva una tecla que los teclados no tienen. Lo cierra el núcleo.
const CAPTURE: &str =
    "submap = smooty-captura\nbind = , XF86Launch9, submap, reset\nsubmap = reset";

/// Todo lo que va después de la marca: arranque, monitores, teclado, base, bordes,
/// desenfoque, atajos, captura y personal.
pub fn body(settings: &Gen, ctx: &Ctx, binds: &[String]) -> String {
    let mut monitors: Vec<String> = settings
        .outputs
        .iter()
        .map(|(name, out)| monitor(name, out))
        .collect();
    monitors.push("monitor = , preferred, auto, 1".into());

    let mut parts = vec![
        "exec-once = qs -c smooty".to_string(),
        monitors.join("\n"),
        keyboard(Kind::Hyprland, &ctx.layout),
        BASE.trim_end().to_string(),
    ];
    if let Some(borders) = &settings.borders {
        parts.push(format!(
            "general {{\n    col.active_border = {}\n    col.inactive_border = {}\n}}",
            rgb(&borders.active),
            rgb(&borders.inactive)
        ));
    }
    if settings.blur {
        let rule = if ctx.new_rules {
            "layerrule = blur on, ignore_alpha 0.2, match:namespace smooty-barra"
        } else {
            "layerrule = blur, smooty-barra\nlayerrule = ignorealpha 0.2, smooty-barra"
        };
        parts.push(rule.into());
    }
    if let Some(id) = settings.apps.terminal_regex() {
        let (w, h) = TERMINAL_SIZE;
        // Sin `maximize`: kitty recuerda si estaba maximizada (como en mosaico) y lo pide.
        parts.push(if ctx.new_rules {
            format!("windowrule = match:class {id}, float on, size {w} {h}, center on, suppress_event maximize")
        } else {
            [
                "float",
                &format!("size {w} {h}"),
                "center",
                "suppressevent maximize",
            ]
                .map(|rule| format!("windowrulev2 = {rule}, class:{id}"))
                .join("\n")
        });
    }
    if !binds.is_empty() {
        parts.push(binds.join("\n"));
    }
    parts.push(CAPTURE.into());
    if ctx.include {
        parts.push(format!("source = {}", ctx.personal.display()));
    } else if !ctx.personal_text.trim().is_empty() {
        parts.push(ctx.personal_text.trim_end().into());
    }
    parts.join("\n\n") + "\n"
}

fn monitor(name: &str, out: &OutputCfg) -> String {
    let vrr = match out.vrr.as_str() {
        "si" => 1,
        "juego" => 2,
        _ => 0,
    };
    format!(
        "monitor = {name}, {}x{}@{}, auto, {}, transform, {}, vrr, {vrr}",
        out.width,
        out.height,
        number(out.hz),
        number(out.scale),
        out.transform / 90
    )
}

/// `#rrggbb` como lo escribe Hyprland.
fn rgb(color: &str) -> String {
    format!("rgb({})", color.trim_start_matches('#'))
}

/// Hasta 3 decimales, sin ceros al final: `144`, `143.998`, `1.25`.
pub(super) fn number(value: f64) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Borders, OutputCfg};

    fn output() -> OutputCfg {
        OutputCfg {
            width: 2560,
            height: 1440,
            hz: 144.0,
            scale: 1.5,
            transform: 90,
            vrr: "juego".into(),
        }
    }

    fn full() -> (Gen, Ctx) {
        let mut settings = Gen {
            blur: true,
            borders: Some(Borders {
                active: "#aabbcc".into(),
                inactive: "#112233".into(),
                text: "#445566".into(),
            }),
            ..Gen::default()
        };
        settings.outputs.insert("DP-1".into(), output());
        let ctx = Ctx {
            include: true,
            personal: "/home/ana/.config/hypr/personal.conf".into(),
            layout: "latam".into(),
            new_rules: true,
            ..Ctx::default()
        };
        (settings, ctx)
    }

    /// Cada parte está, y después de la anterior.
    fn assert_in_order(text: &str, parts: &[&str]) {
        let mut from = 0;
        for part in parts {
            let at = text[from..]
                .find(part)
                .unwrap_or_else(|| panic!("falta o está fuera de orden: {part}\n{text}"));
            from += at + part.len();
        }
    }

    #[test]
    fn hyprland_full_order() {
        let (settings, ctx) = full();
        let text = body(&settings, &ctx, &["bind = SUPER, Q, killactive,".into()]);
        assert_in_order(
            &text,
            &[
                "exec-once = qs -c smooty\n",
                "monitor = DP-1, ",
                "monitor = , preferred, auto, 1\n",
                "input {\n    kb_layout = latam\n}\n",
                BASE.trim_end(),
                "general {\n    col.active_border = rgb(aabbcc)\n    col.inactive_border = rgb(112233)\n}\n",
                "layerrule = ",
                "bind = SUPER, Q, killactive,\n",
                "submap = smooty-captura\nbind = , XF86Launch9, submap, reset\nsubmap = reset\n",
                "source = /home/ana/.config/hypr/personal.conf\n",
            ],
        );
    }

    #[test]
    fn hyprland_monitor_line() {
        let (settings, ctx) = full();
        let text = body(&settings, &ctx, &[]);
        assert!(
            text.contains("\nmonitor = DP-1, 2560x1440@144, auto, 1.5, transform, 1, vrr, 2\n"),
            "{text}"
        );
    }

    #[test]
    fn hyprland_transform_and_vrr_codes() {
        for (transform, vrr, end) in [
            (0, "no", "transform, 0, vrr, 0"),
            (180, "si", "transform, 2, vrr, 1"),
            (270, "juego", "transform, 3, vrr, 2"),
        ] {
            let mut out = output();
            out.transform = transform;
            out.vrr = vrr.into();
            let line = monitor("DP-1", &out);
            assert!(line.ends_with(end), "{line}");
        }
    }

    #[test]
    fn hyprland_blur_by_version() {
        let (mut settings, mut ctx) = full();
        let new = body(&settings, &ctx, &[]);
        assert!(
            new.contains("\nlayerrule = blur on, ignore_alpha 0.2, match:namespace smooty-barra\n"),
            "{new}"
        );
        assert_eq!(new.matches("layerrule").count(), 1, "{new}");

        ctx.new_rules = false;
        let old = body(&settings, &ctx, &[]);
        assert!(
            old.contains(
                "\nlayerrule = blur, smooty-barra\nlayerrule = ignorealpha 0.2, smooty-barra\n"
            ),
            "{old}"
        );
        assert_eq!(old.matches("layerrule").count(), 2, "{old}");

        settings.blur = false;
        let off = body(&settings, &ctx, &[]);
        assert_eq!(off.matches("layerrule").count(), 0, "{off}");
    }

    #[test]
    fn hyprland_two_layouts_add_toggle() {
        let (settings, mut ctx) = full();
        ctx.layout = "us,es".into();
        let text = body(&settings, &ctx, &[]);
        assert!(
            text.contains("    kb_layout = us,es\n    kb_options = grp:alt_shift_toggle\n"),
            "{text}"
        );
    }

    #[test]
    fn without_borders_there_is_no_color() {
        let text = body(&Gen::default(), &Ctx::default(), &[]);
        // Quedan los de fábrica de la base (`rgba`), sin pisarlos.
        assert_eq!(text.matches("col.active_border").count(), 1, "{text}");
        assert_eq!(text.matches("rgb(").count(), 0, "{text}");
    }

    #[test]
    fn inline_personal_without_include() {
        let (settings, mut ctx) = full();
        ctx.include = false;
        ctx.personal_text = "bindsym Mod4+x kill".into();
        let text = body(&settings, &ctx, &[]);
        assert!(text.ends_with("\nbindsym Mod4+x kill\n"), "{text}");
        assert_eq!(text.matches("source =").count(), 0, "{text}");
    }

    #[test]
    fn hz_and_scale_format() {
        let mut out = output();
        out.hz = 143.998;
        out.scale = 1.25;
        assert_eq!(
            monitor("DP-1", &out),
            "monitor = DP-1, 2560x1440@143.998, auto, 1.25, transform, 1, vrr, 2"
        );
        assert_eq!(number(60.0), "60");
        assert_eq!(number(59.9999), "60");
        assert_eq!(number(100.0), "100");
    }

    #[test]
    fn base_has_no_keyboard_binds_nor_startup() {
        for line in BASE.lines().map(str::trim) {
            assert!(!line.starts_with("exec"), "{line}");
            assert!(!line.starts_with("monitor"), "{line}");
            assert!(!line.starts_with("kb_"), "{line}");
            assert!(
                !line.starts_with("bind") || line.contains("mouse:"),
                "{line}"
            );
        }
        assert!(BASE.contains("bindm = SUPER, mouse:272, movewindow"));
        assert!(BASE.contains("bindm = SUPER, mouse:273, resizewindow"));
    }
}
