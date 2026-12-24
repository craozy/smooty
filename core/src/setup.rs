//! `smooty-core setup`: escribe la configuración de cada compositor instalado, con
//! los ajustes de fábrica, y deja Zen Browser listo para su primer arranque.
//!
//! Las reglas son las del trabajador de la configuración (`config::write`): un archivo
//! con cambios de la persona no se pisa sin permiso, lo que se reemplaza se copia antes y
//! el archivo personal se crea una sola vez. Niri sin `include` se revisa antes con
//! `niri validate`.

use std::fs;
use std::io::{BufRead, Write};
use std::path::Path;
use std::process::ExitCode;

use serde_json::Value;

use crate::compositor::{Env, Kind};
use crate::config::write::{self, LUA_NOT_SUPPORTED};
use crate::config::{Apps, Gen};
use crate::sys::{cmd, date};
use crate::themes::zen;

/// Los compositores, en el orden en que se configuran, con su programa.
const COMPOSITORS: [(Kind, &str); 4] = [
    (Kind::Hyprland, "Hyprland"),
    (Kind::Niri, "niri"),
    (Kind::Sway, "sway"),
    (Kind::Mango, "mango"),
];

/// Las apps predeterminadas de fábrica: de cada lista, la primera instalada.
const TERMINALS: &[&str] = &["kitty", "foot"];
const BROWSERS: &[&str] = &["zen-browser", "firefox"];
const FILE_MANAGERS: &[&str] = &["folio"];

/// Si `prog` está en el `PATH` de `env`.
fn installed(env: &Env, prog: &str) -> bool {
    cmd::which(prog, env.get("PATH").map(String::as_str)).is_some()
}

/// La primera de `progs` que está instalada, o vacío.
fn first_installed(env: &Env, progs: &[&str]) -> String {
    progs
        .iter()
        .find(|prog| installed(env, prog))
        .map_or_else(String::new, |prog| prog.to_string())
}

/// Las apps predeterminadas que hay en el equipo.
fn apps(env: &Env) -> Apps {
    Apps {
        terminal: first_installed(env, TERMINALS),
        browser: first_installed(env, BROWSERS),
        files: first_installed(env, FILE_MANAGERS),
    }
}

/// Lo que se dice si la persona eligió en Ajustes que Smooty no maneje la configuración.
const NOT_MANAGED: &str =
    "no se tocó: elegiste que Smooty no maneje la configuración del compositor (Ajustes → Atajos).";

