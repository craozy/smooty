//! Configuración generada de Hyprland en Lua (Hyprland ≥ 0.57 ya no lee
//! `hyprland.conf`). Las mismas partes que [`super::hyprland`], con la API `hl` de
//! Hyprland 0.57.2 (`src/config/lua/bindings/`).

use super::hyprland::number;
use super::{Ctx, Gen, OutputCfg, TERMINAL_SIZE, keyboard_lua};

/// Lo propio de Smooty: huecos, bordes, animaciones, diseño de ventanas y mouse.
const BASE: &str = include_str!("base/hyprland.lua");

/// Submapa sin atajos en uso, para capturar combinaciones. Hyprland no deja entrar a
/// un submapa sin atajos (`setSubmap`, `src/config/shared/actions/ConfigActions.cpp`):
/// lleva una tecla que los teclados no tienen. Lo cierra el núcleo.
const CAPTURE: &str = "hl.define_submap(\"smooty-captura\", function()
    hl.bind(\"XF86Launch9\", hl.dsp.submap(\"reset\"))
end)";

/// Todo lo que va después de la marca: arranque, monitores, teclado, base, bordes,
/// desenfoque, atajos, captura y personal.
pub fn body(settings: &Gen, ctx: &Ctx, binds: &[String]) -> String {
    let mut monitors: Vec<String> = settings
        .outputs
        .iter()
        .map(|(name, out)| monitor(name, out))
        .collect();
    monitors.push(
        "hl.monitor({ output = \"\", mode = \"preferred\", position = \"auto\", scale = 1 })"
            .into(),
    );

    // Como `exec-once`: el evento llega una vez, al arrancar, no en cada recarga.
    let mut parts = vec![
        "hl.on(\"hyprland.start\", function()\n    hl.exec_cmd(\"qs -c smooty\")\nend)".to_string(),
        monitors.join("\n"),
        keyboard_lua(&ctx.layout),
        BASE.trim_end().to_string(),
    ];
    if let Some(borders) = &settings.borders {
        parts.push(format!(
            "hl.config({{\n    general = {{\n        col = {{\n            active_border = {},\n            inactive_border = {},\n        }},\n    }},\n}})",
            rgb(&borders.active),
            rgb(&borders.inactive)
        ));
    }
    if settings.blur {
        parts.push(
            "hl.layer_rule({ name = \"smooty-barra\", match = { namespace = \"smooty-barra\" }, blur = true, ignore_alpha = 0.2 })"
                .into(),
        );
    }
    if let Some(id) = settings.apps.terminal_regex() {
        let (w, h) = TERMINAL_SIZE;
        // Sin `maximize`: kitty recuerda si estaba maximizada (como en mosaico) y lo pide.
        parts.push(format!(
            "hl.window_rule({{ name = \"smooty-terminal\", match = {{ class = {} }}, float = true, size = \"{w} {h}\", center = true, suppress_event = \"maximize\" }})",
            string(&id)
        ));
    }
    if !binds.is_empty() {
        parts.push(binds.join("\n"));
    }
    parts.push(CAPTURE.into());
    if ctx.include {
        parts.push(format!(
            "require({})",
            string(&ctx.personal.to_string_lossy())
        ));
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
        "hl.monitor({{ output = {}, mode = \"{}x{}@{}\", position = \"auto\", scale = {}, transform = {}, vrr = {vrr} }})",
        string(name),
        out.width,
        out.height,
        number(out.hz),
        number(out.scale),
        out.transform / 90
    )
}

/// `#rrggbb` como lo lee Hyprland, en una cadena de Lua.
fn rgb(color: &str) -> String {
    string(&format!("rgb({})", color.trim_start_matches('#')))
}

/// `text` como cadena de Lua entre comillas: con `\\`, `\"` y los caracteres de control
/// como `\u{…}`, nada la corta ni la saca de las comillas.
pub fn string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c if c.is_control() => out.push_str(&format!("\\u{{{:X}}}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_escapes_what_would_break_it() {
        assert_eq!(string("qs -c smooty"), "\"qs -c smooty\"");
        assert_eq!(string(r#"a"b\c"#), r#""a\"b\\c""#);
        assert_eq!(string("a\nb\u{7f}"), r#""a\u{A}b\u{7F}""#);
        assert_eq!(string("ñandú"), "\"ñandú\"");
    }

    #[test]
    fn monitor_line_and_codes() {
        let mut out = OutputCfg {
            width: 2560,
            height: 1440,
            hz: 143.998,
            scale: 1.25,
            transform: 270,
            vrr: "si".into(),
        };
        assert_eq!(
            monitor("DP-1", &out),
            r#"hl.monitor({ output = "DP-1", mode = "2560x1440@143.998", position = "auto", scale = 1.25, transform = 3, vrr = 1 })"#
        );
        out.vrr = "no".into();
        out.transform = 0;
        assert!(monitor(r#"a"b"#, &out).starts_with(r#"hl.monitor({ output = "a\"b","#));
        assert!(monitor("DP-1", &out).ends_with("transform = 0, vrr = 0 })"));
    }

    #[test]
    fn borders_are_lua_strings() {
        assert_eq!(rgb("#aabbcc"), "\"rgb(aabbcc)\"");
        assert_eq!(rgb("#aa\"bb"), "\"rgb(aa\\\"bb)\"");
    }

    #[test]
    fn inline_personal_without_include() {
        let ctx = Ctx {
            include: false,
            personal_text: "hl.bind(\"SUPER + X\", hl.dsp.window.kill())\n".into(),
            ..Ctx::default()
        };
        let text = body(&Gen::default(), &ctx, &[]);
        assert!(
            text.ends_with("\n\nhl.bind(\"SUPER + X\", hl.dsp.window.kill())\n"),
            "{text}"
        );
        assert!(!text.contains("require("), "{text}");
    }

    #[test]
    fn base_has_no_keyboard_binds_nor_startup() {
        for line in BASE.lines().map(str::trim) {
            assert!(!line.contains("exec"), "{line}");
            assert!(!line.starts_with("hl.monitor"), "{line}");
            assert!(!line.starts_with("hl.on("), "{line}");
            assert!(!line.starts_with("kb_"), "{line}");
            assert!(
                !line.starts_with("hl.bind") || line.contains("mouse:"),
                "{line}"
            );
        }
        assert!(
            BASE.contains(
                "hl.bind(\"SUPER + mouse:272\", hl.dsp.window.drag(),   { mouse = true })"
            )
        );
        assert!(
            BASE.contains(
                "hl.bind(\"SUPER + mouse:273\", hl.dsp.window.resize(), { mouse = true })"
            )
        );
    }
}
