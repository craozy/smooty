//! `smooty-core setup`: escribe la configuración de cada compositor instalado, con
//! los ajustes de fábrica, y deja Zen Browser listo para su primer arranque.
//!
//! Las reglas son las del trabajador de la configuración (`config::write`): un archivo
//! con cambios de la persona no se pisa sin permiso, lo que se reemplaza se copia antes y
//! el archivo personal se crea una sola vez. Niri sin `include` se revisa antes con
//! `niri validate`.

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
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

/// Cuánto se espera a `pacman` y `xdg-mime`.
const PROGRAM_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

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
/// (`temas.zen: 0`). Sin el archivo, o sin decir nada, están prendidos. En un archivo de
/// antes de que Zen viniera prendido (sin `zenDef: 1`), el 0 no lo eligió la persona: la
/// shell lo prende al leerlo.
fn zen_off(home: &Path) -> bool {
    fs::read_to_string(home.join(".config/smooty/config.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .is_some_and(|config| config["temas"]["zen"] == 0 && config["zenDef"] == 1)
}

/// Zen Browser listo para el primer arranque: si está instalado (`native`) y todavía no
/// tiene perfil, se lo crea (`name` es la carpeta); después se prepara el perfil que haya
/// (los colores de Smooty, sin la bienvenida). Sin Zen, o con sus colores apagados, nada.
/// Devuelve la línea que se muestra.
fn zen_browser(home: &Path, config: &Path, native: bool, date: &str, name: &str) -> Option<String> {
    if zen_off(home) {
        return None;
    }
    let created = match native {
        true => zen::create_profile(home, config, name),
        false => Ok(None),
    };
    let line = match created.and_then(|new| Ok((new, zen::prepare_found(home, config, date)?))) {
        Ok((_, None)) => return None,
        Ok((Some(_), Some(profile))) => {
            format!("perfil creado y preparado en {}", profile.display())
        }
        Ok((None, Some(profile))) => format!("perfil preparado en {}", profile.display()),
        Err(msg) => format!("no se pudo preparar: {msg}"),
    };
    Some(format!("Zen Browser: {line}"))
}

/// Lo que corre `setup`: el programa y sus argumentos, y lo que imprime. `Err` si no está
/// o sale con error.
type Runner<'a> = &'a dyn Fn(&str, &[&str]) -> io::Result<String>;

const NAUTILUS: &str = "org.gnome.Nautilus.desktop";

/// La primera línea de la entrada de Nautilus que escribe Smooty: si está, es suya.
const NAUTILUS_MARK: &str =
    "# Smooty: Nautilus no aparece en el lanzador (lo trae xdg-desktop-portal-gnome).";

/// La sección `[Desktop Entry]` de un `.desktop`: (clave, valor).
fn desktop_entry(text: &str) -> Vec<(&str, &str)> {
    let mut inside = false;
    let mut keys = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
        } else if inside && let Some((key, value)) = line.split_once('=') {
            keys.push((key.trim(), value.trim()));
        }
    }
    keys
}

/// La entrada de `prog` en `<dir>/applications/` (la primera, por nombre): su nombre de
/// archivo (el id) y su `Name`.
fn find_entry(data_dirs: &[PathBuf], prog: &str) -> Option<(String, String)> {
    data_dirs.iter().find_map(|dir| {
        let mut entries: Vec<PathBuf> = fs::read_dir(dir.join("applications"))
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "desktop"))
            .collect();
        entries.sort();
        entries.into_iter().find_map(|path| {
            let text = fs::read_to_string(&path).ok()?;
            let keys = desktop_entry(&text);
            let get = |name: &str| keys.iter().find(|(k, _)| *k == name).map(|(_, v)| *v);
            let first = get("Exec")?.split_whitespace().next()?;
            (Path::new(first).file_name()? == prog).then(|| {
                let id = path.file_name().unwrap_or_default().to_string_lossy();
                (id.into_owned(), get("Name").unwrap_or(prog).to_string())
            })
        })
    })
}

