//! Configuración generada de Mango.

use super::{Ctx, Gen, OutputCfg, keyboard};
use crate::compositor::Kind;

const BASE: &str = include_str!("base/mango.conf");

/// El desenfoque, también detrás de la barra.
const BLUR: &str = "blur=1\nblur_layer=1\nlayerrule=noblur:0,layer_name:smooty-barra";

/// Todo lo que va después de la marca: arranque, monitores, teclado, base, bordes,
/// desenfoque, atajos y personal. Mango no puede capturar atajos. Cuando una clave se
/// repite gana la última: lo que sigue a la base pisa sus valores.
pub fn body(settings: &Gen, ctx: &Ctx, binds: &[String]) -> String {
    let mut parts = vec!["exec_once=qs -c smooty".to_string()];
    let mut monitors: Vec<String> = settings
        .outputs
        .iter()
        .map(|(name, cfg)| monitor(name, cfg))
        .collect();
    // La sincronía adaptable no va por monitor: alcanza con que uno la pida.
    if settings
        .outputs
        .values()
        .any(|o| o.vrr == "si" || o.vrr == "juego")
    {
        monitors.push("adaptive_sync=1".into());
    }
    parts.push(monitors.join("\n"));
    parts.push(keyboard(Kind::Mango, &ctx.layout));
    parts.push(BASE.trim_end().to_string());
    if let Some(b) = &settings.borders {
        parts.push(format!(
            "focuscolor={}\nbordercolor={}",
            color(&b.active),
            color(&b.inactive)
        ));
    }
    if settings.blur {
        parts.push(BLUR.into());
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

/// `monitorrule=nombre,mfact,nmaster,layout,giro,escala,x,y,ancho,alto,hz`.
fn monitor(name: &str, cfg: &OutputCfg) -> String {
    let name: String = name
        .chars()
        .filter(|c| !c.is_control() && *c != ',')
        .collect();
    format!(
        "monitorrule={name},0.55,1,tile,{},{},0,0,{},{},{}",
        cfg.transform / 90 % 4,
        number(cfg.scale),
        cfg.width,
        cfg.height,
        number(cfg.hz),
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
        assert!(
            text.contains("\nmonitorrule=DP-1,0.55,1,tile,1,1.5,0,0,2560,1440,144\n"),
            "{text}"
        );
        // Van después de los de fábrica: el último gana.
        let last = |key: &str| text.lines().rfind(|l| l.starts_with(key)).unwrap();
        assert_eq!(last("focuscolor="), "focuscolor=0xaabbccff");
        assert_eq!(last("bordercolor="), "bordercolor=0x112233ff");
    }

    #[test]
    fn mango_without_borders_keeps_factory_colors() {
        let text = body(&Gen::default(), &Ctx::default(), &[]);
        assert_eq!(text.matches("focuscolor=").count(), 1, "{text}");
        assert!(text.contains("\nfocuscolor=0xc9b890ff\n"), "{text}");
        assert!(text.contains("\nbordercolor=0x444444ff\n"), "{text}");
    }

    #[test]
    fn mango_rotations_and_name_cleanup() {
        for (degrees, t) in [(0, 0), (180, 2), (270, 3)] {
            let settings = with_outputs([("D,P\n-1", output(degrees, "no"))]);
            let text = body(&settings, &Ctx::default(), &[]);
            assert!(
                text.contains(&format!(
                    "\nmonitorrule=DP-1,0.55,1,tile,{t},1.5,0,0,2560,1440,144\n"
                )),
                "{text}"
            );
        }
    }

    #[test]
    fn mango_blur_lines_only_with_blur() {
        let lines = [
            "blur=1",
            "blur_layer=1",
            "layerrule=noblur:0,layer_name:smooty-barra",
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
    fn mango_vrr_global() {
        for vrr in ["si", "juego"] {
            let settings = with_outputs([("DP-1", output(0, "no")), ("DP-2", output(0, vrr))]);
            let text = body(&settings, &Ctx::default(), &[]);
            assert_eq!(text.matches("adaptive_sync=1\n").count(), 1, "{text}");
        }
        let off = body(
            &with_outputs([("DP-1", output(0, "no"))]),
            &Ctx::default(),
            &[],
        );
        assert!(!off.contains("adaptive_sync"), "{off}");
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
            at("monitorrule="),
            at("xkb_rules_layout=us,es\nxkb_rules_options=grp:alt_shift_toggle\n"),
            at("gappih=5\n"),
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
