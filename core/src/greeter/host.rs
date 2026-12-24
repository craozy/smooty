//! El compositor mínimo donde corre la pantalla de inicio: el teclado y el arranque,
//! sin huecos, bordes, animaciones ni atajos.

use crate::compositor::{Env, Kind};
use crate::config::hyprland_lua::string as lua_string;
use crate::config::{keyboard, keyboard_lua, marker, marker_for, write};

/// El largo máximo de la ruta del QML. Mango lee cada valor en 255 bytes
/// (`char value[256]` en `src/config/load.c`, Mango 0.19.20) y la línea de arranque
/// suma unos 40 a la ruta.
const MAX_QML: usize = 160;

/// La configuración mínima de `kind`: el teclado `layout` y el arranque de `qml`. Al
/// cerrarse la pantalla de inicio, el compositor sale. Una ruta de QML que los
/// compositores leerían mal es un error (ver [`check_qml`]). Para Hyprland, en Lua si
/// el instalado es ≥ 0.57 (o no se sabe: ver [`write::hyprland_lua`]).
pub fn config(kind: Kind, layout: &str, qml: &str) -> Result<String, String> {
    let lua = kind == Kind::Hyprland && {
        let env: Env = std::env::vars_os()
            .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
            .collect();
        write::hyprland_uses_lua(&env)
    };
    config_for(kind, lua, layout, qml)
}

/// Como [`config`], diciendo si Hyprland va en Lua (`lua`; los demás no cambian).
pub fn config_for(kind: Kind, lua: bool, layout: &str, qml: &str) -> Result<String, String> {
    check_qml(qml)?;
    if kind == Kind::Hyprland && lua {
        return Ok(hyprland_lua(layout, qml));
    }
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
        // Las claves de Mango 0.19.20, `src/config/option_defs.c`: `animations`
        // (línea 144), `gap_inner_horizontal`… `gap_outer_vertical` (1060 a 1066),
        // `border_px` (1082) y `exec_once` (2072); cualquier otra da "Unknown keyword"
        // (2533). `exec_once` corre con `sh -c` (`spawn_shell`,
        // `src/dispatch/bind.c:1334`). Sin atajos no hay ninguna ayuda que mostrar al
        // arrancar.
        Kind::Mango => format!(
            "gap_inner_horizontal=0
gap_inner_vertical=0
gap_outer_horizontal=0
gap_outer_vertical=0
border_px=0
animations=0

exec_once=sh -c {}",
            single_quoted(&start)
        ),
    };
    Ok(format!(
        "{}\n{}\n\n{body}\n",
        marker(kind),
        keyboard(kind, layout)
    ))
}

/// El compositor mínimo en Lua, para Hyprland ≥ 0.57: lo mismo que en `hyprland.conf`
/// con `hl.config`, y el arranque con `hl.on("hyprland.start")` (una sola vez, como
/// `exec-once`). En Lua, `dispatch` lleva el dispatcher de `hl.dsp`. `smooty-greeter`
/// lo lanza sin `start-hyprland` (que reabre el compositor si se cae y taparía la
/// falla): `misc:disable_watchdog_warning` (Hyprland 0.57.2,
/// `src/config/values/ConfigValues.cpp:602`) saca el aviso por eso. Los otros dos avisos
/// de `CCompositor::performUserChecks` (`src/Compositor.cpp:897-912`) también saldrían
/// encima de la pantalla de inicio en cada arranque: greetd no pone
/// `XDG_CURRENT_DESKTOP` (`misc:disable_xdg_env_checks`) y el instalador no trae
/// `hyprland-dialog` (`misc:disable_hyprland_guiutils_check`); las dos claves están en
/// `ConfigValues.cpp:600-601`. En `hyprland.conf` no van: las versiones viejas no conocen
/// las claves y las marcarían como error.
fn hyprland_lua(layout: &str, qml: &str) -> String {
    let start = format!(
        "sh -c 'qs -p {}; hyprctl dispatch \"hl.dsp.exit()\"'",
        shell_word(qml)
    );
    format!(
        "{}\n{}\n\n{}\n",
        marker_for(Kind::Hyprland, true),
        keyboard_lua(layout),
        format_args!(
            "hl.config({{
    general = {{
        gaps_in = 0,
        gaps_out = 0,
        border_size = 0,
    }},
    animations = {{
        enabled = false,
    }},
    misc = {{
        disable_hyprland_logo = true,
        disable_splash_rendering = true,
        disable_watchdog_warning = true,
        disable_xdg_env_checks = true,
        disable_hyprland_guiutils_check = true,
    }},
    ecosystem = {{
        no_update_news = true,
        no_donation_nag = true,
    }},
}})

hl.on(\"hyprland.start\", function()
    hl.exec_cmd({})
end)",
            lua_string(&start)
        )
    )
}

/// La orden que cierra el compositor.
fn exit(kind: Kind) -> &'static str {
    match kind {
        Kind::Hyprland => "hyprctl dispatch exit",
        Kind::Niri => "niri msg action quit --skip-confirmation",
        Kind::Sway => "swaymsg exit",
        // `mmsg dispatch <func>` (`mmsg/mmsg.c:43`, `src/ipc/ipc.c:904`) con la
        // función `quit` (`src/config/binding_parse.c:778`), Mango 0.19.20.
        Kind::Mango => "mmsg dispatch quit",
    }
}

/// Que los compositores lean la ruta tal cual. Se rechazan:
/// - `#`: Hyprland corta ahí la línea como comentario (y Mango también si va después
///   de un espacio);
/// - `$`: Mango reemplaza `$nombre` por sus variables, y `sh` también expande;
/// - comillas, `\` y `` ` ``: cada compositor las lee distinto antes de llegar a `sh`;
/// - caracteres de control (un salto de línea corta la configuración) y rutas largas.
fn check_qml(qml: &str) -> Result<(), String> {
    let odd = qml
        .chars()
        .find(|c| c.is_control() || matches!(c, '#' | '$' | '\'' | '"' | '\\' | '`'));
    if qml.is_empty() || !qml.starts_with('/') {
        return Err(format!("La ruta del QML tiene que ser absoluta: {qml:?}"));
    }
    if let Some(c) = odd {
        return Err(format!("La ruta del QML no puede tener {c:?}: {qml:?}"));
    }
    if qml.len() > MAX_QML {
        return Err(format!(
            "La ruta del QML es demasiado larga (más de {MAX_QML} bytes): {qml:?}"
        ));
    }
    Ok(())
}

/// `s` como una palabra de `sh`: igual si es una ruta común; si no (por ejemplo, con
/// espacios), entre comillas dobles. `check_qml` ya sacó lo que habría que escapar.
fn shell_word(s: &str) -> String {
    let plain = s
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '+'));
    if plain {
        s.to_string()
    } else {
        format!("\"{s}\"")
    }
}

/// `s` entre comillas simples para `sh` (no tiene comillas simples: ver `check_qml`).
fn single_quoted(s: &str) -> String {
    format!("'{s}'")
}

/// `s` como cadena de KDL (no tiene `\`: ver `check_qml`).
fn kdl_string(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\\\""))
}
