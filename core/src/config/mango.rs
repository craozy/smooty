//! Configuración generada de Mango, con la sintaxis de la 0.19.

use super::{Ctx, Gen, OutputCfg, TERMINAL_SIZE, keyboard};
use crate::compositor::Kind;

const BASE: &str = include_str!("base/mango.conf");

/// El desenfoque, también detrás de la barra.
const BLUR: &str = "blur=1\nblur_layer=1\nlayer_rule=no_blur:0,layer_name:smooty-barra";

/// Todo lo que va después de la marca: arranque, monitores, teclado, base, bordes,
/// desenfoque, atajos y personal. Mango no puede capturar atajos. Cuando una clave se
/// repite gana la última: lo que sigue a la base pisa sus valores.
pub fn body(settings: &Gen, ctx: &Ctx, binds: &[String]) -> String {
    let mut parts = vec!["exec_once=qs -c smooty".to_string()];
    let monitors: Vec<String> = settings
        .outputs
        .iter()
        .map(|(name, cfg)| monitor(name, cfg))
        .collect();
    parts.push(monitors.join("\n"));
    parts.push(keyboard(Kind::Mango, &ctx.layout));
    parts.push(BASE.trim_end().to_string());
    if let Some(b) = &settings.borders {
        parts.push(format!(
            "focus_color={}\nborder_color={}",
            color(&b.active),
            color(&b.inactive)
        ));
    }
    parts.extend(settings.cursor_line(Kind::Mango));
    if settings.blur {
        parts.push(BLUR.into());
    }
    if let Some(id) = settings.apps.terminal_regex() {
        // Mango centra solo las ventanas flotantes.
        let (w, h) = TERMINAL_SIZE;
        parts.push(format!(
            "window_rule=is_floating:1,width:{w},height:{h},app_id:{id}"
        ));
    }
    parts.push(binds.join("\n"));
    parts.push(if ctx.include {
        format!("source={}", ctx.personal.display())
    } else {
        ctx.personal_text.trim_end().to_string()
    });
    parts.retain(|part| !part.is_empty());
    parts.join("\n\n") + "\n"
}

/// `#rrggbb` como lo escribe Mango: `0xrrggbbff`.
fn color(hex: &str) -> String {
    format!("0x{}ff", hex.trim_start_matches('#'))
}

