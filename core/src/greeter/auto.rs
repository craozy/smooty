//! Entrar sin contraseña: la sección `[initial_session]` de greetd, y la pantalla de
//! inicio en `[default_session]`.

use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use super::{Paths, find_session, is_person, status_with};
use crate::proto::{Event, Secret};
use crate::sys::files::{backup_name, private_dir_in, write_atomic};
use crate::sys::{Sudo, cmd};

/// La sección de greetd que entra sola, sin pedir contraseña.
const INITIAL: &str = "initial_session";

/// Lo que se le pasa siempre a `sudo`: la contraseña por la entrada (`-S`), sin
/// recordarla (`-k`) y sin texto de pedido.
const SUDO_FLAGS: [&str; 4] = ["-S", "-k", "-p", ""];

/// El nombre del temporal que `install` copia sobre `config.toml`.
const TMP_NAME: &str = "config.toml";

/// El `config.toml` de greetd con `[initial_session]` (`command`, `user`) agregado o
/// cambiado (`on`) o sacado; lo demás queda igual, comentarios incluidos.
pub fn render(old: &str, on: bool, user: &str, session_cmd: &str) -> String {
    if on {
        set_keys(
            old,
            INITIAL,
            &[("command", &quote(session_cmd)), ("user", &quote(user))],
            true,
        )
    } else {
        remove_section(old, INITIAL)
    }
}

/// El `user` de `[initial_session]`, o vacío.
pub fn auto_user(text: &str) -> String {
    value(text, INITIAL, "user").unwrap_or_default()
}

/// Prende o apaga "Entrar sin contraseña" en `paths.greetd`, con `sudo` (la contraseña
/// va solo por stdin). La primera vez copia antes el archivo a su `backup_name`. Si
/// la sesión no está instalada, falla sin llamar a `sudo`.
pub fn set(
    on: bool,
    user: &str,
    session: &str,
    password: &Secret,
    paths: &Paths,
    sudo: Sudo,
    date: &str,
) -> Event {
    let msg = apply(on, user, session, password, paths, sudo, date)
        .err()
        .unwrap_or_default();
    status_with(paths, msg)
}

fn apply(
    on: bool,
    user: &str,
    session: &str,
    password: &Secret,
    paths: &Paths,
    sudo: Sudo,
    date: &str,
) -> Result<(), String> {
    let command = if on {
        if session.trim().is_empty() {
            return Err(
                "No se sabe con qué sesión entrar: elegí la \"Sesión predeterminada\".".into(),
            );
        }
        let found = find_session(&paths.sessions, session)
            .ok_or_else(|| format!("No está instalada la sesión \"{session}\"."))?;
        let passwd = fs::read_to_string(&paths.passwd).unwrap_or_default();
        if !is_person(&passwd, user) {
            return Err(format!(
                "\"{user}\" no es una cuenta de persona de este equipo."
            ));
        }
        found.exec
    } else {
        String::new()
    };
    let config = &paths.greetd;
    let old = fs::read_to_string(config)
        .map_err(|e| format!("No se pudo leer {}: {e}", config.display()))?;
    let new = render(&old, on, user, &command);
    if new == old {
        return Ok(());
    }
    let tmp = temp_file(paths.runtime.as_deref())
        .and_then(|tmp| write_atomic(&tmp, new.as_bytes()).map(|()| tmp))
        .map_err(|e| format!("No se pudo cambiar la configuración de greetd: {e}."))?;
    let done = install(config, &tmp, password, sudo, date);
    let _ = fs::remove_file(&tmp);
    done
}

/// Dónde va el `config.toml` que copia `sudo`: `<runtime>/smooty/greetd/config.toml`,
/// solo si nadie más que la persona puede tocar esas carpetas. Es
/// `files::private_runtime_dir("greetd")`, pero con el `XDG_RUNTIME_DIR` del `Env` del
/// núcleo (el mismo del proceso fuera de las pruebas). Sin `runtime`, tampoco es
/// segura: "la carpeta temporal no es segura".
fn temp_file(runtime: Option<&Path>) -> io::Result<PathBuf> {
    // Este proceso: su usuario es el dueño de `/proc/self`.
    let uid = fs::metadata("/proc/self")?.uid();
    let base = runtime.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            "la carpeta temporal no es segura",
        )
    })?;
    Ok(private_dir_in(base, "greetd", uid)?.join(TMP_NAME))
}