/// La entrada de Nautilus escondida: con la marca de Smooty y `NoDisplay=true` en
/// `[Desktop Entry]`. Lo demás queda igual.
fn hidden_nautilus(text: &str) -> String {
    let mut out = vec![NAUTILUS_MARK.to_string()];
    let mut inside = false;
    let has_key = desktop_entry(text)
        .iter()
        .any(|(key, _)| *key == "NoDisplay");
    let mut done = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            inside = trimmed == "[Desktop Entry]";
            out.push(line.into());
            if inside && !has_key {
                out.push("NoDisplay=true".into());
                done = true;
            }
            continue;
        }
        if inside
            && !done
            && trimmed
                .split_once('=')
                .is_some_and(|(k, _)| k.trim() == "NoDisplay")
        {
            out.push("NoDisplay=true".into());
            done = true;
            continue;
        }
        out.push(line.into());
    }
    out.join("\n") + "\n"
}

/// El gestor de archivos de fábrica (`files`, si está instalado) sin otro al lado: si
/// Nautilus llegó como dependencia (del portal de GNOME que usa Niri: no se puede
/// desinstalar), una copia de su entrada con `NoDisplay=true` en
/// `<data_home>/applications/` lo saca del lanzador. Una entrada que la persona puso ahí no
/// se toca. Y si las carpetas no las abre ninguna app, o las abre Nautilus de dependencia,
/// pasan a `files`. Devuelve la línea que se muestra si cambió algo.
fn files_app(data_home: &Path, data_dirs: &[PathBuf], files: &str, run: Runner) -> Option<String> {
    if files.is_empty() {
        return None;
    }
    let mut done = Vec::new();
    let personal = data_home.join("applications").join(NAUTILUS);
    let mine =
        |path: &Path| fs::read_to_string(path).is_ok_and(|text| text.starts_with(NAUTILUS_MARK));
    let system = data_dirs
        .iter()
        .map(|dir| dir.join("applications").join(NAUTILUS))
        .find(|path| path.is_file());
    let dependency = system.is_some() && run("pacman", &["-Qqd", "nautilus"]).is_ok();
    match &system {
        Some(system) if dependency && (!personal.exists() || mine(&personal)) => {
            let hidden = fs::read_to_string(system).ok().map(|t| hidden_nautilus(&t));
            let same = fs::read_to_string(&personal).ok() == hidden;
            if let (Some(hidden), false) = (hidden, same)
                && crate::sys::files::write_atomic(&personal, hidden.as_bytes()).is_ok()
            {
                done.push("Nautilus no aparece en el lanzador (lo trae el portal de GNOME)".into());
            }
        }
        // La puso Smooty, pero Nautilus ya no es de dependencia: vuelve a aparecer.
        _ if !dependency && mine(&personal) => {
            let _ = fs::remove_file(&personal);
        }
        _ => {}
    }
    if let Some((id, name)) = find_entry(data_dirs, files)
        && let Ok(current) = run("xdg-mime", &["query", "default", "inode/directory"])
    {
        let current = current.trim();
        let take =
            current.is_empty() || (dependency && current.to_lowercase().contains("nautilus"));
        if take && run("xdg-mime", &["default", &id, "inode/directory"]).is_ok() {
            done.push(format!("{name} abre las carpetas"));
        }
    }
    (!done.is_empty()).then(|| format!("Archivos: {}", done.join("; ")))
}

