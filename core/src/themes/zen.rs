//! Zen con los colores de Smooty en vivo.
//!
//! Se prepara el perfil que Zen usa al arrancar (la opción que deja leer CSS propio, el
//! import de los colores de Smooty en `userChrome.css` y `userContent.css`, y la mitad
//! de fx-autoconfig que va en el perfil con el script que recarga los colores) y, con
//! `sudo`, la otra mitad de fx-autoconfig en la carpeta de instalación de Zen. Lo que se
//! reemplaza se copia antes con fecha. La contraseña va solo por la entrada de `sudo`:
//! no se guarda y nunca sale en un mensaje.

use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::proto::{Event, Secret};
use crate::sys::Sudo;
use crate::sys::files::{backup, backup_name, write_atomic};

/// La opción que deja a Zen leer `userChrome.css` y `userContent.css`.
const PREF: &str = r#"user_pref("toolkit.legacyUserProfileCustomizations.stylesheets", true);"#;

/// Dónde guarda sus datos Zen instalado como flatpak, dentro de la carpeta personal.
const FLATPAK: &str = ".var/app/app.zen_browser.zen";

/// Carpetas de instalación conocidas de Zen, en orden.
const SYSTEM_DIRS: [&str; 3] = [
    "/opt/zen-browser-bin",
    "/usr/lib/zen-browser",
    "/opt/zen-browser",
];

/// El cargador de fx-autoconfig que va en la carpeta de instalación (ruta dentro de
/// ella, contenido).
const LOADER: [(&str, &str); 2] = [
    (
        "config.js",
        include_str!("../../assets/zen/program/config.js"),
    ),
    (
        "defaults/pref/config-prefs.js",
        include_str!("../../assets/zen/program/defaults/pref/config-prefs.js"),
    ),
];

/// La parte de fx-autoconfig que va en `chrome/utils/` del perfil.
const UTILS: [(&str, &str); 6] = [
    (
        "boot.sys.mjs",
        include_str!("../../assets/zen/profile/chrome/utils/boot.sys.mjs"),
    ),
    (
        "chrome.manifest",
        include_str!("../../assets/zen/profile/chrome/utils/chrome.manifest"),
    ),
    (
        "fs.sys.mjs",
        include_str!("../../assets/zen/profile/chrome/utils/fs.sys.mjs"),
    ),
    (
        "module_loader.mjs",
        include_str!("../../assets/zen/profile/chrome/utils/module_loader.mjs"),
    ),
    (
        "uc_api.sys.mjs",
        include_str!("../../assets/zen/profile/chrome/utils/uc_api.sys.mjs"),
    ),
    (
        "utils.sys.mjs",
        include_str!("../../assets/zen/profile/chrome/utils/utils.sys.mjs"),
    ),
];

/// El script que recarga los colores, en `chrome/JS/` del perfil. Es un módulo
/// (`.sys.mjs`): fx-autoconfig lo corre una sola vez, fuera de las ventanas.
const SCRIPT_NAME: &str = "smooty_recarga.sys.mjs";
const SCRIPT: &str = include_str!("../../assets/zen/smooty_recarga.sys.mjs");
/// Lo que se reemplaza en el script por la carpeta de los colores de Zen.
const SCRIPT_DIR: &str = "\"@SMOOTY_TEMAS_ZEN@\"";

/// Lo que `config.js` de fx-autoconfig carga del perfil.
const LOADER_MARK: &str = "chrome://userchromejs/content/boot.sys.mjs";

const WRONG_PASSWORD: &str = "La contraseña no es correcta.";

/// Cómo está instalado Zen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Install {
    /// Nativo, con la carpeta de datos de Zen (la de `profiles.ini`).
    Native(PathBuf),
    Flatpak,
}

/// Las carpetas de datos de Zen, en el orden en que se buscan: la nueva (XDG) y la de
/// siempre, y las de flatpak.
fn roots(home: &Path) -> [(PathBuf, Install); 4] {
    let native = |dir: PathBuf| (dir.clone(), Install::Native(dir));
    let flatpak = home.join(FLATPAK);
    [
        native(home.join(".config/zen")),
        native(home.join(".zen")),
        (flatpak.join(".zen"), Install::Flatpak),
        (flatpak.join("config/zen"), Install::Flatpak),
    ]
}

