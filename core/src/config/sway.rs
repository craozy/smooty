//! Configuración generada de Sway.

use super::hyprland::number;
use super::{Ctx, Gen, OutputCfg, TERMINAL_SIZE, keyboard};
use crate::compositor::Kind;

/// Lo propio de Smooty: huecos, bordes y mouse.
const BASE: &str = include_str!("base/sway.conf");

/// Modo sin atajos en uso, para capturar combinaciones. Sway no crea un modo vacío:
/// lleva una tecla que los teclados no tienen. Lo cierra el núcleo.
const CAPTURE: &str = "mode \"smooty-captura\" {\n    bindsym XF86Launch9 mode \"default\"\n}";

/// Todo lo que va después de la marca: arranque, monitores, teclado, base, bordes,
/// atajos, captura y personal. Sway no desenfoca.
pub fn body(settings: &Gen, ctx: &Ctx, binds: &[String]) -> String {
    let mut parts = vec!["exec qs -c smooty".to_string()];
    if !settings.outputs.is_empty() {
        let outputs: Vec<String> = settings
            .outputs
            .iter()
            .map(|(name, out)| monitor(name, out))
            .collect();
        parts.push(outputs.join("\n"));
    }
    parts.push(keyboard(Kind::Sway, &ctx.layout));
    parts.push(BASE.trim_end().into());
    if let Some(borders) = &settings.borders {
        // Borde, fondo del título, texto, indicador y borde de la ventana hija.
        let client = |class: &str, color: &str| {
            let text = &borders.text;
            format!("client.{class} {color} {color} {text} {color} {color}")
        };
        parts.push(format!(
            "{}\n{}",
            client("focused", &borders.active),
            client("unfocused", &borders.inactive)
        ));
    }
    parts.extend(settings.cursor_line(Kind::Sway));
    if let Some(id) = settings.apps.terminal_regex() {
        let (w, h) = TERMINAL_SIZE;
        parts.push(format!(
            "for_window [app_id=\"{id}\"] floating enable, resize set width {w} px height {h} px, move position center"
        ));
    }
    if !binds.is_empty() {
        parts.push(binds.join("\n"));
    }
    parts.push(CAPTURE.into());
    if ctx.include {
        parts.push(format!("include {}", ctx.personal.display()));
    } else if !ctx.personal_text.trim().is_empty() {
        parts.push(ctx.personal_text.trim_end().into());
    }
    parts.join("\n\n") + "\n"
}

fn monitor(name: &str, out: &OutputCfg) -> String {
    let sync = match out.vrr.as_str() {
        "si" | "juego" => "on",
        _ => "off",
    };
    format!(
        "output {name} mode {}x{}@{}Hz scale {} transform {} adaptive_sync {sync}",
        out.width,
        out.height,
        number(out.hz),
        number(out.scale),
        out.transform
    )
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

    #[test]
    fn sway_output_and_borders() {
        let mut settings = Gen {
            borders: Some(Borders {
                active: "#aabbcc".into(),
                inactive: "#445566".into(),
                text: "#112233".into(),
            }),
            ..Gen::default()
        };
        settings.outputs.insert("DP-1".into(), output());
        let text = body(&settings, &Ctx::default(), &[]);
        assert!(
            text.contains(
                "\noutput DP-1 mode 2560x1440@144Hz scale 1.5 transform 90 adaptive_sync on\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("\nclient.focused #aabbcc #aabbcc #112233 #aabbcc #aabbcc\n"),
            "{text}"
        );
        assert!(
            text.contains("\nclient.unfocused #445566 #445566 #112233 #445566 #445566\n"),
            "{text}"
        );
    }

    #[test]
    fn sway_adaptive_sync_and_numbers() {
        let mut out = output();
        out.hz = 143.998;
        out.scale = 1.25;
        out.transform = 0;
        out.vrr = "no".into();
        assert_eq!(
            monitor("DP-1", &out),
            "output DP-1 mode 2560x1440@143.998Hz scale 1.25 transform 0 adaptive_sync off"
        );
        out.vrr = "si".into();
        assert!(monitor("DP-1", &out).ends_with("adaptive_sync on"));
    }

    #[test]
    fn sway_full_order_and_no_blur() {
        let settings = Gen {
            blur: true,
            ..Gen::default()
        };
        let ctx = Ctx {
            include: true,
            personal: "/home/ana/.config/sway/personal.conf".into(),
            layout: "us,es".into(),
            new_rules: true,
            ..Ctx::default()
        };
        let text = body(&settings, &ctx, &["bindsym Mod4+q kill".into()]);
        let parts = [
            "exec qs -c smooty\n",
            "input type:keyboard {\n    xkb_layout us,es\n    xkb_options grp:alt_shift_toggle\n}\n",
            BASE.trim_end(),
            "bindsym Mod4+q kill\n",
            "mode \"smooty-captura\" {\n    bindsym XF86Launch9 mode \"default\"\n}\n",
            "include /home/ana/.config/sway/personal.conf\n",
        ];
        let mut from = 0;
        for part in parts {
            let at = text[from..]
                .find(part)
                .unwrap_or_else(|| panic!("falta o está fuera de orden: {part}\n{text}"));
            from += at + part.len();
        }
        assert_eq!(text.matches("blur").count(), 0, "{text}");
        assert_eq!(text.matches("client.").count(), 0, "{text}");
    }

    #[test]
    fn inline_personal_without_include() {
        let ctx = Ctx {
            include: false,
            personal: "/home/ana/.config/smooty/personal/sway".into(),
            personal_text: "bindsym Mod4+x kill\n".into(),
            ..Ctx::default()
        };
        let text = body(&Gen::default(), &ctx, &[]);
        assert!(text.ends_with("\nbindsym Mod4+x kill\n"), "{text}");
        assert!(!text.contains("include /home"), "{text}");
    }

    #[test]
    fn base_has_no_keyboard_binds_nor_startup() {
        for line in BASE.lines().map(str::trim) {
            assert!(!line.starts_with("exec"), "{line}");
            assert!(!line.starts_with("bind"), "{line}");
            assert!(!line.starts_with("output"), "{line}");
        }
        assert!(BASE.contains("floating_modifier Mod4 normal"));
    }
}