/// Si en `~/.config/smooty/config.json` la persona eligió `generar: "no"`. Sin el
/// archivo, o si no se puede leer, no.
fn declined(home: &Path) -> bool {
    fs::read_to_string(home.join(".config/smooty/config.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .is_some_and(|config| config["generar"] == "no")
}

/// Si en `~/.config/smooty/config.json` la persona apagó los colores de Zen
/// (`temas.zen: 0`). Sin el archivo, o sin decir nada, están prendidos.
fn zen_off(home: &Path) -> bool {
    fs::read_to_string(home.join(".config/smooty/config.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .is_some_and(|config| config["temas"]["zen"] == 0)
}

/// Zen Browser listo para el primer arranque: si está instalado (`native`) y todavía no
/// tiene perfil, se lo crea (`name` es la carpeta); después se prepara el perfil que haya
/// (los colores de Smooty, sin la bienvenida). Sin Zen, o con sus colores apagados, nada.
/// Devuelve la línea que se muestra.
fn zen_browser(home: &Path, native: bool, date: &str, name: &str) -> Option<String> {
    if zen_off(home) {
        return None;
    }
    let created = match native {
        true => zen::create_profile(home, name),
        false => Ok(None),
    };
    let line = match created.and_then(|new| Ok((new, zen::prepare_found(home, date)?))) {
        Ok((_, None)) => return None,
        Ok((Some(_), Some(profile))) => {
            format!("perfil creado y preparado en {}", profile.display())
        }
        Ok((None, Some(profile))) => format!("perfil preparado en {}", profile.display()),
        Err(msg) => format!("no se pudo preparar: {msg}"),
    };
    Some(format!("Zen Browser: {line}"))
}

/// Si la persona contestó que sí. Sin respuesta, no.
fn said_yes(input: &mut dyn BufRead) -> bool {
    let mut answer = String::new();
    if input.read_line(&mut answer).is_err() {
        return false;
    }
    matches!(
        answer.trim().to_lowercase().as_str(),
        "s" | "si" | "sí" | "y" | "yes"
    )
}

/// Escribe el archivo de `kind` y dice cómo terminó (sin el nombre del compositor). Si
/// tiene cambios de la persona, pregunta (salvo con `yes`). `Err` si no se pudo.
fn configure(
    kind: Kind,
    settings: &Gen,
    env: &Env,
    home: &Path,
    yes: bool,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<String, String> {
    let (text, ctx, mut problems) = write::render(kind, settings, env, home);
    // La misma revisión que hace el trabajador antes de escribir: sin `include`, un
    // error en el personal pegado al final haría que Niri rechace todo el archivo.
    if kind == Kind::Niri && !ctx.include {
        let repeated = write::repeated_sections(&text, &ctx.personal_text);
        if !repeated.is_empty() {
            problems.push(write::repeated_warning(&repeated));
        }
        if let Err(msg) = write::check_niri(env, &text) {
            problems.insert(0, msg);
            return Err(problems.join("; "));
        }
    }
    let factory = write::factory_texts(kind, kind == Kind::Hyprland && ctx.lua);
    let today = date::today();
    let apply = |force| write::apply(kind, home, &text, force, &today, &factory, &ctx);
    let mut outcome = apply(yes)?;
    if outcome.state == "preguntar" {
        let _ = write!(
            out,
            "Tu configuración de {} tiene cambios tuyos. ¿Guardar una copia y reemplazarla? [s/N] ",
            write::pretty(kind)
        );
        let _ = out.flush();
        if !said_yes(input) {
            return Ok(format!(
                "no se tocó {}. Podés decidirlo después en Ajustes → Atajos.",
                outcome.path.display()
            ));
        }
        outcome = apply(true)?;
    }
    let mut line = match outcome.state {
        "escrito" => match &outcome.backup {
            Some(backup) => format!(
                "escrito en {} (copia de lo anterior: {})",
                outcome.path.display(),
                backup.display()
            ),
            None => format!("escrito en {}", outcome.path.display()),
        },
        "no_soportado" => LUA_NOT_SUPPORTED.to_string(),
        state => format!("{state} ({})", outcome.path.display()),
    };
    if !problems.is_empty() {
        line.push_str(&format!(". Avisos: {}", problems.join("; ")));
    }
    Ok(line)
}

/// Configura los compositores instalados en `home`; con `yes`, reemplaza sin
/// preguntar (con copia) los archivos que tienen cambios de la persona; con `generar:
/// "no"` en la configuración de Smooty, no escribe nada. Escribe una línea por
/// compositor. Falla si no hay ninguno o si alguno no se pudo escribir.
pub fn run(
    env: &Env,
    home: &Path,
    yes: bool,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> ExitCode {
    let kinds: Vec<Kind> = COMPOSITORS
        .iter()
        .filter(|(_, prog)| installed(env, prog))
        .map(|(kind, _)| *kind)
        .collect();
    if kinds.is_empty() {
        let _ = writeln!(
            out,
            "No hay ningún compositor instalado: Hyprland, Niri, Sway o Mango."
        );
        return ExitCode::FAILURE;
    }
    if declined(home) {
        for kind in kinds {
            let _ = writeln!(out, "{}: {NOT_MANAGED}", write::pretty(kind));
        }
        return ExitCode::SUCCESS;
    }
    let settings = Gen {
        apps: apps(env),
        ..Gen::default()
    };
    let mut failed = false;
    for kind in kinds {
        let line = configure(kind, &settings, env, home, yes, input, out).unwrap_or_else(|msg| {
            failed = true;
            msg
        });
        let _ = writeln!(out, "{}: {line}", write::pretty(kind));
    }
    let native = zen::install_dir(&|prog| cmd::which(prog, env.get("PATH").map(String::as_str)));
    if let Some(line) = zen_browser(home, native.is_some(), &date::today(), &zen::profile_name()) {
        let _ = writeln!(out, "{line}");
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATE: &str = "2026-12-24";

    fn user_js(profile: &Path) -> String {
        fs::read_to_string(profile.join("user.js")).unwrap_or_default()
    }

    #[test]
    fn zen_profile_created_and_prepared_before_the_first_run() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let line = zen_browser(home, true, DATE, "abc123xy").unwrap();
        let profile = home.join(".config/zen/abc123xy.default");
        assert_eq!(
            line,
            format!(
                "Zen Browser: perfil creado y preparado en {}",
                profile.display()
            )
        );
        assert!(user_js(&profile).contains("zen.welcome-screen.seen"));
        assert!(profile.join("chrome/userChrome.css").is_file());
        // La segunda vez, el mismo perfil.
        let line = zen_browser(home, true, DATE, "otro0000").unwrap();
        assert_eq!(
            line,
            format!("Zen Browser: perfil preparado en {}", profile.display())
        );
        assert!(!home.join(".config/zen/otro0000.default").exists());
    }

    #[test]
    fn zen_existing_profile_is_only_prepared() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let profile = home.join(".zen/Profiles/mio");
        fs::create_dir_all(&profile).unwrap();
        fs::write(
            home.join(".zen/profiles.ini"),
            "[Profile0]\nName=mio\nIsRelative=1\nPath=Profiles/mio\nDefault=1\n",
        )
        .unwrap();
        let line = zen_browser(home, true, DATE, "abc123xy").unwrap();
        assert_eq!(
            line,
            format!("Zen Browser: perfil preparado en {}", profile.display())
        );
        assert!(user_js(&profile).contains("toolkit.legacyUserProfileCustomizations"));
        assert!(!home.join(".config/zen").exists());
    }

    #[test]
    fn zen_nothing_without_zen() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(zen_browser(home.path(), false, DATE, "abc123xy"), None);
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
    }

    /// Si la persona apagó los colores de Zen en Ajustes → Apps, no se toca.
    #[test]
    fn zen_untouched_when_turned_off() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let config = home.join(".config/smooty/config.json");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(&config, r#"{"temas": {"zen": 0}}"#).unwrap();
        assert_eq!(zen_browser(home, true, DATE, "abc123xy"), None);
        assert!(!home.join(".config/zen").exists());
        // Prendido (o sin decir nada), sí.
        fs::write(&config, r#"{"temas": {"zen": 1}}"#).unwrap();
        assert!(zen_browser(home, true, DATE, "abc123xy").is_some());
    }

    #[test]
    fn zen_errors_are_reported() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        // Donde va la carpeta de datos de Zen hay un archivo.
        fs::create_dir_all(home.join(".config")).unwrap();
        fs::write(home.join(".config/zen"), "").unwrap();
        let line = zen_browser(home, true, DATE, "abc123xy").unwrap();
        assert!(
            line.starts_with("Zen Browser: no se pudo preparar: "),
            "{line}"
        );
    }
}