/// El perfil con el que arranca Zen según su `profiles.ini`: el `Default=` de la primera
/// sección `[Install…]` o, si no hay, el `[Profile…]` con `Default=1`. Devuelve
/// (ruta, relativa a la carpeta de datos).
fn default_profile(ini: &str) -> Option<(String, bool)> {
    let mut section = "";
    let mut installed: Option<String> = None;
    let mut marked: Option<(String, bool)> = None;
    // El `[Profile…]` que se está leyendo: ruta, relativa, `Default=1`.
    let mut profile: (Option<String>, bool, bool) = (None, true, false);
    let mut flush = |profile: &mut (Option<String>, bool, bool)| {
        if let (Some(path), relative, true) = std::mem::replace(profile, (None, true, false)) {
            marked.get_or_insert((path, relative));
        }
    };
    for line in ini.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            flush(&mut profile);
            section = name;
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if section.starts_with("Install") {
            if key == "Default" && installed.is_none() && !value.is_empty() {
                installed = Some(value.to_string());
            }
        } else if section.starts_with("Profile") {
            match key {
                "Path" => profile.0 = Some(value.to_string()),
                "IsRelative" => profile.1 = value != "0",
                "Default" => profile.2 = value == "1",
                _ => {}
            }
        }
    }
    flush(&mut profile);
    match installed {
        // Firefox la guarda relativa a la carpeta de datos si está adentro.
        Some(path) => {
            let relative = !path.starts_with('/');
            Some((path, relative))
        }
        None => marked,
    }
}

/// El perfil de Zen en uso y cómo está instalado. El perfil tiene que existir.
pub fn find_profile(home: &Path) -> Option<(PathBuf, Install)> {
    roots(home).into_iter().find_map(|(root, install)| {
        let ini = fs::read_to_string(root.join("profiles.ini")).ok()?;
        let (path, relative) = default_profile(&ini)?;
        let profile = if relative {
            root.join(path)
        } else {
            PathBuf::from(path)
        };
        profile.is_dir().then_some((profile, install))
    })
}

/// Si `dir` es la carpeta de instalación de Zen (tiene su `application.ini`).
fn is_zen_dir(dir: &Path) -> bool {
    fs::read_to_string(dir.join("application.ini"))
        .is_ok_and(|ini| ini.lines().any(|line| line.trim().starts_with("Name=Zen")))
}

/// La carpeta de instalación de Zen: la primera que exista de las conocidas o, si no,
/// la del programa `zen-browser` (o `zen`), siguiendo los enlaces.
pub fn install_dir(which: &dyn Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    install_dir_in(&SYSTEM_DIRS.map(Path::new), which)
}

fn install_dir_in(known: &[&Path], which: &dyn Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    let found = known
        .iter()
        .map(|dir| dir.to_path_buf())
        .find(|dir| is_zen_dir(dir));
    found.or_else(|| {
        ["zen-browser", "zen"]
            .into_iter()
            .filter_map(which)
            .filter_map(|bin| Some(fs::canonicalize(bin).ok()?.parent()?.to_path_buf()))
            .find(|dir| is_zen_dir(dir))
    })
}

/// La carpeta de los temas de Smooty.
fn themes_dir(home: &Path) -> PathBuf {
    home.join(".config/smooty/themes")
}

/// La ruta como URL `file://`, con lo que no sea seguro escapado con `%`.
fn file_url(path: &Path) -> String {
    let mut url = String::from("file://");
    for &byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            url.push(byte as char);
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

/// La línea que importa `file` en un CSS del perfil.
fn import(file: &Path) -> String {
    format!("@import url(\"{}\");", file_url(file))
}

/// Si el archivo de `path` tiene una línea igual a `line`.
fn has_line(path: &Path, line: &str) -> bool {
    fs::read_to_string(path).is_ok_and(|text| text.lines().any(|l| l.trim() == line))
}

/// Dónde se escribe `path`: si es un enlace, el archivo al que apunta (así no se rompe
/// un enlace a una carpeta de configuraciones propias).
fn resolved(path: &Path) -> PathBuf {
    let link = fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink());
    match link {
        true => fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()),
        false => path.to_path_buf(),
    }
}

fn failed(path: &Path, e: impl std::fmt::Display) -> String {
    format!(
        "No se pudo preparar el perfil de Zen: {}: {e}",
        path.display()
    )
}

/// Agrega `line` a `path` con `join` (al principio o al final) si no está, con copia
/// fechada antes si el archivo ya existía.
fn add_line(
    path: &Path,
    line: &str,
    join: fn(&str, &str) -> String,
    date: &str,
) -> Result<(), String> {
    let path = resolved(path);
    if has_line(&path, line) {
        return Ok(());
    }
    let old = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(failed(&path, e)),
    };
    backup(&path, date).map_err(|e| failed(&path, e))?;
    write_atomic(&path, join(&old, line).as_bytes()).map_err(|e| failed(&path, e))
}

