//! Las claves de API, en el llavero del sistema con `secret-tool` (libsecret). La clave
//! va siempre por la entrada del programa, nunca en sus argumentos, y no se guarda en
//! ningún otro lado.

use std::io::ErrorKind;
use std::time::Duration;

use crate::ai::{Ai, Provider};
use crate::proto::Secret;
use crate::sys::cmd;

/// Puede abrirse el diálogo para desbloquear el llavero: se espera a la persona.
const TIMEOUT: Duration = Duration::from_secs(120);

const NO_TOOL: &str = "Falta secret-tool para guardar la clave en el llavero: instalalo con «sudo pacman -S libsecret».";

/// Los atributos con los que se guarda la clave de `provider`.
fn attributes(provider: Provider) -> [&'static str; 4] {
    ["service", "smooty", "provider", provider.id()]
}

/// Los últimos 4 caracteres, lo único que se muestra.
pub fn last4(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    chars[chars.len().saturating_sub(4)..].iter().collect()
}

/// Si `key` parece una clave: sin espacios ni caracteres de control, de 8 a 512.
fn valid(key: &str) -> bool {
    (8..=512).contains(&key.len()) && !key.chars().any(|c| c.is_whitespace() || c.is_control())
}

const NO_KEYRING: &str = "No hay un llavero del sistema (Secret Service): instalá gnome-keyring (o KeePassXC con Secret Service) y volvé a entrar a la sesión.";

/// Lo que dijo secret-tool al fallar, para la persona. Si nadie da el Secret Service, cómo
/// conseguir uno: `ServiceUnknown` (dbus-daemon: "was not provided by any .service files";
/// dbus-broker: "is not activatable", a veces sin el nombre del error) o un nombre sin dueño.
/// Lo demás (un llavero que tarda, que no deja o que no pudo arrancar) queda como está.
fn keyring_error(stderr: &str) -> String {
    let no_service = [
        "ServiceUnknown",
        "was not provided by any .service files",
        "is not activatable",
    ];
    let no_owner = (stderr.contains("NameHasNoOwner") || stderr.contains("has no owner"))
        // Could not activate…: hubo quién lo dé, pero no pudo arrancar.
        && !stderr.contains("activat");
    if no_owner || no_service.iter().any(|s| stderr.contains(s)) {
        NO_KEYRING.into()
    } else {
        format!("No se pudo usar el llavero: {stderr}")
    }
}

fn explain(e: std::io::Error) -> String {
    match e.kind() {
        ErrorKind::NotFound => NO_TOOL.into(),
        ErrorKind::TimedOut => "El llavero no respondió.".into(),
        _ => keyring_error(&e.to_string()),
    }
}

fn tool(ai: &Ai) -> Result<std::path::PathBuf, String> {
    ai.which("secret-tool").ok_or_else(|| NO_TOOL.into())
}

/// Guarda `key` para `provider` (reemplaza la que hubiera).
pub fn store(ai: &Ai, provider: Provider, key: &str) -> Result<(), String> {
    if !valid(key) {
        return Err("La clave no parece válida: pegala entera, sin espacios.".into());
    }
    let label = format!("Smooty {}", provider.label());
    let mut args = vec!["store", "--label", &label];
    args.extend(attributes(provider));
    cmd::pipe(tool(ai)?, &args, key.as_bytes(), TIMEOUT)
        .map(drop)
        .map_err(explain)
}

/// La clave de `provider`, si hay una.
pub fn lookup(ai: &Ai, provider: Provider) -> Result<Option<Secret>, String> {
    let mut args = vec!["lookup"];
    args.extend(attributes(provider));
    let out = cmd::output(tool(ai)?, &args, b"", TIMEOUT).map_err(explain)?;
    let mut text = String::from_utf8(out.stdout).unwrap_or_default();
    let key = text.trim().to_string();
    cmd::wipe_string(&mut text);
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    match out.status.code() {
        Some(0) => Ok((!key.is_empty()).then_some(Secret(key))),
        // Sin clave, `secret-tool lookup` sale con 1 sin decir nada.
        Some(1) if stderr.is_empty() => Ok(None),
        _ if stderr.is_empty() => Err(format!(
            "No se pudo usar el llavero: secret-tool terminó con {}",
            out.status
        )),
        _ => Err(keyring_error(&stderr)),
    }
}

