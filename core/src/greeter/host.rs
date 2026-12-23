//! El compositor mínimo donde corre la pantalla de inicio: el teclado y el arranque,
//! sin huecos, bordes, animaciones ni atajos.

use crate::compositor::Kind;
use crate::config::{keyboard, marker};

/// La configuración mínima de `kind`: el teclado `layout` y el arranque de `qml`. Al
/// cerrarse la pantalla de inicio, el compositor sale.
pub fn config(kind: Kind, layout: &str, qml: &str) -> String {
    let start = format!("qs -p {}; {}", shell_word(qml), exit(kind));
    let body = match kind {
        Kind::Hyprland => format!(
            "general {{
    gaps_in = 0
    gaps_out = 0
    border_size = 0
}}

animations {{
    enabled = false
}}

misc {{
    disable_hyprland_logo = true
    disable_splash_rendering = true
}}

ecosystem {{
    no_update_news = true
    no_donation_nag = true
}}

exec-once = sh -c {}",
            single_quoted(&start)
        ),
        Kind::Niri => format!(
            "layout {{
    gaps 0
    border {{
        off
    }}
    focus-ring {{
        off
    }}
}}

animations {{
    off
}}

hotkey-overlay {{
    skip-at-startup
}}

spawn-at-startup \"sh\" \"-c\" {}",
            kdl_string(&start)
        ),
        Kind::Sway => format!(
            "default_border none
default_floating_border none

exec sh -c {}",
            single_quoted(&start)
        ),
        Kind::Mango => format!(
            "gappih=0
gappiv=0
gappoh=0
gappov=0
borderpx=0
animations=0

exec-once=sh -c {}",
            single_quoted(&start)
        ),
    };
    format!("{}\n{}\n\n{body}\n", marker(kind), keyboard(kind, layout))
}

/// La orden que cierra el compositor.
fn exit(kind: Kind) -> &'static str {
    match kind {
        Kind::Hyprland => "hyprctl dispatch exit",
        Kind::Niri => "niri msg action quit --skip-confirmation",
        Kind::Sway => "swaymsg exit",
        Kind::Mango => "mmsg -d quit",
    }
}

/// `s` como una palabra de `sh`: igual si es una ruta común; si no, entre comillas
/// dobles.
fn shell_word(s: &str) -> String {
    let plain = !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '+'));
    if plain {
        return s.to_string();
    }
    let mut out = String::from("\"");
    for c in s.chars() {
        if matches!(c, '"' | '\\' | '$' | '`') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// `s` entre comillas simples para `sh`.
fn single_quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// `s` como cadena de KDL.
fn kdl_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', r"\\").replace('"', "\\\""))
}