fn append(old: &str, line: &str) -> String {
    match old {
        "" => format!("{line}\n"),
        _ if old.ends_with('\n') => format!("{old}{line}\n"),
        _ => format!("{old}\n{line}\n"),
    }
}

fn prepend(old: &str, line: &str) -> String {
    match old {
        "" => format!("{line}\n"),
        _ => format!("{line}\n\n{old}"),
    }
}

/// Escribe `bytes` en `path` solo si cambió.
fn write_changed(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(());
    }
    write_atomic(path, bytes).map_err(|e| failed(path, e))
}

/// Deja en `dir` los archivos de `files`. Si la carpeta ya existía con otros (otro
/// cargador o uno viejo), primero la mueve a su copia fechada.
fn sync_dir(dir: &Path, files: &[(&str, &str)], date: &str) -> Result<(), String> {
    let same = |(name, body): &(&str, &str)| {
        fs::read(dir.join(name)).is_ok_and(|old| old == body.as_bytes())
    };
    if files.iter().all(same) {
        return Ok(());
    }
    backup(dir, date).map_err(|e| failed(dir, e))?;
    for (name, body) in files {
        write_changed(&dir.join(name), body.as_bytes())?;
    }
    Ok(())
}

/// El script de recarga, mirando la carpeta de los colores de Zen.
fn script(zen: &Path) -> String {
    let dir = serde_json::Value::from(zen.to_string_lossy()).to_string();
    SCRIPT.replace(SCRIPT_DIR, &dir)
}

/// Prepara el perfil para los colores de Smooty: la opción en `user.js`, el import de
/// `<themes>/zen/userChrome.css` y `userContent.css` al principio de los del perfil, la
/// parte de fx-autoconfig en `chrome/utils/` y el script de recarga en `chrome/JS/`.
/// Se puede repetir: lo que ya está no se toca ni se vuelve a copiar.
pub fn prepare_profile(profile: &Path, themes: &Path, date: &str) -> Result<(), String> {
    let zen = themes.join("zen");
    add_line(&profile.join("user.js"), PREF, append, date)?;
    let chrome = profile.join("chrome");
    for name in ["userChrome.css", "userContent.css"] {
        add_line(&chrome.join(name), &import(&zen.join(name)), prepend, date)?;
    }
    sync_dir(&chrome.join("utils"), &UTILS, date)?;
    write_changed(
        &chrome.join("JS").join(SCRIPT_NAME),
        script(&zen).as_bytes(),
    )
}

/// Si el perfil ya está preparado con [`prepare_profile`].
fn prepared(profile: &Path, themes: &Path) -> bool {
    let zen = themes.join("zen");
    let chrome = profile.join("chrome");
    has_line(&profile.join("user.js"), PREF)
        && ["userChrome.css", "userContent.css"]
            .into_iter()
            .all(|name| has_line(&chrome.join(name), &import(&zen.join(name))))
        && chrome.join("utils/boot.sys.mjs").is_file()
        && chrome.join("JS").join(SCRIPT_NAME).is_file()
}

/// Si el cargador de fx-autoconfig está en la carpeta de instalación `dir`: `config.js`
/// (el que carga `chrome/utils/` del perfil) y `defaults/pref/config-prefs.js`.
pub fn loader_present(dir: &Path) -> bool {
    fs::read_to_string(dir.join("config.js")).is_ok_and(|js| js.contains(LOADER_MARK))
        && dir.join("defaults/pref/config-prefs.js").is_file()
}

fn zen(state: &str, msg: String) -> Event {
    Event::Zen {
        state: state.into(),
        msg,
    }
}

/// Cómo está Zen: `sin_zen`, `flatpak`, `listo`, `falta_cargador` o `nada`.
pub fn status(home: &Path, which: &dyn Fn(&str) -> Option<PathBuf>) -> Event {
    status_at(home, &|| install_dir(which))
}

fn status_at(home: &Path, dir: &dyn Fn() -> Option<PathBuf>) -> Event {
    let state = match find_profile(home) {
        None => "sin_zen",
        Some((_, Install::Flatpak)) => "flatpak",
        Some((profile, _)) if !prepared(&profile, &themes_dir(home)) => "nada",
        Some(_) if dir().is_some_and(|dir| loader_present(&dir)) => "listo",
        Some(_) => "falta_cargador",
    };
    zen(state, String::new())
}