/// Si hay una clave de `provider` y, si el llavero está abierto, sus últimos 4 (si está
/// bloqueado, `""`). Usa `secret-tool search` sin `--unlock`: nunca abre el diálogo para
/// desbloquear el llavero (eso queda para cuando un pedido a la nube necesita la clave).
pub fn saved(ai: &Ai, provider: Provider) -> Result<Option<String>, String> {
    let mut args = vec!["search"];
    args.extend(attributes(provider));
    let out = cmd::output(tool(ai)?, &args, b"", TIMEOUT).map_err(explain)?;
    let mut text = String::from_utf8(out.stdout).unwrap_or_default();
    // Cada clave que encuentra empieza con `[ruta]`; con el llavero abierto trae también
    // `secret = <clave>` (los atributos y el error de una bloqueada van a stderr).
    let found = text.lines().any(|l| l.starts_with('['));
    let last = text
        .lines()
        .find_map(|l| l.strip_prefix("secret = "))
        .map(last4)
        .unwrap_or_default();
    cmd::wipe_string(&mut text);
    if out.status.success() {
        return Ok(found.then_some(last));
    }
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(if stderr.is_empty() {
        format!(
            "No se pudo usar el llavero: secret-tool terminó con {}",
            out.status
        )
    } else {
        keyring_error(&stderr)
    })
}