/// Con `sudo`, copia `config` la primera vez y pone `tmp` en su lugar, de forma atómica:
/// primero al lado (`<config>.smooty-new`, en la misma carpeta) y después `mv`, como el
/// instalador. `install` solo, que borra y escribe el destino, podría dejar un
/// `config.toml` vacío o a medias con un corte de luz, y greetd no arrancaría.
fn install(
    config: &Path,
    tmp: &Path,
    password: &Secret,
    sudo: Sudo,
    date: &str,
) -> Result<(), String> {
    let mut input = Vec::with_capacity(password.0.len() + 1);
    input.extend_from_slice(password.0.as_bytes());
    input.push(b'\n');
    let run = |args: &[&str]| {
        let argv: Vec<&str> = SUDO_FLAGS.iter().chain(args).copied().collect();
        sudo(&argv, &input)
            .map(drop)
            .map_err(|e| sudo_error(&e, password))
    };
    let config_text = config.to_string_lossy();
    let done = (|| {
        if !has_backup(config) {
            let backup = backup_name(config, date);
            run(&["cp", "-p", &config_text, &backup.to_string_lossy()])?;
        }
        let staged = format!("{config_text}.smooty-new");
        run(&["install", "-m644", &tmp.to_string_lossy(), &staged])?;
        run(&["mv", "-f", &staged, &config_text]).inspect_err(|_| {
            let _ = run(&["rm", "-f", &staged]);
        })
    })();
    // La contraseña ya no hace falta: la copia se pone en cero.
    cmd::wipe(&mut input);
    done
}

/// Si ya hay alguna copia fechada (`<nombre>.bak-*`) de `path`.
fn has_backup(path: &Path) -> bool {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return false;
    };
    let prefix = format!("{}.bak-", name.to_string_lossy());
    fs::read_dir(dir).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with(&prefix))
    })
}

/// El mensaje para la shell de un `sudo` que falló, sin la contraseña.
fn sudo_error(e: &io::Error, password: &Secret) -> String {
    let text = e.to_string();
    let wrong = [
        "incorrect password",
        "Sorry, try again",
        "password is required",
        "no password was provided",
    ];
    if wrong.iter().any(|w| text.contains(w)) {
        return "La contraseña no es correcta.".into();
    }
    let mut text = text.trim().to_string();
    if !password.0.is_empty() {
        text = text.replace(&password.0, "***");
    }
    format!("No se pudo cambiar la configuración de greetd: {text}")
}

/// El valor de `key_name` en la sección `section`, como texto (sin comillas ni
/// escapes).
pub(crate) fn value(text: &str, section: &str, key_name: &str) -> Option<String> {
    let mut inside = false;
    for line in text.lines() {
        if let Some(name) = header(line) {
            inside = name == section;
            continue;
        }
        if inside && key(line) == Some(key_name) {
            let (_, raw) = line.split_once('=')?;
            return Some(unquote(raw.trim()));
        }
    }
    None
}

/// Un valor de TOML de una línea como texto: cadena básica (con escapes), literal o lo
/// que haya antes de un comentario.
fn unquote(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix('\'') {
        return rest.split('\'').next().unwrap_or_default().to_string();
    }
    let Some(rest) = raw.strip_prefix('"') else {
        return raw.split('#').next().unwrap_or_default().trim().to_string();
    };
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => break,
            },
            c => out.push(c),
        }
    }
    out
}

/// `text` sin el encabezado ni las claves de la sección `section`; los comentarios y
/// las líneas vacías quedan. Si no estaba, igual.
fn remove_section(text: &str, section: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut inside = false;
    let mut removed = false;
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
            removed |= inside;
            if !inside {
                out.push(line);
            }
            continue;
        }
        if inside && key(line).is_some() {
            skipping = multiline_close(line);
            continue;
        }
        out.push(line);
    }
    if !removed {
        return text.to_string();
    }
    while out.last().is_some_and(|line| line.trim().is_empty()) {
        out.pop();
    }
    if out.is_empty() {
        return String::new();
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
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
        skipping = multiline_close(line);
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

/// Si `line` abre un valor de varias líneas (`"""` o `'''`) que no cierra ahí, con qué
/// se cierra.
fn multiline_close(line: &str) -> Option<&'static str> {
    let value = line.split_once('=').map_or("", |(_, v)| v.trim_start());
    ["\"\"\"", "'''"].into_iter().find(|close| {
        value
            .strip_prefix(close)
            .is_some_and(|rest| !rest.contains(close))
    })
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