/// Prepara el perfil e instala el cargador con `sudo` (la contraseña va por stdin, y
/// los temporales en `$XDG_RUNTIME_DIR/smooty/zen/`). En flatpak no hace falta `sudo`.
/// Devuelve el estado de [`status`], con el error en `msg` si algo falló.
pub fn install(
    home: &Path,
    password: &Secret,
    which: &dyn Fn(&str) -> Option<PathBuf>,
    sudo: Sudo,
    date: &str,
) -> Event {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|dir| !dir.is_empty())
        .map(|dir| PathBuf::from(dir).join("smooty/zen"));
    install_at(
        home,
        password,
        &|| install_dir(which),
        sudo,
        date,
        runtime.as_deref(),
    )
}

fn install_at(
    home: &Path,
    password: &Secret,
    dir: &dyn Fn() -> Option<PathBuf>,
    sudo: Sudo,
    date: &str,
    tmp: Option<&Path>,
) -> Event {
    let msg = match set_up(home, password, dir, sudo, date, tmp) {
        Ok(()) => String::new(),
        Err(msg) => msg,
    };
    match status_at(home, dir) {
        Event::Zen { state, .. } => zen(&state, msg),
        other => other,
    }
}

fn set_up(
    home: &Path,
    password: &Secret,
    dir: &dyn Fn() -> Option<PathBuf>,
    sudo: Sudo,
    date: &str,
    tmp: Option<&Path>,
) -> Result<(), String> {
    let Some((profile, install)) = find_profile(home) else {
        return Ok(());
    };
    prepare_profile(&profile, &themes_dir(home), date)?;
    if install == Install::Flatpak {
        return Ok(());
    }
    let dir = dir().ok_or("No se encontró la carpeta de instalación de Zen.")?;
    put_loader(&dir, password, sudo, date, tmp)
}

/// Lo que se le dice a la persona cuando `sudo` falla, sin la contraseña.
fn explain(err: &str, password: &str) -> String {
    let lower = err.to_lowercase();
    let wrong = [
        "incorrect password",
        "sorry",
        "lo siento",
        "contraseña incorrect",
    ];
    if wrong.iter().any(|word| lower.contains(word)) {
        return WRONG_PASSWORD.into();
    }
    let err = match password {
        "" => err.trim().to_string(),
        _ => err.replace(password, "***").trim().to_string(),
    };
    loader_failed(err)
}

fn loader_failed(why: impl std::fmt::Display) -> String {
    format!("No se pudo instalar el cargador: {why}")
}

fn arg(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| loader_failed(format!("ruta no válida: {}", path.display())))
}