/// Borra la clave de `provider` del llavero.
pub fn clear(ai: &Ai, provider: Provider) -> Result<(), String> {
    let mut args = vec!["clear"];
    args.extend(attributes(provider));
    cmd::pipe(tool(ai)?, &args, b"", TIMEOUT)
        .map(drop)
        .map_err(explain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::testing::FakeBin;

    const KEY: &str = "sk-ant-api03-SECRETO-de-prueba-9z8Q";

    #[test]
    fn last4_is_all_that_shows() {
        assert_eq!(last4(KEY), "9z8Q");
        assert_eq!(last4("ab"), "ab");
        assert_eq!(last4("ñandú-clave-ü9ñé"), "ü9ñé");
    }

    #[test]
    fn store_lookup_clear_with_the_key_only_on_stdin() {
        let bin = FakeBin::new();
        let ai = bin.ai();
        assert_eq!(lookup(&ai, Provider::Anthropic), Ok(None));
        store(&ai, Provider::Anthropic, KEY).unwrap();
        assert_eq!(bin.stored("anthropic").as_deref(), Some(KEY));
        assert_eq!(
            lookup(&ai, Provider::Anthropic),
            Ok(Some(Secret(KEY.into())))
        );
        // Los argumentos: los atributos y la etiqueta, nunca la clave.
        let calls = bin.secret_calls();
        assert_eq!(
            calls[1],
            "store\x1f--label\x1fSmooty Anthropic\x1fservice\x1fsmooty\x1fprovider\x1fanthropic\x1f"
        );
        assert!(calls.iter().all(|c| !c.contains("SECRETO")), "{calls:?}");
        clear(&ai, Provider::Anthropic).unwrap();
        assert_eq!(bin.stored("anthropic"), None);
        assert_eq!(lookup(&ai, Provider::Anthropic), Ok(None));
    }

    #[test]
    fn saved_looks_without_unlocking() {
        let bin = FakeBin::new();
        let ai = bin.ai();
        assert_eq!(saved(&ai, Provider::Gemini), Ok(None));
        bin.key("gemini", KEY);
        assert_eq!(saved(&ai, Provider::Gemini), Ok(Some("9z8Q".into())));
        // Bloqueado: se sabe que está, pero no sus últimos 4.
        std::fs::write(bin.path().join("secret-locked"), "").unwrap();
        assert_eq!(saved(&ai, Provider::Gemini), Ok(Some(String::new())));
        // Siempre `search` sin `--unlock`: nunca un `lookup`, que abre el diálogo.
        let calls = bin.secret_calls();
        assert_eq!(calls.len(), 3);
        assert!(
            calls
                .iter()
                .all(|c| c == "search\x1fservice\x1fsmooty\x1fprovider\x1fgemini\x1f"),
            "{calls:?}"
        );
    }

    #[test]
    fn without_a_secret_service_it_says_how_to_get_one() {
        let bin = FakeBin::new();
        let ai = bin.ai();
        std::fs::write(bin.path().join("secret-none"), "").unwrap();
        assert_eq!(lookup(&ai, Provider::OpenAi), Err(NO_KEYRING.into()));
        assert_eq!(saved(&ai, Provider::OpenAi), Err(NO_KEYRING.into()));
        assert_eq!(store(&ai, Provider::OpenAi, KEY), Err(NO_KEYRING.into()));
        assert_eq!(clear(&ai, Provider::OpenAi), Err(NO_KEYRING.into()));
        // Lo que dicen dbus-daemon y dbus-broker, con o sin el nombre del error.
        for raw in [
            "secret-tool: The name org.freedesktop.secrets was not provided by any .service files",
            "GDBus.Error:org.freedesktop.DBus.Error.ServiceUnknown: The name is not activatable",
            "secret-tool: The name is not activatable",
        ] {
            assert_eq!(keyring_error(raw), NO_KEYRING, "{raw}");
        }
        assert_eq!(
            keyring_error(
                "GDBus.Error:org.freedesktop.DBus.Error.NameHasNoOwner: The name org.freedesktop.secrets has no owner"
            ),
            NO_KEYRING
        );
        // Lo demás no es que falte el llavero: queda como está (un llavero que tarda en
        // arrancar, uno que no deja, uno que se cayó al arrancar).
        for raw in [
            "secret-tool: otra cosa",
            "secret-tool: Timeout was reached",
            "GDBus.Error:org.freedesktop.DBus.Error.AccessDenied: Rejected send message to org.freedesktop.secrets",
            "GDBus.Error:org.freedesktop.DBus.Error.NameHasNoOwner: Could not activate remote peer 'org.freedesktop.secrets': activation request failed: a concurrent deactivation request is already in progress",
            "GDBus.Error:org.freedesktop.DBus.Error.Spawn.ChildExited: Process org.freedesktop.secrets exited with status 1",
        ] {
            assert_eq!(
                keyring_error(raw),
                format!("No se pudo usar el llavero: {raw}")
            );
        }
    }

    #[test]
    fn bad_keys_and_broken_keyrings() {
        let bin = FakeBin::new();
        let ai = bin.ai();
        assert!(store(&ai, Provider::OpenAi, "sk- con espacios").is_err());
        assert!(store(&ai, Provider::OpenAi, "corta").is_err());
        assert!(bin.secret_calls().is_empty());
        std::fs::write(bin.path().join("secret-broken"), "").unwrap();
        let err = lookup(&ai, Provider::OpenAi).unwrap_err();
        assert!(err.contains("D-Bus"), "{err}");
        bin.remove("secret-tool");
        assert_eq!(lookup(&ai, Provider::OpenAi), Err(NO_TOOL.into()));
        // Sin clave es salir con 1 sin decir nada; cualquier otro código es un error.
        bin.script("secret-tool", "#!/bin/sh\nexit 1\n");
        assert_eq!(lookup(&ai, Provider::OpenAi), Ok(None));
        bin.script("secret-tool", "#!/bin/sh\nexit 2\n");
        assert!(lookup(&ai, Provider::OpenAi).is_err());
    }
}
