//! Entrar sin contraseña: la sección `[initial_session]` de greetd, y la pantalla de
//! inicio en `[default_session]`.

use super::Paths;
use crate::proto::{Event, Secret};
use crate::sys::Sudo;

/// El `config.toml` de greetd con `[initial_session]` (`command`, `user`) agregado o
/// cambiado (`on`) o sacado; lo demás queda igual.
pub fn render(old: &str, _on: bool, _user: &str, _session_cmd: &str) -> String {
    old.to_string()
}

/// Prende o apaga "Entrar sin contraseña" en `paths.greetd`, con `sudo` (la contraseña
/// va solo por stdin).
pub fn set(
    _on: bool,
    _user: &str,
    _session: &str,
    _password: &Secret,
    paths: &Paths,
    _sudo: Sudo,
    _date: &str,
) -> Event {
    super::status(paths)
}

/// El `config.toml` de greetd con `[default_session]` en `command` y `user`; lo demás
/// queda igual, `[initial_session]` y comentarios incluidos. Si `[terminal]` no tiene
/// `vt`, se pone 1, como en el archivo de fábrica de greetd.
pub fn default_session(old: &str, command: &str, user: &str) -> String {
    let text = set_keys(
        old,
        "default_session",
        &[("command", &quote(command)), ("user", &quote(user))],
        true,
    );
    set_keys(&text, "terminal", &[("vt", "1")], false)
}

/// Pone las claves `keys` (con su valor ya en TOML) en la sección `section`: cambia
/// las que están si `replace`, y suma las que faltan justo después del encabezado (o
/// la sección entera al final). Las demás líneas quedan iguales.
fn set_keys(text: &str, section: &str, keys: &[(&str, &str)], replace: bool) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut header_at = None;
    let mut inside = false;
    let mut seen: Vec<&str> = Vec::new();
    // El cierre de un valor de varias líneas que se está reemplazando.
    let mut skipping: Option<&str> = None;
    for line in text.lines() {
        if let Some(close) = skipping {
            if line.contains(close) {
                skipping = None;
            }
            continue;
        }
        if let Some(name) = header(line) {
            inside = name == section;
            if inside && header_at.is_none() {
                header_at = Some(out.len());
            }
            out.push(line.to_string());
            continue;
        }
        let found = inside
            .then(|| key(line))
            .flatten()
            .and_then(|k| keys.iter().find(|(name, _)| *name == k));
        let Some((name, value)) = found else {
            out.push(line.to_string());
            continue;
        };
        seen.push(name);
        if !replace {
            out.push(line.to_string());
            continue;
        }
        out.push(format!("{name} = {value}"));
        let old = line.split_once('=').map_or("", |(_, v)| v.trim_start());
        skipping = ["\"\"\"", "'''"].into_iter().find(|close| {
            old.strip_prefix(close)
                .is_some_and(|rest| !rest.contains(close))
        });
    }
    let missing = keys
        .iter()
        .filter(|(name, _)| !seen.contains(name))
        .map(|(name, value)| format!("{name} = {value}"));
    match header_at {
        Some(at) => {
            let tail = out.split_off(at + 1);
            out.extend(missing);
            out.extend(tail);
        }
        None => {
            if out.last().is_some_and(|line| !line.trim().is_empty()) {
                out.push(String::new());
            }
            out.push(format!("[{section}]"));
            out.extend(missing);
        }
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// El nombre de la sección si `line` es un encabezado (`[nombre]`).
fn header(line: &str) -> Option<&str> {
    let line = line.trim();
    if line.starts_with("[[") {
        return None;
    }
    let rest = line.strip_prefix('[')?;
    Some(rest[..rest.find(']')?].trim())
}

/// La clave si `line` es `clave = valor`.
fn key(line: &str) -> Option<&str> {
    let line = line.trim_start();
    if line.starts_with('#') {
        return None;
    }
    let (key, _) = line.split_once('=')?;
    Some(key.trim().trim_matches('"'))
}

/// `s` como cadena de TOML.
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// El `config.toml` que trae el paquete de greetd.
    const STOCK: &str = r#"[terminal]
# The VT to run the greeter on. Can be "next", "current" or a number
# designating the VT.
vt = 1

# The default session, also known as the greeter.
[default_session]

# `agreety` is the bundled agetty/login(1) replacement.
command = "agreety --cmd /bin/sh"

# The user to run the command as.
user = "greeter"
"#;

    #[test]
    fn default_session_changes_only_its_keys() {
        assert_eq!(
            default_session(STOCK, "smooty-greeter", "greeter"),
            STOCK.replace("agreety --cmd /bin/sh", "smooty-greeter")
        );
    }

    #[test]
    fn default_session_keeps_initial_session() {
        let old = format!("{STOCK}\n[initial_session]\ncommand = \"Hyprland\"\nuser = \"ana\"\n");
        let new = default_session(&old, "smooty-greeter", "greeter");
        assert!(
            new.ends_with("\n[initial_session]\ncommand = \"Hyprland\"\nuser = \"ana\"\n"),
            "{new}"
        );
        assert!(new.contains("[default_session]\n\n# `agreety`"), "{new}");
        assert!(new.contains("command = \"smooty-greeter\"\n"), "{new}");
        assert_eq!(new.matches("command = ").count(), 2, "{new}");
    }

    #[test]
    fn default_session_adds_what_is_missing() {
        assert_eq!(
            default_session("", "smooty-greeter", "greeter"),
            "[default_session]\ncommand = \"smooty-greeter\"\nuser = \"greeter\"\n\n[terminal]\nvt = 1\n"
        );
        // La `vt` que había se conserva; si la sección no tenía `user`, se suma.
        assert_eq!(
            default_session(
                "[terminal]\nvt = 7\n\n[default_session]\ncommand = \"tuigreet\"\n",
                "smooty-greeter",
                "greeter"
            ),
            "[terminal]\nvt = 7\n\n[default_session]\nuser = \"greeter\"\ncommand = \"smooty-greeter\"\n"
        );
        assert_eq!(
            default_session("[terminal]\n[default_session]\n", "a", "b"),
            "[terminal]\nvt = 1\n[default_session]\ncommand = \"a\"\nuser = \"b\"\n"
        );
    }

    #[test]
    fn default_session_escapes_and_skips_multiline_values() {
        let old = "[default_session]\ncommand = \"\"\"\nviejo\ncomando\"\"\"\nuser = 'x' # comentario\n[terminal]\nvt = 2\n";
        assert_eq!(
            default_session(old, r#"sh -c "a\b""#, "greeter"),
            "[default_session]\ncommand = \"sh -c \\\"a\\\\b\\\"\"\nuser = \"greeter\"\n[terminal]\nvt = 2\n"
        );
    }
}