/// Copia a la carpeta de instalación los archivos del cargador que falten o sean otros,
/// con copia fechada de los que reemplaza. Cada paso es un `sudo -S -k` aparte, con la
/// contraseña por stdin; con la contraseña mala para en el primero.
fn put_loader(
    dir: &Path,
    password: &Secret,
    sudo: Sudo,
    date: &str,
    tmp: Option<&Path>,
) -> Result<(), String> {
    let pending: Vec<_> = LOADER
        .iter()
        .filter(|(rel, body)| fs::read(dir.join(rel)).ok().as_deref() != Some(body.as_bytes()))
        .collect();
    if pending.is_empty() {
        return Ok(());
    }
    let tmp = tmp.ok_or_else(|| loader_failed("falta XDG_RUNTIME_DIR."))?;
    // Solo de la persona: nadie más puede cambiar lo que `sudo` va a copiar.
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(tmp)
        .and_then(|()| fs::set_permissions(tmp, fs::Permissions::from_mode(0o700)))
        .map_err(loader_failed)?;

    let mut input = Vec::with_capacity(password.0.len() + 1);
    input.extend_from_slice(password.0.as_bytes());
    input.push(b'\n');
    let mut temps = Vec::new();
    let run = |cmd: &[&str]| -> Result<(), String> {
        let args: Vec<&str> = ["-S", "-k", "-p", ""].iter().chain(cmd).copied().collect();
        sudo(&args, &input)
            .map(drop)
            .map_err(|e| explain(&e.to_string(), &password.0))
    };
    let result = (|| {
        for (rel, body) in pending {
            let dest = dir.join(rel);
            let name = dest.file_name().unwrap_or_default();
            let src = tmp.join(name);
            temps.push(src.clone());
            write_atomic(&src, body.as_bytes()).map_err(loader_failed)?;
            if fs::symlink_metadata(&dest).is_ok() {
                let copy = backup_name(&dest, date);
                run(&["cp", "-p", arg(&dest)?, arg(&copy)?])?;
            }
            run(&["install", "-Dm644", arg(&src)?, arg(&dest)?])?;
        }
        Ok(())
    })();
    for temp in temps {
        let _ = fs::remove_file(temp);
    }
    // Que la contraseña no quede en la memoria que se libera.
    input.fill(0);
    std::hint::black_box(&input);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::os::unix::fs::symlink;
    use std::process::Command;

    const DATE: &str = "2026-12-23";
    const CLAVE: &str = "mi clave secreta";

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    fn state(event: &Event) -> (&str, &str) {
        match event {
            Event::Zen { state, msg } => (state, msg),
            other => panic!("se esperaba zen: {other:?}"),
        }
    }

    /// Copias fechadas que hay en la carpeta de `path`.
    fn backups(path: &Path) -> Vec<PathBuf> {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let mut found: Vec<PathBuf> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with(&format!("{name}.bak-"))
            })
            .collect();
        found.sort();
        found
    }

    /// Un perfil nativo en `~/.zen` que Zen marca con `Default=1`.
    fn native_profile(home: &Path) -> PathBuf {
        write(
            &home.join(".zen/profiles.ini"),
            "[Profile0]\nName=Default (release)\nIsRelative=1\nPath=Profiles/abc.default\nDefault=1\n",
        );
        let profile = home.join(".zen/Profiles/abc.default");
        fs::create_dir_all(&profile).unwrap();
        profile
    }

    /// Una carpeta de instalación de Zen (vacía o con el cargador).
    fn zen_dir(root: &Path, loader: bool) -> PathBuf {
        let dir = root.join("zen-browser");
        write(
            &dir.join("application.ini"),
            "[App]\nVendor=Zen\nName=Zen\n",
        );
        if loader {
            for (rel, body) in LOADER {
                write(&dir.join(rel), body);
            }
        }
        dir
    }

    fn no_sudo(_: &[&str], _: &[u8]) -> io::Result<Vec<u8>> {
        panic!("no tenía que llamar a sudo")
    }

    #[test]
    fn profile_from_install_section() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        write(
            &home.join(".zen/profiles.ini"),
            "[Profile1]\nName=otro\nIsRelative=1\nPath=Profiles/otro\nDefault=1\n\n\
             [Profile0]\nName=Default (release)\nIsRelative=1\nPath=Profiles/abc.Default (release)\n\n\
             [Install6ED35B3CA1B3A5B]\nDefault=Profiles/abc.Default (release)\nLocked=1\n\n\
             [Install0000]\nDefault=Profiles/otro\n\n\
             [General]\nStartWithLastProfile=1\nVersion=2\n",
        );
        fs::create_dir_all(home.join(".zen/Profiles/otro")).unwrap();
        fs::create_dir_all(home.join(".zen/Profiles/abc.Default (release)")).unwrap();
        assert_eq!(
            find_profile(home),
            Some((
                home.join(".zen/Profiles/abc.Default (release)"),
                Install::Native(home.join(".zen"))
            ))
        );
    }

    #[test]
    fn profile_from_default_flag() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let elsewhere = home.join("perfiles/mio");
        fs::create_dir_all(&elsewhere).unwrap();
        fs::create_dir_all(home.join(".zen/Profiles/viejo")).unwrap();
        // Sin `[Install…]`: el de `Default=1`, con su ruta absoluta (`IsRelative=0`).
        write(
            &home.join(".zen/profiles.ini"),
            &format!(
                "[Profile0]\r\nName=viejo\r\nIsRelative=1\r\nPath=Profiles/viejo\r\n\r\n\
                 [Profile1]\r\nName=mio\r\nIsRelative=0\r\nPath={}\r\nDefault=1\r\n",
                elsewhere.display()
            ),
        );
        assert_eq!(
            find_profile(home),
            Some((elsewhere, Install::Native(home.join(".zen"))))
        );
    }

    #[test]
    fn xdg_profile_dir_comes_first() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        native_profile(home);
        write(
            &home.join(".config/zen/profiles.ini"),
            "[Install1]\nDefault=Profiles/nuevo\n",
        );
        fs::create_dir_all(home.join(".config/zen/Profiles/nuevo")).unwrap();
        assert_eq!(
            find_profile(home),
            Some((
                home.join(".config/zen/Profiles/nuevo"),
                Install::Native(home.join(".config/zen"))
            ))
        );
    }

    #[test]
    fn profile_must_exist() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        write(
            &home.join(".zen/profiles.ini"),
            "[Install1]\nDefault=Profiles/borrado\n",
        );
        assert_eq!(find_profile(home), None);
        assert_eq!(state(&status(home, &|_| None)), ("sin_zen", ""));
    }

    #[test]
    fn flatpak_profile() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let root = home.join(".var/app/app.zen_browser.zen/.zen");
        write(
            &root.join("profiles.ini"),
            "[Profile0]\nName=x\nIsRelative=1\nPath=x.default\nDefault=1\n",
        );
        fs::create_dir_all(root.join("x.default")).unwrap();
        assert_eq!(
            find_profile(home),
            Some((root.join("x.default"), Install::Flatpak))
        );
        assert_eq!(state(&status(home, &|_| None)), ("flatpak", ""));
    }

    #[test]
    fn prepare_profile_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("perfil");
        let themes = dir.path().join("mis temas");
        write(&profile.join("user.js"), "user_pref(\"a\", 1);");
        write(
            &profile.join("chrome/userChrome.css"),
            "#nav-bar { color: red; }\n",
        );

        prepare_profile(&profile, &themes, DATE).unwrap();
        prepare_profile(&profile, &themes, DATE).unwrap();

        let user = read(&profile.join("user.js"));
        assert_eq!(user, format!("user_pref(\"a\", 1);\n{PREF}\n"));
        let chrome = read(&profile.join("chrome/userChrome.css"));
        let line = format!(
            "@import url(\"file://{}/mis%20temas/zen/userChrome.css\");",
            dir.path().display()
        );
        assert_eq!(chrome, format!("{line}\n\n#nav-bar {{ color: red; }}\n"));
        let content = read(&profile.join("chrome/userContent.css"));
        assert_eq!(
            content,
            format!(
                "@import url(\"file://{}/mis%20temas/zen/userContent.css\");\n",
                dir.path().display()
            )
        );

        // Una sola copia de lo que había; de lo que no existía, ninguna.
        let copies = backups(&profile.join("user.js"));
        assert_eq!(copies, [profile.join("user.js.bak-2026-12-23")]);
        assert_eq!(read(&copies[0]), "user_pref(\"a\", 1);");
        let copies = backups(&profile.join("chrome/userChrome.css"));
        assert_eq!(
            copies,
            [profile.join("chrome/userChrome.css.bak-2026-12-23")]
        );
        assert_eq!(read(&copies[0]), "#nav-bar { color: red; }\n");
        assert_eq!(
            backups(&profile.join("chrome/userContent.css")),
            Vec::<PathBuf>::new()
        );
        assert_eq!(
            backups(&profile.join("chrome/utils")),
            Vec::<PathBuf>::new()
        );

        for (name, body) in UTILS {
            assert_eq!(
                read(&profile.join("chrome/utils").join(name)),
                body,
                "{name}"
            );
        }
        let script = read(&profile.join("chrome/JS/smooty_recarga.sys.mjs"));
        assert!(!script.contains("@SMOOTY_TEMAS_ZEN@"), "{script}");
        assert!(
            script.contains(&format!(
                "const CARPETA = \"{}\";",
                themes.join("zen").display()
            )),
            "{script}"
        );
        assert!(prepared(&profile, &themes));
    }

    #[test]
    fn prepare_profile_writes_through_links() {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("perfil");
        let dotfiles = dir.path().join("dotfiles/userChrome.css");
        write(&dotfiles, "/* mío */\n");
        fs::create_dir_all(profile.join("chrome")).unwrap();
        symlink(&dotfiles, profile.join("chrome/userChrome.css")).unwrap();

        prepare_profile(&profile, &dir.path().join("t"), DATE).unwrap();

        assert!(
            fs::symlink_metadata(profile.join("chrome/userChrome.css"))
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(read(&dotfiles).starts_with("@import url(\"file://"));
        assert!(read(&dotfiles).ends_with("\n\n/* mío */\n"));
        assert_eq!(read(&backups(&dotfiles)[0]), "/* mío */\n");
    }

    #[test]
    fn prepare_profile_backs_up_other_utils() {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("perfil");
        write(
            &profile.join("chrome/utils/boot.sys.mjs"),
            "// otro cargador\n",
        );
        write(&profile.join("chrome/utils/propio.mjs"), "// mío\n");

        prepare_profile(&profile, &dir.path().join("t"), DATE).unwrap();

        let old = profile.join("chrome/utils.bak-2026-12-23");
        assert_eq!(read(&old.join("boot.sys.mjs")), "// otro cargador\n");
        assert_eq!(read(&old.join("propio.mjs")), "// mío\n");
        for (name, body) in UTILS {
            assert_eq!(
                read(&profile.join("chrome/utils").join(name)),
                body,
                "{name}"
            );
        }
    }

    #[test]
    fn status_states() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let none = |_: &str| None;
        assert_eq!(state(&status(home, &none)), ("sin_zen", ""));

        let profile = native_profile(home);
        let dir = zen_dir(home, true);
        let found = || Some(dir.clone());
        assert_eq!(state(&status_at(home, &found)), ("nada", ""));

        prepare_profile(&profile, &themes_dir(home), DATE).unwrap();
        assert_eq!(state(&status_at(home, &found)), ("listo", ""));
        assert_eq!(state(&status_at(home, &|| None)), ("falta_cargador", ""));
    }

    #[test]
    fn missing_loader_is_reported() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let profile = native_profile(home);
        prepare_profile(&profile, &themes_dir(home), DATE).unwrap();
        let dir = zen_dir(home, true);
        assert!(loader_present(&dir));

        // Una actualización de Zen borró `config.js`.
        fs::remove_file(dir.join("config.js")).unwrap();
        assert!(!loader_present(&dir));
        let found = || Some(dir.clone());
        assert_eq!(state(&status_at(home, &found)), ("falta_cargador", ""));

        // Otro `config.js` (no el de fx-autoconfig) tampoco carga los scripts.
        write(
            &dir.join("config.js"),
            "// skip 1st line\nlockPref(\"a\", 1);\n",
        );
        assert!(!loader_present(&dir));
    }

    #[test]
    fn flatpak_skips_sudo() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let root = home.join(".var/app/app.zen_browser.zen/.zen");
        write(
            &root.join("profiles.ini"),
            "[Install1]\nDefault=x.default\n",
        );
        fs::create_dir_all(root.join("x.default")).unwrap();
        let calls = RefCell::new(0);
        let sudo = |_: &[&str], _: &[u8]| -> io::Result<Vec<u8>> {
            *calls.borrow_mut() += 1;
            Ok(Vec::new())
        };

        let event = install(home, &Secret(CLAVE.into()), &|_| None, &sudo, DATE);

        assert_eq!(state(&event), ("flatpak", ""));
        assert_eq!(*calls.borrow(), 0);
        assert!(prepared(&root.join("x.default"), &themes_dir(home)));
    }

    #[test]
    fn wrong_password_message() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        native_profile(home);
        let dir = zen_dir(home, false);
        let runtime = home.join("run");
        let calls = RefCell::new(0);
        let sudo = |_: &[&str], _: &[u8]| -> io::Result<Vec<u8>> {
            *calls.borrow_mut() += 1;
            Err(io::Error::other(
                "Sorry, try again.\nsudo: no password was provided\nsudo: 1 incorrect password attempt",
            ))
        };

        let found = || Some(dir.clone());
        let event = install_at(
            home,
            &Secret("mala".into()),
            &found,
            &sudo,
            DATE,
            Some(&runtime),
        );

        assert_eq!(
            state(&event),
            ("falta_cargador", "La contraseña no es correcta.")
        );
        // Con la contraseña mala no se sigue probando.
        assert_eq!(*calls.borrow(), 1);
        assert!(!dir.join("config.js").exists());
        // Los temporales no quedan.
        assert_eq!(fs::read_dir(runtime).unwrap().count(), 0);
    }

    #[test]
    fn wrong_password_in_spanish() {
        assert_eq!(
            explain(
                "Lo siento, pruebe otra vez.\nsudo: 1 intento de contraseña incorrecto",
                CLAVE
            ),
            "La contraseña no es correcta."
        );
    }

    #[test]
    fn password_never_in_errors() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        native_profile(home);
        let dir = zen_dir(home, false);
        // Devuelve como error todo lo que recibió por stdin.
        let sudo = |_: &[&str], input: &[u8]| -> io::Result<Vec<u8>> {
            Err(io::Error::other(format!(
                "sudo: algo falló con {}",
                String::from_utf8_lossy(input)
            )))
        };

        let found = || Some(dir.clone());
        let event = install_at(
            home,
            &Secret(CLAVE.into()),
            &found,
            &sudo,
            DATE,
            Some(&home.join("run")),
        );

        let (state, msg) = state(&event);
        assert_eq!(state, "falta_cargador");
        assert_eq!(
            msg,
            "No se pudo instalar el cargador: sudo: algo falló con ***"
        );
        assert!(!format!("{event:?}").contains(CLAVE));
        assert!(!serde_json::to_string(&event).unwrap().contains(CLAVE));
    }

    #[test]
    fn install_puts_loader_with_backup() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let profile = native_profile(home);
        let dir = zen_dir(home, false);
        write(&dir.join("config.js"), "// skip 1st line\n// el de antes\n");
        let runtime = home.join("run");
        let calls = RefCell::new(Vec::new());
        // Corre de verdad lo que le piden (todo queda dentro de `home`).
        let sudo = |args: &[&str], input: &[u8]| -> io::Result<Vec<u8>> {
            assert_eq!(&args[..4], ["-S", "-k", "-p", ""]);
            assert_eq!(input, format!("{CLAVE}\n").as_bytes());
            calls.borrow_mut().push(args[4..].join(" "));
            let out = Command::new(args[4]).args(&args[5..]).output()?;
            assert!(out.status.success(), "{args:?}");
            Ok(out.stdout)
        };
        let found = || Some(dir.clone());

        let event = install_at(
            home,
            &Secret(CLAVE.into()),
            &found,
            &sudo,
            DATE,
            Some(&runtime),
        );

        assert_eq!(state(&event), ("listo", ""));
        let tmp = runtime.display();
        let zen = dir.display();
        assert_eq!(
            *calls.borrow(),
            [
                format!("cp -p {zen}/config.js {zen}/config.js.bak-2026-12-23"),
                format!("install -Dm644 {tmp}/config.js {zen}/config.js"),
                format!("install -Dm644 {tmp}/config-prefs.js {zen}/defaults/pref/config-prefs.js"),
            ]
        );
        assert_eq!(
            read(&dir.join("config.js.bak-2026-12-23")),
            "// skip 1st line\n// el de antes\n"
        );
        for (rel, body) in LOADER {
            assert_eq!(read(&dir.join(rel)), body, "{rel}");
        }
        assert!(prepared(&profile, &themes_dir(home)));
        assert_eq!(fs::read_dir(&runtime).unwrap().count(), 0);

        // Con todo en su lugar, no hace falta sudo.
        let event = install_at(
            home,
            &Secret(CLAVE.into()),
            &found,
            &no_sudo,
            DATE,
            Some(&runtime),
        );
        assert_eq!(state(&event), ("listo", ""));
    }

    #[test]
    fn install_needs_runtime_dir() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        native_profile(home);
        let dir = zen_dir(home, false);
        let found = || Some(dir.clone());
        let event = install_at(home, &Secret(CLAVE.into()), &found, &no_sudo, DATE, None);
        assert_eq!(
            state(&event),
            (
                "falta_cargador",
                "No se pudo instalar el cargador: falta XDG_RUNTIME_DIR."
            )
        );
    }

    #[test]
    fn install_without_zen_dir() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        native_profile(home);
        let event = install_at(home, &Secret(CLAVE.into()), &|| None, &no_sudo, DATE, None);
        assert_eq!(
            state(&event),
            (
                "falta_cargador",
                "No se encontró la carpeta de instalación de Zen."
            )
        );
    }

    #[test]
    fn install_dir_follows_links() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        let dir = zen_dir(root, false);
        write(&dir.join("zen-bin"), "");
        fs::create_dir_all(root.join("bin")).unwrap();
        symlink(dir.join("zen-bin"), root.join("bin/zen-browser")).unwrap();
        let bin = root.join("bin/zen-browser");
        let which = |prog: &str| (prog == "zen-browser").then(|| bin.clone());

        let missing = root.join("no-existe");
        assert_eq!(
            install_dir_in(&[missing.as_path()], &which),
            Some(fs::canonicalize(&dir).unwrap())
        );
        // Una de las carpetas conocidas va antes.
        let other = zen_dir(&root.join("opt"), false);
        assert_eq!(
            install_dir_in(&[missing.as_path(), other.as_path()], &which),
            Some(other)
        );
    }

    #[test]
    fn install_dir_needs_zen_application_ini() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        // Un guion en /usr/bin que llama a Zen: su carpeta no es la de Zen.
        write(
            &root.join("bin/zen-browser"),
            "#!/bin/sh\nexec /opt/zen/zen-bin \"$@\"\n",
        );
        let bin = root.join("bin/zen-browser");
        let which = |_: &str| Some(bin.clone());
        assert_eq!(install_dir_in(&[], &which), None);
    }
}