/// Las carpetas de datos: la personal (`XDG_DATA_HOME` o `~/.local/share`) y las del
/// sistema (`XDG_DATA_DIRS` o `/usr/local/share:/usr/share`).
fn data_dirs(env: &Env, home: &Path) -> (PathBuf, Vec<PathBuf>) {
    let absolute = |dir: &&str| Path::new(dir).is_absolute();
    let data_home = env
        .get("XDG_DATA_HOME")
        .map(String::as_str)
        .filter(absolute)
        .map_or_else(|| home.join(".local/share"), PathBuf::from);
    let dirs = env
        .get("XDG_DATA_DIRS")
        .map(String::as_str)
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or("/usr/local/share:/usr/share");
    let dirs = dirs
        .split(':')
        .filter(absolute)
        .map(PathBuf::from)
        .collect();
    (data_home, dirs)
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
    let config = zen::config_home(env, home);
    let name = zen::profile_name();
    if let Some(line) = zen_browser(home, &config, native.is_some(), &date::today(), &name) {
        let _ = writeln!(out, "{line}");
    }
    let (data_home, dirs) = data_dirs(env, home);
    let run = |prog: &str, args: &[&str]| -> io::Result<String> {
        let path = env.get("PATH").map(String::as_str);
        let prog =
            cmd::which(prog, path).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        cmd::run(prog, args, PROGRAM_TIMEOUT)
    };
    if let Some(line) = files_app(&data_home, &dirs, &settings.apps.files, &run) {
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
        let line = zen_browser(home, &home.join(".config"), true, DATE, "abc123xy").unwrap();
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
        let line = zen_browser(home, &home.join(".config"), true, DATE, "otro0000").unwrap();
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
        let line = zen_browser(home, &home.join(".config"), true, DATE, "abc123xy").unwrap();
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
        assert_eq!(
            zen_browser(
                home.path(),
                &home.path().join(".config"),
                false,
                DATE,
                "abc123xy"
            ),
            None
        );
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
    }

    /// Si la persona apagó los colores de Zen en Ajustes → Apps, no se toca.
    #[test]
    fn zen_untouched_when_turned_off() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let config = home.join(".config/smooty/config.json");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(&config, r#"{"temas": {"zen": 0}, "zenDef": 1}"#).unwrap();
        assert_eq!(
            zen_browser(home, &home.join(".config"), true, DATE, "abc123xy"),
            None
        );
        assert!(!home.join(".config/zen").exists());
        // Un config.json de antes de que Zen viniera prendido: la shell lo prende.
        fs::write(&config, r#"{"temas": {"zen": 0}}"#).unwrap();
        assert!(zen_browser(home, &home.join(".config"), true, DATE, "abc123xy").is_some());
        // Prendido (o sin decir nada), sí.
        fs::write(&config, r#"{"temas": {"zen": 1}}"#).unwrap();
        assert!(zen_browser(home, &home.join(".config"), true, DATE, "abc123xy").is_some());
    }

    const NAUTILUS: &str = "[Desktop Entry]\nName=Archivos\nExec=nautilus --new-window %U\nNoDisplay=false\nDBusActivatable=true\n\n\
                            [Desktop Action new-window]\nName=Ventana nueva\nExec=nautilus --new-window\n";

    /// Un equipo de mentira: las carpetas de datos del sistema con Nautilus y Folio, y la
    /// carpeta personal.
    struct Equipo {
        _dir: tempfile::TempDir,
        system: std::path::PathBuf,
        data_home: std::path::PathBuf,
        /// Lo que se corrió, y la app de las carpetas según `xdg-mime`.
        calls: std::cell::RefCell<Vec<String>>,
        default: std::cell::RefCell<String>,
        dependency: bool,
    }

    fn equipo(dependency: bool, default: &str) -> Equipo {
        let dir = tempfile::tempdir().unwrap();
        let system = dir.path().join("usr/share");
        let apps = system.join("applications");
        fs::create_dir_all(&apps).unwrap();
        fs::write(apps.join("org.gnome.Nautilus.desktop"), NAUTILUS).unwrap();
        fs::write(
            apps.join("com.example.Folio.desktop"),
            "[Desktop Entry]\nName=Folio\nExec=/usr/bin/folio %U\n",
        )
        .unwrap();
        Equipo {
            data_home: dir.path().join("home/.local/share"),
            _dir: dir,
            system,
            calls: Default::default(),
            default: std::cell::RefCell::new(default.into()),
            dependency,
        }
    }

    impl Equipo {
        fn run(&self, prog: &str, args: &[&str]) -> std::io::Result<String> {
            self.calls
                .borrow_mut()
                .push(format!("{prog} {}", args.join(" ")));
            match (prog, args) {
                ("pacman", ["-Qqd", "nautilus"]) if self.dependency => Ok("nautilus\n".into()),
                ("pacman", _) => Err(std::io::Error::other("error: no se encontró")),
                ("xdg-mime", ["query", "default", "inode/directory"]) => {
                    Ok(format!("{}\n", self.default.borrow()))
                }
                ("xdg-mime", ["default", id, "inode/directory"]) => {
                    *self.default.borrow_mut() = id.to_string();
                    Ok(String::new())
                }
                _ => panic!("no se esperaba {prog} {args:?}"),
            }
        }

        fn hide(&self, files: &str) -> Option<String> {
            files_app(
                &self.data_home,
                std::slice::from_ref(&self.system),
                files,
                &|p, a| self.run(p, a),
            )
        }

        fn personal(&self) -> std::path::PathBuf {
            self.data_home
                .join("applications/org.gnome.Nautilus.desktop")
        }
    }

    /// Nautilus que trajo el portal de GNOME no aparece en el lanzador, y Folio abre las
    /// carpetas.
    #[test]
    fn nautilus_from_a_dependency_is_hidden() {
        let e = equipo(true, "org.gnome.Nautilus.desktop");
        let line = e.hide("folio").unwrap();
        assert_eq!(
            line,
            "Archivos: Nautilus no aparece en el lanzador (lo trae el portal de GNOME); Folio abre las carpetas"
        );
        let hidden = fs::read_to_string(e.personal()).unwrap();
        assert_eq!(
            hidden,
            format!(
                "{NAUTILUS_MARK}\n[Desktop Entry]\nName=Archivos\nExec=nautilus --new-window %U\nNoDisplay=true\nDBusActivatable=true\n\n\
                 [Desktop Action new-window]\nName=Ventana nueva\nExec=nautilus --new-window\n"
            )
        );
        assert!(
            e.calls.borrow().contains(
                &"xdg-mime default com.example.Folio.desktop inode/directory".to_string()
            )
        );
        // La segunda vez no hay nada que hacer.
        assert_eq!(e.hide("folio"), None);
        assert_eq!(fs::read_to_string(e.personal()).unwrap(), hidden);
    }

    /// Si la persona instaló Nautilus, queda a la vista (y se saca lo que Smooty había
    /// puesto); Folio abre las carpetas solo si no había ninguna app elegida.
    #[test]
    fn nautilus_installed_by_the_person_stays() {
        let e = equipo(false, "org.gnome.Nautilus.desktop");
        fs::create_dir_all(e.personal().parent().unwrap()).unwrap();
        fs::write(
            e.personal(),
            format!("{NAUTILUS_MARK}\n[Desktop Entry]\nNoDisplay=true\n"),
        )
        .unwrap();
        assert_eq!(e.hide("folio"), None);
        assert!(!e.personal().exists());
        assert_eq!(*e.default.borrow(), "org.gnome.Nautilus.desktop");

        let e = equipo(false, "");
        assert_eq!(
            e.hide("folio").unwrap(),
            "Archivos: Folio abre las carpetas"
        );
        assert_eq!(*e.default.borrow(), "com.example.Folio.desktop");
    }

    #[test]
    fn a_personal_nautilus_entry_is_not_touched() {
        let e = equipo(true, "otra.desktop");
        fs::create_dir_all(e.personal().parent().unwrap()).unwrap();
        fs::write(e.personal(), "[Desktop Entry]\nName=Mío\n").unwrap();
        assert_eq!(e.hide("folio"), None);
        assert_eq!(
            fs::read_to_string(e.personal()).unwrap(),
            "[Desktop Entry]\nName=Mío\n"
        );
        // Otra app elegida para las carpetas: queda.
        assert_eq!(*e.default.borrow(), "otra.desktop");
    }

    #[test]
    fn nautilus_entry_without_no_display_gets_one() {
        let text = "[Desktop Entry]\nName=Archivos\n\n[Desktop Action x]\nNoDisplay=false\n";
        assert_eq!(
            hidden_nautilus(text),
            format!(
                "{NAUTILUS_MARK}\n[Desktop Entry]\nNoDisplay=true\nName=Archivos\n\n[Desktop Action x]\nNoDisplay=false\n"
            )
        );
    }

    #[test]
    fn nothing_without_the_file_manager() {
        let e = equipo(true, "");
        assert_eq!(e.hide(""), None);
        assert!(e.calls.borrow().is_empty());
        assert!(!e.personal().exists());
    }

    #[test]
    fn zen_errors_are_reported() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        // Donde va la carpeta de datos de Zen hay un archivo.
        fs::create_dir_all(home.join(".config")).unwrap();
        fs::write(home.join(".config/zen"), "").unwrap();
        let line = zen_browser(home, &home.join(".config"), true, DATE, "abc123xy").unwrap();
        assert!(
            line.starts_with("Zen Browser: no se pudo preparar: "),
            "{line}"
        );
    }
}