/// Un número con hasta 3 decimales, sin ceros de más.
fn number(x: f64) -> String {
    format!("{x:.3}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

/// El nombre como expresión regular que solo vale para ese monitor (`DP-1` sin anclar
/// también agarraría `eDP-1`). Sin comas ni controles: cortarían la regla.
fn exact(name: &str) -> String {
    let mut pattern = String::from("^");
    for c in name.chars().filter(|c| !c.is_control() && *c != ',') {
        if c.is_ascii_punctuation() && !matches!(c, '-' | '_') {
            pattern.push('\\');
        }
        pattern.push(c);
    }
    pattern + "$"
}

/// La regla de un monitor. Sin `x` ni `y`: la posición no se guarda y Mango los acomoda.
fn monitor(name: &str, cfg: &OutputCfg) -> String {
    format!(
        "monitor_rule=name:{},width:{},height:{},refresh:{},scale:{},rr:{},vrr:{}",
        exact(name),
        cfg.width,
        cfg.height,
        number(cfg.hz),
        number(cfg.scale),
        cfg.transform / 90 % 4,
        u8::from(cfg.vrr == "si" || cfg.vrr == "juego"),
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

    fn with_outputs<const N: usize>(outputs: [(&str, OutputCfg); N]) -> Gen {
        Gen {
            outputs: outputs
                .into_iter()
                .map(|(n, c)| (n.to_string(), c))
                .collect::<BTreeMap<_, _>>(),
            ..Gen::default()
        }
    }

    fn rule(name: &str, rr: u8, vrr: u8) -> String {
        format!(
            "monitor_rule=name:{name},width:2560,height:1440,refresh:144,scale:1.5,rr:{rr},vrr:{vrr}"
        )
    }

    #[test]
    fn mango_monitor_rule_and_colors() {
        let settings = Gen {
            borders: Some(Borders {
                active: "#aabbcc".into(),
                inactive: "#112233".into(),
                text: "#ffffff".into(),
            }),
            ..with_outputs([("DP-1", output(90, "no"))])
        };
        let text = body(&settings, &Ctx::default(), &[]);
        assert!(text.lines().any(|l| l == rule("^DP-1$", 1, 0)), "{text}");
        // Van después de los de fábrica: el último gana.
        let last = |key: &str| text.lines().rfind(|l| l.starts_with(key)).unwrap();
        assert_eq!(last("focus_color="), "focus_color=0xaabbccff");
        assert_eq!(last("border_color="), "border_color=0x112233ff");
    }

    #[test]
    fn mango_without_borders_keeps_factory_colors() {
        let text = body(&Gen::default(), &Ctx::default(), &[]);
        assert_eq!(text.matches("focus_color=").count(), 1, "{text}");
        assert!(text.contains("\nfocus_color=0xc9b890ff\n"), "{text}");
        assert!(text.contains("\nborder_color=0x444444ff\n"), "{text}");
    }

    #[test]
    fn mango_monitors_are_placed_by_mango() {
        // Sin `x` ni `y`, Mango los pone uno al lado del otro.
        let settings = with_outputs([("DP-1", output(0, "no")), ("HDMI-A-1", output(0, "no"))]);
        let text = body(&settings, &Ctx::default(), &[]);
        assert_eq!(text.matches("monitor_rule=").count(), 2, "{text}");
        for line in text.lines().filter(|l| l.starts_with("monitor_rule=")) {
            assert!(!line.contains(",x:") && !line.contains(",y:"), "{line}");
        }
    }

    #[test]
    fn mango_rotations_and_name_cleanup() {
        // El nombre es una expresión regular: va anclado y escapado.
        for (degrees, rr) in [(0, 0), (180, 2), (270, 3)] {
            let settings = with_outputs([("D,P\n-1.(a)", output(degrees, "no"))]);
            let text = body(&settings, &Ctx::default(), &[]);
            assert!(
                text.lines().any(|l| l == rule(r"^DP-1\.\(a\)$", rr, 0)),
                "{text}"
            );
        }
    }

    #[test]
    fn mango_blur_lines_only_with_blur() {
        let lines = [
            "blur=1",
            "blur_layer=1",
            "layer_rule=no_blur:0,layer_name:smooty-barra",
        ];
        let off = body(&Gen::default(), &Ctx::default(), &[]);
        let on = body(
            &Gen {
                blur: true,
                ..Gen::default()
            },
            &Ctx::default(),
            &[],
        );
        for line in lines {
            assert!(!off.lines().any(|l| l == line), "{off}");
            assert!(on.lines().any(|l| l == line), "{on}");
        }
        assert!(on.rfind("blur=0") < on.rfind("blur=1"), "{on}");
    }

    #[test]
    fn mango_vrr_per_monitor() {
        for vrr in ["si", "juego"] {
            let settings = with_outputs([("DP-1", output(0, "no")), ("DP-2", output(0, vrr))]);
            let text = body(&settings, &Ctx::default(), &[]);
            assert!(text.lines().any(|l| l == rule("^DP-1$", 0, 0)), "{text}");
            assert!(text.lines().any(|l| l == rule("^DP-2$", 0, 1)), "{text}");
            assert!(!text.contains("adaptive_sync"), "{text}");
        }
    }

    #[test]
    fn mango_parts_keyboard_binds_and_personal() {
        let ctx = Ctx {
            layout: "us,es".into(),
            include: true,
            personal: "/home/a/.config/mango/personal.conf".into(),
            personal_text: "bind=SUPER,x,killclient".into(),
            ..Ctx::default()
        };
        let lines = ["bind=SUPER,q,killclient".to_string()];
        let text = body(&with_outputs([("DP-1", output(0, "no"))]), &ctx, &lines);
        let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("falta {s}: {text}"));
        let order = [
            at("exec_once=qs -c smooty\n"),
            at("monitor_rule="),
            at("xkb_rules_layout=us,es\nxkb_rules_options=grp:alt_shift_toggle\n"),
            at("gap_inner_horizontal=5\n"),
            at("bind=SUPER,q,killclient\n"),
            at("source=/home/a/.config/mango/personal.conf\n"),
        ];
        assert!(order.is_sorted(), "{order:?} {text}");
        assert!(!text.contains("bind=SUPER,x"), "{text}");
        let inline = body(
            &Gen::default(),
            &Ctx {
                include: false,
                ..ctx
            },
            &[],
        );
        assert!(inline.ends_with("\nbind=SUPER,x,killclient\n"), "{inline}");
        assert!(!inline.contains("source="), "{inline}");
    }
}
