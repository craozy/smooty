//! Zen con los colores de Smooty en vivo.
//!
//! Se prepara el perfil que Zen usa al arrancar (la opción que deja leer CSS propio y las
//! del primer arranque, el import de los colores de Smooty en `userChrome.css` y
//! `userContent.css`, y la mitad de fx-autoconfig que va en el perfil con el script que
//! recarga los colores) y, con `sudo`, la otra mitad de fx-autoconfig en la carpeta de
//! instalación de Zen. Lo que se reemplaza se copia antes con fecha. La contraseña va
//! solo por la entrada de `sudo`: no se guarda y nunca sale en un mensaje. En flatpak no
//! hay `sudo` ni recarga: Zen no ve `~/.config`, así que los colores van en
//! `chrome/smooty/` del perfil (los escriben los temas, ver [`flatpak_colors`]) y se ven
//! al reabrirlo.

use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

use crate::proto::{Event, Secret};
use crate::sys::Sudo;
use crate::sys::files::{self, backup, backup_name, write_atomic};

/// La opción que deja a Zen leer `userChrome.css` y `userContent.css`.
const PREF: &str = r#"user_pref("toolkit.legacyUserProfileCustomizations.stylesheets", true);"#;

/// Las opciones de `user.js` para el primer arranque (nombre, valor): sin la bienvenida
/// de Zen, sin sus botones de ventana (cerrar, minimizar…) y sin la página de novedades.
/// Si la persona ya eligió alguna en `user.js`, queda la suya.
const FIRST_RUN: [(&str, &str); 3] = [
    ("zen.welcome-screen.seen", "true"),
    ("zen.view.experimental-no-window-controls", "true"),
    ("browser.startup.homepage_override.mstone", "\"ignore\""),
];

/// Dónde guarda sus datos Zen instalado como flatpak, dentro de la carpeta personal.
const FLATPAK: &str = ".var/app/app.zen_browser.zen";

/// En flatpak, la carpeta de `chrome/` del perfil donde van los colores: el flatpak de
/// Zen no ve `~/.config`.
const PROFILE_COLORS: &str = "smooty";

const CSS: [&str; 2] = ["userChrome.css", "userContent.css"];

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

/// La carpeta de configuración de la persona según `env`: `$XDG_CONFIG_HOME` si es una
/// ruta absoluta y, si no, `~/.config`. Ahí busca Zen nativo su carpeta de datos cuando
/// no existe `~/.zen`.
pub fn config_home(env: &crate::compositor::Env, home: &Path) -> PathBuf {
    env.get("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .unwrap_or_else(|| home.join(".config"))
}

/// Las carpetas de datos de Zen, en el orden en que se buscan: la nueva (XDG, en
/// `config`, ver [`config_home`]) y la de siempre, y las de flatpak.
fn roots(home: &Path, config: &Path) -> [(PathBuf, Install); 4] {
    let native = |dir: PathBuf| (dir.clone(), Install::Native(dir));
    let flatpak = home.join(FLATPAK);
    [
        native(config.join("zen")),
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
pub fn find_profile(home: &Path, config: &Path) -> Option<(PathBuf, Install)> {
    roots(home, config).into_iter().find_map(|(root, install)| {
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

/// Un nombre al azar para la carpeta de un perfil: 8 letras minúsculas y números, como
/// los que arma Firefox.
pub fn profile_name() -> String {
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut bytes = [0u8; 8];
    let random = fs::File::open("/dev/urandom")
        .and_then(|mut file| io::Read::read_exact(&mut file, &mut bytes));
    if random.is_err() {
        // Sin `/dev/urandom`, la hora y el proceso alcanzan para no repetir.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let seed = nanos ^ (u128::from(std::process::id()) << 64);
        bytes = (seed as u64).to_le_bytes();
    }
    bytes
        .iter()
        .map(|b| CHARS[usize::from(*b) % CHARS.len()] as char)
        .collect()
}

/// Crea el perfil de Zen antes de su primer arranque, si no tiene ninguno (ni
/// `~/.zen/profiles.ini` ni `<config>/zen/profiles.ini`): `profiles.ini` con un solo
/// perfil, `<name>.default`, y en su carpeta un `compatibility.ini` sin `LastPlatformDir`,
/// así Zen lo toma como suyo en vez de crear otro. Va en `~/.zen` si esa carpeta existe
/// (Zen la usa antes que la de XDG) y si no en `<config>/zen` (`config` es la de
/// [`config_home`]); las carpetas que crea
/// son `0700`, como las de Firefox. Devuelve el perfil
/// creado, o `None` si ya había uno.
pub fn create_profile(home: &Path, config: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    let (xdg, old) = (config.join("zen"), home.join(".zen"));
    if [&xdg, &old]
        .iter()
        .any(|root| root.join("profiles.ini").exists())
    {
        return Ok(None);
    }
    let root = if old.is_dir() { old } else { xdg };
    let dir = format!("{name}.default");
    let profile = root.join(&dir);
    let fail = |path: &Path, e: io::Error| failed(path, e);
    // Como Firefox: las carpetas que se crean, solo de la persona (0700).
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&profile)
        .map_err(|e| fail(&profile, e))?;
    let compat = profile.join("compatibility.ini");
    write_atomic(&compat, b"[Compatibility]\n").map_err(|e| fail(&compat, e))?;
    let ini = format!(
        "[Profile0]\nName=default\nIsRelative=1\nPath={dir}\nDefault=1\n\n\
         [General]\nStartWithLastProfile=1\nVersion=2\n"
    );
    let path = root.join("profiles.ini");
    write_atomic(&path, ini.as_bytes()).map_err(|e| fail(&path, e))?;
    Ok(Some(profile))
}

/// Prepara sin `sudo` el perfil de Zen que haya, nativo o flatpak (ver [`prepare_profile`];
/// en flatpak, con los colores dentro del perfil). Devuelve el perfil, o `None` si no hay.
pub fn prepare_found(home: &Path, config: &Path, date: &str) -> Result<Option<PathBuf>, String> {
    let Some((profile, install)) = find_profile(home, config) else {
        return Ok(None);
    };
    let colors = match install {
        Install::Native(_) => Colors::Themes(colors_dir(home)),
        Install::Flatpak => Colors::Profile,
    };
    prepare(&profile, &colors, date)?;
    Ok(Some(profile))
}

/// Si `dir` es la carpeta de instalación de Zen: tiene su `application.ini` y es de
/// `root` (`owner`) sin permiso de escritura para los demás. Una carpeta de Zen que
/// es de la persona (Zen bajado a su carpeta personal) no se acepta: con `sudo`
/// quedarían archivos de `root` adentro, y la sección Apps solo ofrece instalar con
/// contraseña.
fn is_zen_dir(dir: &Path, owner: u32) -> bool {
    let safe = fs::metadata(dir).is_ok_and(|m| m.uid() == owner && m.mode() & 0o022 == 0);
    safe && fs::read_to_string(dir.join("application.ini"))
        .is_ok_and(|ini| ini.lines().any(|line| line.trim() == "Name=Zen"))
}

/// La carpeta de instalación de Zen: la primera que exista de las conocidas o, si no,
/// la del programa `zen-browser` (o `zen`), siguiendo los enlaces. Tiene que ser de
/// `root` y no poder escribirla nadie más.
pub fn install_dir(which: &dyn Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    install_dir_in(&SYSTEM_DIRS.map(Path::new), which, 0)
}

fn install_dir_in(
    known: &[&Path],
    which: &dyn Fn(&str) -> Option<PathBuf>,
    owner: u32,
) -> Option<PathBuf> {
    let found = known
        .iter()
        .map(|dir| dir.to_path_buf())
        .find(|dir| is_zen_dir(dir, owner));
    found.or_else(|| {
        ["zen-browser", "zen"]
            .into_iter()
            .filter_map(which)
            .filter_map(|bin| Some(fs::canonicalize(bin).ok()?.parent()?.to_path_buf()))
            .find(|dir| is_zen_dir(dir, owner))
    })
}

/// La carpeta de los temas de Smooty.
fn themes_dir(home: &Path) -> PathBuf {
    home.join(".config/smooty/themes")
}

/// Donde los temas dejan los colores de Zen.
fn colors_dir(home: &Path) -> PathBuf {
    themes_dir(home).join("zen")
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

/// Dónde lee el perfil los colores de Smooty.
enum Colors {
    /// En `<themes>/zen/`, importados con `file://`.
    Themes(PathBuf),
    /// En `chrome/smooty/` del perfil, importados con una ruta relativa (flatpak).
    Profile,
}

impl Colors {
    /// La línea que importa los colores de `name` en el CSS del perfil del mismo nombre.
    fn import(&self, name: &str) -> String {
        let url = match self {
            Colors::Themes(zen) => file_url(&zen.join(name)),
            Colors::Profile => format!("{PROFILE_COLORS}/{name}"),
        };
        format!("@import url(\"{url}\");")
    }

    /// La carpeta de los colores, para el script de recarga.
    fn dir(&self, profile: &Path) -> PathBuf {
        match self {
            Colors::Themes(zen) => zen.clone(),
            Colors::Profile => profile.join("chrome").join(PROFILE_COLORS),
        }
    }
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
    let missing = |old: &str| match old.lines().any(|l| l.trim() == line) {
        true => Vec::new(),
        false => vec![line.to_string()],
    };
    add_lines(path, missing, join, date)
}

/// Agrega a `path` con `join` las líneas que `missing` dice que faltan en el texto de
/// ahora, juntas y con una sola copia fechada antes si el archivo ya existía.
fn add_lines(
    path: &Path,
    missing: impl FnOnce(&str) -> Vec<String>,
    join: fn(&str, &str) -> String,
    date: &str,
) -> Result<(), String> {
    let path = resolved(path);
    let old = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(failed(&path, e)),
    };
    let lines = missing(&old);
    if lines.is_empty() {
        return Ok(());
    }
    backup(&path, date).map_err(|e| failed(&path, e))?;
    write_atomic(&path, join(&old, &lines.join("\n")).as_bytes()).map_err(|e| failed(&path, e))
}

/// Lo que le falta a `user.js` (su texto es `old`): la opción del CSS si no está tal
/// cual, y las del primer arranque que la persona no eligió.
fn missing_prefs(old: &str) -> Vec<String> {
    let mut lines = Vec::new();
    if !old.lines().any(|l| l.trim() == PREF) {
        lines.push(PREF.to_string());
    }
    for (name, value) in FIRST_RUN {
        if !old.lines().any(|line| pref_name(line) == Some(name)) {
            lines.push(format!("user_pref(\"{name}\", {value});"));
        }
    }
    lines
}

/// El nombre de la opción de una línea `user_pref("nombre", …)` de `user.js`, con los
/// espacios que sean (`user_pref\s*\(\s*"nombre"`).
fn pref_name(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix("user_pref")?;
    let rest = rest.trim_start().strip_prefix('(')?;
    let rest = rest.trim_start().strip_prefix('"')?;
    rest.split_once('"').map(|(name, _)| name)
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

/// Prepara el perfil para los colores de Smooty: las opciones en `user.js` (ver
/// [`FIRST_RUN`]), el import de
/// `<themes>/zen/userChrome.css` y `userContent.css` al principio de los del perfil, la
/// parte de fx-autoconfig en `chrome/utils/` y el script de recarga en `chrome/JS/`.
/// Se puede repetir: lo que ya está no se toca ni se vuelve a copiar.
pub fn prepare_profile(profile: &Path, themes: &Path, date: &str) -> Result<(), String> {
    prepare(profile, &Colors::Themes(themes.join("zen")), date)
}

fn prepare(profile: &Path, colors: &Colors, date: &str) -> Result<(), String> {
    add_lines(&profile.join("user.js"), missing_prefs, append, date)?;
    let chrome = profile.join("chrome");
    for name in CSS {
        add_line(&chrome.join(name), &colors.import(name), prepend, date)?;
    }
    sync_dir(&chrome.join("utils"), &UTILS, date)?;
    write_changed(
        &chrome.join("JS").join(SCRIPT_NAME),
        script(&colors.dir(profile)).as_bytes(),
    )
}

/// Si el perfil ya está preparado con [`prepare`].
fn prepared(profile: &Path, colors: &Colors) -> bool {
    let chrome = profile.join("chrome");
    has_line(&profile.join("user.js"), PREF)
        && CSS
            .into_iter()
            .all(|name| has_line(&chrome.join(name), &colors.import(name)))
        && chrome.join("utils/boot.sys.mjs").is_file()
        && chrome.join("JS").join(SCRIPT_NAME).is_file()
}

/// Si hay un perfil de Zen (nativo o flatpak) todavía sin preparar.
pub fn needs_prepare(home: &Path, config: &Path) -> bool {
    match find_profile(home, config) {
        Some((profile, Install::Native(_))) => {
            !prepared(&profile, &Colors::Themes(colors_dir(home)))
        }
        Some((profile, Install::Flatpak)) => !prepared(&profile, &Colors::Profile),
        None => false,
    }
}

/// En flatpak, la carpeta del perfil donde van los colores de Zen, si el perfil ya está
/// preparado: los temas escriben ahí una copia de `<themes>/zen/` en cada cambio. Zen
/// la lee al abrirse (sin el cargador, el flatpak no recarga en vivo).
pub fn flatpak_colors(home: &Path, config: &Path) -> Option<PathBuf> {
    match find_profile(home, config)? {
        (profile, Install::Flatpak) if prepared(&profile, &Colors::Profile) => {
            Some(Colors::Profile.dir(&profile))
        }
        _ => None,
    }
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
pub fn status(home: &Path, config: &Path, which: &dyn Fn(&str) -> Option<PathBuf>) -> Event {
    status_at(home, config, &|| install_dir(which))
}

fn status_at(home: &Path, config: &Path, dir: &dyn Fn() -> Option<PathBuf>) -> Event {
    let state = match find_profile(home, config) {
        None => "sin_zen",
        Some((_, Install::Flatpak)) => "flatpak",
        Some((profile, _)) if !prepared(&profile, &Colors::Themes(colors_dir(home))) => "nada",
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
    config: &Path,
    password: &Secret,
    which: &dyn Fn(&str) -> Option<PathBuf>,
    sudo: Sudo,
    date: &str,
) -> Event {
    install_at(
        home,
        config,
        password,
        &|| install_dir(which),
        sudo,
        date,
        &|| files::private_runtime_dir("zen"),
    )
}

/// La carpeta de los temporales que copia `sudo`: solo de la persona (ver
/// [`files::private_runtime_dir`]).
type TempDir<'a> = &'a dyn Fn() -> io::Result<PathBuf>;

fn install_at(
    home: &Path,
    config: &Path,
    password: &Secret,
    dir: &dyn Fn() -> Option<PathBuf>,
    sudo: Sudo,
    date: &str,
    tmp: TempDir,
) -> Event {
    let msg = match set_up(home, config, password, dir, sudo, date, tmp) {
        Ok(()) => String::new(),
        Err(msg) => msg,
    };
    match status_at(home, config, dir) {
        Event::Zen { state, .. } => zen(&state, msg),
        other => other,
    }
}

fn set_up(
    home: &Path,
    config: &Path,
    password: &Secret,
    dir: &dyn Fn() -> Option<PathBuf>,
    sudo: Sudo,
    date: &str,
    tmp: TempDir,
) -> Result<(), String> {
    let Some((profile, install)) = find_profile(home, config) else {
        return Ok(());
    };
    if install == Install::Flatpak {
        return prepare(&profile, &Colors::Profile, date);
    }
    prepare_profile(&profile, &themes_dir(home), date)?;
    let dir = dir().ok_or("No se encontró la carpeta de instalación de Zen.")?;
    put_loader(&dir, password, sudo, date, tmp)
}

/// Las políticas que trae el paquete de Zen, dentro de su carpeta de instalación.
const POLICIES: &str = "distribution/policies.json";

/// La carpeta de configuración del sistema de Zen (`SysConfD`: `/etc/` y el nombre de la
/// app en minúsculas). Si existe `policies/policies.json` ahí, Zen lee ese en vez del de
/// su carpeta de instalación, y una actualización del paquete no lo pisa.
pub const SYSTEM_CONFIG: &str = "/etc/zen";
const SYSTEM_POLICIES: &str = "policies/policies.json";

/// La extensión de Bitwarden en addons.mozilla.org.
const BITWARDEN_ID: &str = "{446900e4-71c2-419f-a6a7-df9c091e268b}";
const BITWARDEN_URL: &str =
    "https://addons.mozilla.org/firefox/downloads/latest/bitwarden-password-manager/latest.xpi";

fn bad_policies(why: impl std::fmt::Display) -> String {
    format!("No se tocaron las políticas de Zen (policies.json): {why}")
}

/// El JSON de un `policies.json`; vacío, un objeto vacío. `Err` si no se entiende.
fn parse_policies(text: &str) -> Result<serde_json::Value, String> {
    match text.trim() {
        "" => Ok(serde_json::Value::Object(serde_json::Map::new())),
        text => serde_json::from_str(text).map_err(bad_policies),
    }
}

/// `value[key]` como objeto: si no está, uno vacío; si es otra cosa, `Err`.
fn object_at<'a>(
    value: &'a mut serde_json::Value,
    key: &str,
) -> Result<&'a mut serde_json::Map<String, serde_json::Value>, String> {
    use serde_json::Value;
    let entry = &mut value[key];
    if entry.is_null() {
        *entry = Value::Object(serde_json::Map::new());
    }
    entry
        .as_object_mut()
        .ok_or_else(|| bad_policies(format!("{key} no es un objeto")))
}

/// Las políticas de `value` (un `policies.json`) con las de Smooty: Bitwarden instalado (la
/// persona lo puede desactivar) y sin las páginas de bienvenida y de novedades. Lo que ya
/// decía se conserva, también si ya nombraba a Bitwarden o esas páginas.
fn add_smooty(value: &mut serde_json::Value) -> Result<(), String> {
    use serde_json::json;
    if !value.is_object() {
        return Err(bad_policies("el archivo no es un objeto"));
    }
    let policies = object_at(value, "policies")?;
    for page in ["OverrideFirstRunPage", "OverridePostUpdatePage"] {
        policies.entry(page).or_insert(json!(""));
    }
    let mut policies = serde_json::Value::Object(std::mem::take(policies));
    let extensions = object_at(&mut policies, "ExtensionSettings")?;
    extensions.entry(BITWARDEN_ID).or_insert(json!({
        "installation_mode": "normal_installed",
        "install_url": BITWARDEN_URL,
    }));
    value["policies"] = policies;
    Ok(())
}

/// Suma a `value` las políticas del paquete (`package`) que no tiene: lo que ya dice
/// `value` gana, y en `ExtensionSettings` se suma cada extensión que falte.
fn add_package(value: &mut serde_json::Value, package: &serde_json::Value) -> Result<(), String> {
    let Some(theirs) = package.get("policies") else {
        return Ok(());
    };
    let theirs = theirs
        .as_object()
        .ok_or_else(|| bad_policies("policies del paquete no es un objeto"))?;
    if !value.is_object() {
        return Err(bad_policies("el archivo no es un objeto"));
    }
    let mut ours = serde_json::Value::Object(std::mem::take(object_at(value, "policies")?));
    for (key, policy) in theirs {
        if key == "ExtensionSettings" {
            let extensions = policy
                .as_object()
                .ok_or_else(|| bad_policies("ExtensionSettings del paquete no es un objeto"))?;
            let mine = object_at(&mut ours, key)?;
            for (id, settings) in extensions {
                mine.entry(id).or_insert_with(|| settings.clone());
            }
        } else if ours.get(key).is_none() {
            ours[key] = policy.clone();
        }
    }
    value["policies"] = ours;
    Ok(())
}

fn pretty_policies(value: &serde_json::Value) -> Result<String, String> {
    let pretty = serde_json::to_string_pretty(value).map_err(bad_policies)?;
    Ok(pretty + "\n")
}

/// El texto de `path`, o `None` si no existe.
fn read_optional(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(bad_policies(format!("{}: {e}", path.display()))),
    }
}

/// Para el instalador: lo que hay que copiar con `sudo` (el cargador de fx-autoconfig a
/// la carpeta de instalación de Zen `dir`, y las políticas a `<etc>/policies/policies.json`,
/// ver [`SYSTEM_CONFIG`]), solo lo que falta o es otro. Las políticas se mezclan con las que
/// ya haya en `etc`, más las del paquete que falten (Zen deja de leerlas; ver
/// [`add_package`]). Deja cada archivo en `tmp` (una carpeta solo de la persona) y
/// devuelve (temporal, destino).
pub fn system_files(dir: &Path, etc: &Path, tmp: &Path) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let target = etc.join(SYSTEM_POLICIES);
    // Lo que ya hay en `etc` (`None` si todavía no existe: se escribe igual, ahí no lo
    // pisa una actualización).
    let before = read_optional(&target)?
        .map(|text| parse_policies(&text))
        .transpose()?;
    let mut after = before
        .clone()
        .unwrap_or_else(|| serde_json::Value::Object(serde_json::Map::new()));
    // Zen ya no lee las del paquete: las que falten van también en `etc`.
    if let Some(package) = read_optional(&dir.join(POLICIES))? {
        add_package(&mut after, &parse_policies(&package)?)?;
    }
    add_smooty(&mut after)?;
    let policies = match before.as_ref() == Some(&after) {
        true => None,
        false => Some(pretty_policies(&after)?),
    };
    let mut files: Vec<(PathBuf, String)> = pending_loader(dir)
        .into_iter()
        .map(|(rel, body)| (dir.join(rel), body.to_string()))
        .collect();
    files.extend(policies.map(|body| (target, body)));
    files
        .into_iter()
        .map(|(dest, body)| {
            let src = tmp.join(dest.file_name().unwrap_or_default());
            let fail = |e: io::Error| format!("No se pudo preparar {}: {e}", src.display());
            write_atomic(&src, body.as_bytes()).map_err(fail)?;
            Ok((src, dest))
        })
        .collect()
}

/// Los archivos del cargador que faltan en `dir` o son otros (ruta dentro, contenido).
fn pending_loader(dir: &Path) -> Vec<(&'static str, &'static str)> {
    LOADER
        .into_iter()
        .filter(|(rel, body)| fs::read(dir.join(rel)).ok().as_deref() != Some(body.as_bytes()))
        .collect()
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
    // `env` sin `sudo` en el `PATH`.
    if lower.contains("sudo") && lower.contains("no such file") {
        return loader_failed("no está sudo.");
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
    tmp: TempDir,
) -> Result<(), String> {
    let pending = pending_loader(dir);
    if pending.is_empty() {
        return Ok(());
    }
    // Solo de la persona: nadie más puede cambiar lo que `sudo` va a copiar.
    let tmp = tmp().map_err(|e| loader_failed(format!("{e}.")))?;

    let mut input = Vec::with_capacity(password.0.len() + 1);
    input.extend_from_slice(password.0.as_bytes());
    input.push(b'\n');
    let mut temps = Vec::new();
    let run = |cmd: &[&str]| -> Result<(), String> {
        let args: Vec<&str> = ["-S", "-k", "-p", ""].iter().chain(cmd).copied().collect();
        sudo(&args, &input).map(drop).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => loader_failed("no está sudo."),
            _ => explain(&e.to_string(), &password.0),
        })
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
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::process::Command;

    const DATE: &str = "2026-12-23";
    const CLAVE: &str = "mi clave secreta";

    /// La carpeta de configuración de siempre, `~/.config`.
    fn cfg(home: &Path) -> PathBuf {
        home.join(".config")
    }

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
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        if loader {
            for (rel, body) in LOADER {
                write(&dir.join(rel), body);
            }
        }
        dir
    }

    fn uid() -> u32 {
        fs::metadata("/proc/self").unwrap().uid()
    }

    /// Un `XDG_RUNTIME_DIR` de mentira (0700) dentro de `home`.
    fn runtime(home: &Path) -> PathBuf {
        let run = home.join("run");
        fs::create_dir_all(&run).unwrap();
        fs::set_permissions(&run, fs::Permissions::from_mode(0o700)).unwrap();
        run
    }

    /// Los temporales, en `<run>/smooty/zen` si es segura.
    fn temps(run: &Path) -> impl Fn() -> io::Result<PathBuf> {
        let run = run.to_path_buf();
        move || files::private_dir_in(&run, "zen", uid())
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
            find_profile(home, &cfg(home)),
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
            find_profile(home, &cfg(home)),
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
            find_profile(home, &cfg(home)),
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
        assert_eq!(find_profile(home, &cfg(home)), None);
        assert_eq!(state(&status(home, &cfg(home), &|_| None)), ("sin_zen", ""));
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
            find_profile(home, &cfg(home)),
            Some((root.join("x.default"), Install::Flatpak))
        );
        assert_eq!(state(&status(home, &cfg(home), &|_| None)), ("flatpak", ""));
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
        assert_eq!(
            user,
            format!("user_pref(\"a\", 1);\n{PREF}\n{FIRST_RUN_LINES}")
        );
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
        assert!(prepared(&profile, &Colors::Themes(themes.join("zen"))));
    }

    /// Lo que se agrega a `user.js` además de la opción del CSS.
    const FIRST_RUN_LINES: &str = "user_pref(\"zen.welcome-screen.seen\", true);\n\
        user_pref(\"zen.view.experimental-no-window-controls\", true);\n\
        user_pref(\"browser.startup.homepage_override.mstone\", \"ignore\");\n";

    /// La opción de la persona se reconoce aunque tenga espacios de más.
    #[test]
    fn first_run_prefs_of_the_person_with_spaces() {
        let mine = "user_pref ( \"zen.welcome-screen.seen\" , false);\n\
                    \tuser_pref(\"zen.view.experimental-no-window-controls\",false);\n\
                    user_pref(  \"browser.startup.homepage_override.mstone\", \"x\");\n";
        assert_eq!(
            missing_prefs(&format!("{mine}{PREF}\n")),
            Vec::<String>::new()
        );
        // Otro nombre que empieza igual no cuenta.
        let other = "user_pref(\"zen.welcome-screen.seen.otra\", true);\n";
        assert!(
            missing_prefs(other)
                .iter()
                .any(|l| l.contains("\"zen.welcome-screen.seen\""))
        );
    }

    /// Zen arranca sin la bienvenida ni la página de novedades, y sin sus botones de
    /// ventana. Lo que la persona ya eligió para esas opciones queda como está.
    #[test]
    fn prepare_profile_sets_first_run_prefs() {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("perfil");
        let mine = "user_pref(\"zen.view.experimental-no-window-controls\", false);\n\
                    // user_pref(\"zen.welcome-screen.seen\", false);\n";
        write(&profile.join("user.js"), mine);

        prepare_profile(&profile, &dir.path().join("t"), DATE).unwrap();
        prepare_profile(&profile, &dir.path().join("t"), DATE).unwrap();

        assert_eq!(
            read(&profile.join("user.js")),
            format!(
                "{mine}{PREF}\n\
                 user_pref(\"zen.welcome-screen.seen\", true);\n\
                 user_pref(\"browser.startup.homepage_override.mstone\", \"ignore\");\n"
            )
        );
        // Una sola copia, con lo de antes.
        let copies = backups(&profile.join("user.js"));
        assert_eq!(copies, [profile.join("user.js.bak-2026-12-23")]);
        assert_eq!(read(&copies[0]), mine);

        // En un perfil nuevo van todas.
        let fresh = dir.path().join("nuevo");
        prepare_profile(&fresh, &dir.path().join("t"), DATE).unwrap();
        assert_eq!(
            read(&fresh.join("user.js")),
            format!("{PREF}\n{FIRST_RUN_LINES}")
        );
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

    const PROFILES_INI: &str = "[Profile0]\nName=default\nIsRelative=1\nPath=abc123xy.default\nDefault=1\n\n\
                                [General]\nStartWithLastProfile=1\nVersion=2\n";

    /// Antes del primer arranque, un perfil que Zen toma como suyo: sin `LastPlatformDir`
    /// en `compatibility.ini`, Firefox lo reclama en vez de crear otro.
    #[test]
    fn profile_created_before_the_first_run() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let root = home.join(".config/zen");
        let profile = root.join("abc123xy.default");

        assert_eq!(
            create_profile(home, &cfg(home), "abc123xy"),
            Ok(Some(profile.clone()))
        );

        assert_eq!(read(&root.join("profiles.ini")), PROFILES_INI);
        assert_eq!(
            read(&profile.join("compatibility.ini")),
            "[Compatibility]\n"
        );
        assert_eq!(
            find_profile(home, &cfg(home)),
            Some((profile.clone(), Install::Native(root.clone())))
        );
        // Ya hay uno: no se crea otro.
        assert_eq!(create_profile(home, &cfg(home), "otro0000"), Ok(None));
        assert!(!root.join("otro0000.default").exists());
        assert_eq!(read(&root.join("profiles.ini")), PROFILES_INI);
    }

    /// Como los que crea Firefox: solo la persona puede entrar.
    #[test]
    fn created_profile_is_private() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let profile = create_profile(home, &cfg(home), "abc123xy")
            .unwrap()
            .unwrap();
        for dir in [home.join(".config/zen"), profile] {
            let mode = fs::metadata(&dir).unwrap().mode();
            assert_eq!(mode & 0o077, 0, "{}: {mode:o}", dir.display());
        }
        // `~/.config` ya existía o es de otros programas: no se toca.
        let other = tempfile::tempdir().unwrap();
        let config = other.path().join(".config");
        fs::create_dir_all(&config).unwrap();
        fs::set_permissions(&config, fs::Permissions::from_mode(0o755)).unwrap();
        create_profile(other.path(), &cfg(other.path()), "abc123xy").unwrap();
        assert_eq!(fs::metadata(&config).unwrap().mode() & 0o777, 0o755);
    }

    #[test]
    fn profile_not_created_over_an_existing_one() {
        for ini in [".zen/profiles.ini", ".config/zen/profiles.ini"] {
            let home = tempfile::tempdir().unwrap();
            let home = home.path();
            // Aunque el perfil al que apunta no exista: es de la persona.
            write(&home.join(ini), "[Install1]\nDefault=Profiles/borrado\n");
            assert_eq!(
                create_profile(home, &cfg(home), "abc123xy"),
                Ok(None),
                "{ini}"
            );
            assert_eq!(
                read(&home.join(ini)),
                "[Install1]\nDefault=Profiles/borrado\n"
            );
            assert!(!home.join(".config/zen/abc123xy.default").exists(), "{ini}");
            assert!(!home.join(".zen/abc123xy.default").exists(), "{ini}");
        }
    }

    /// Zen usa `~/.zen` si existe; si no, `~/.config/zen`.
    #[test]
    fn profile_created_in_dot_zen_if_it_exists() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        fs::create_dir_all(home.join(".zen")).unwrap();
        let profile = home.join(".zen/abc123xy.default");
        assert_eq!(
            create_profile(home, &cfg(home), "abc123xy"),
            Ok(Some(profile.clone()))
        );
        assert_eq!(read(&home.join(".zen/profiles.ini")), PROFILES_INI);
        assert!(!home.join(".config/zen").exists());
        assert_eq!(
            find_profile(home, &cfg(home)).map(|found| found.0),
            Some(profile)
        );
    }

    #[test]
    fn config_home_follows_xdg_config_home() {
        use crate::compositor::Env;
        let home = Path::new("/casa");
        assert_eq!(config_home(&Env::new(), home), home.join(".config"));
        let env = Env::from([("XDG_CONFIG_HOME".into(), "/otra/conf".into())]);
        assert_eq!(config_home(&env, home), PathBuf::from("/otra/conf"));
        // Relativa o vacía no vale.
        for bad in ["conf", ""] {
            let env = Env::from([("XDG_CONFIG_HOME".into(), bad.into())]);
            assert_eq!(config_home(&env, home), home.join(".config"), "{bad:?}");
        }
    }

    /// Con `XDG_CONFIG_HOME` propio, Zen usa `<él>/zen`: ahí se crea y se busca el perfil.
    #[test]
    fn profile_in_xdg_config_home() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let config = home.join("conf");
        let profile = create_profile(home, &config, "abc123xy").unwrap().unwrap();
        assert_eq!(profile, config.join("zen/abc123xy.default"));
        assert!(!home.join(".config").exists());
        assert_eq!(
            find_profile(home, &config),
            Some((profile, Install::Native(config.join("zen"))))
        );
        // Con un perfil en la carpeta XDG propia no se crea otro.
        assert_eq!(create_profile(home, &config, "otro0000"), Ok(None));
    }

    #[test]
    fn profile_names_are_random_and_plain() {
        let (a, b) = (profile_name(), profile_name());
        assert_ne!(a, b);
        for name in [a, b] {
            assert_eq!(name.len(), 8, "{name}");
            assert!(
                name.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
                "{name}"
            );
        }
    }

    /// Prepara el perfil que encuentre, nativo o flatpak, sin `sudo`.
    #[test]
    fn prepare_found_profile() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        assert_eq!(prepare_found(home, &cfg(home), DATE), Ok(None));

        let profile = native_profile(home);
        assert_eq!(
            prepare_found(home, &cfg(home), DATE),
            Ok(Some(profile.clone()))
        );
        assert!(prepared(&profile, &Colors::Themes(colors_dir(home))));

        let other = tempfile::tempdir().unwrap();
        let root = other.path().join(".var/app/app.zen_browser.zen/.zen");
        write(
            &root.join("profiles.ini"),
            "[Install1]\nDefault=x.default\n",
        );
        fs::create_dir_all(root.join("x.default")).unwrap();
        let flatpak = root.join("x.default");
        assert_eq!(
            prepare_found(other.path(), &cfg(other.path()), DATE),
            Ok(Some(flatpak.clone()))
        );
        assert!(prepared(&flatpak, &Colors::Profile));
    }

    #[test]
    fn status_states() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let none = |_: &str| None;
        assert_eq!(state(&status(home, &cfg(home), &none)), ("sin_zen", ""));

        let profile = native_profile(home);
        let dir = zen_dir(home, true);
        let found = || Some(dir.clone());
        assert_eq!(state(&status_at(home, &cfg(home), &found)), ("nada", ""));

        prepare_profile(&profile, &themes_dir(home), DATE).unwrap();
        assert_eq!(state(&status_at(home, &cfg(home), &found)), ("listo", ""));
        assert_eq!(
            state(&status_at(home, &cfg(home), &|| None)),
            ("falta_cargador", "")
        );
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
        assert_eq!(
            state(&status_at(home, &cfg(home), &found)),
            ("falta_cargador", "")
        );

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

        let event = install(
            home,
            &cfg(home),
            &Secret(CLAVE.into()),
            &|_| None,
            &sudo,
            DATE,
        );

        assert_eq!(state(&event), ("flatpak", ""));
        assert_eq!(*calls.borrow(), 0);
        let profile = root.join("x.default");
        assert!(prepared(&profile, &Colors::Profile));
        // El flatpak no ve `~/.config`: los colores se importan desde el perfil.
        assert_eq!(
            read(&profile.join("chrome/userChrome.css")),
            "@import url(\"smooty/userChrome.css\");\n"
        );
        assert_eq!(
            read(&profile.join("chrome/userContent.css")),
            "@import url(\"smooty/userContent.css\");\n"
        );
        assert_eq!(
            flatpak_colors(home, &cfg(home)),
            Some(profile.join("chrome/smooty"))
        );
    }

    #[test]
    fn flatpak_colors_only_when_prepared() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        assert_eq!(flatpak_colors(home, &cfg(home)), None);
        let root = home.join(".var/app/app.zen_browser.zen/.zen");
        write(
            &root.join("profiles.ini"),
            "[Install1]\nDefault=x.default\n",
        );
        fs::create_dir_all(root.join("x.default")).unwrap();
        assert_eq!(flatpak_colors(home, &cfg(home)), None);
        // Uno nativo preparado tampoco: lee los colores de la carpeta de temas.
        let other = tempfile::tempdir().unwrap();
        let profile = native_profile(other.path());
        prepare_profile(&profile, &themes_dir(other.path()), DATE).unwrap();
        assert_eq!(flatpak_colors(other.path(), &cfg(other.path())), None);
    }

    #[test]
    fn wrong_password_message() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        native_profile(home);
        let dir = zen_dir(home, false);
        let runtime = runtime(home);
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
            &cfg(home),
            &Secret("mala".into()),
            &found,
            &sudo,
            DATE,
            &temps(&runtime),
        );

        assert_eq!(
            state(&event),
            ("falta_cargador", "La contraseña no es correcta.")
        );
        // Con la contraseña mala no se sigue probando.
        assert_eq!(*calls.borrow(), 1);
        assert!(!dir.join("config.js").exists());
        // Los temporales no quedan.
        assert_eq!(fs::read_dir(runtime.join("smooty/zen")).unwrap().count(), 0);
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
            &cfg(home),
            &Secret(CLAVE.into()),
            &found,
            &sudo,
            DATE,
            &temps(&runtime(home)),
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
        let runtime = runtime(home);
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
            &cfg(home),
            &Secret(CLAVE.into()),
            &found,
            &sudo,
            DATE,
            &temps(&runtime),
        );

        assert_eq!(state(&event), ("listo", ""));
        let tmp = runtime.join("smooty/zen");
        let tmp = tmp.display();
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
        assert!(prepared(&profile, &Colors::Themes(colors_dir(home))));
        assert_eq!(fs::read_dir(runtime.join("smooty/zen")).unwrap().count(), 0);

        // Con todo en su lugar, no hace falta sudo.
        let event = install_at(
            home,
            &cfg(home),
            &Secret(CLAVE.into()),
            &found,
            &no_sudo,
            DATE,
            &temps(&runtime),
        );
        assert_eq!(state(&event), ("listo", ""));
    }

    #[test]
    fn install_refuses_unsafe_temp_dir() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        native_profile(home);
        let dir = zen_dir(home, false);
        let found = || Some(dir.clone());
        // Un `XDG_RUNTIME_DIR` que otros pueden tocar (como `/tmp`): ni se llama a sudo.
        let run = runtime(home);
        fs::set_permissions(&run, fs::Permissions::from_mode(0o1777)).unwrap();
        let event = install_at(
            home,
            &cfg(home),
            &Secret(CLAVE.into()),
            &found,
            &no_sudo,
            DATE,
            &temps(&run),
        );
        let refused = (
            "falta_cargador",
            "No se pudo instalar el cargador: la carpeta temporal no es segura.",
        );
        assert_eq!(state(&event), refused);
        assert!(!run.join("smooty").exists());

        // Ni un enlace a una carpeta segura.
        fs::set_permissions(&run, fs::Permissions::from_mode(0o700)).unwrap();
        let link = home.join("enlace");
        symlink(&run, &link).unwrap();
        let event = install_at(
            home,
            &cfg(home),
            &Secret(CLAVE.into()),
            &found,
            &no_sudo,
            DATE,
            &temps(&link),
        );
        assert_eq!(state(&event), refused);
    }

    #[test]
    fn missing_sudo_is_explained() {
        assert_eq!(
            explain("env: 'sudo': No such file or directory", CLAVE),
            "No se pudo instalar el cargador: no está sudo."
        );
    }

    #[test]
    fn install_without_zen_dir() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        native_profile(home);
        let run = runtime(home);
        let event = install_at(
            home,
            &cfg(home),
            &Secret(CLAVE.into()),
            &|| None,
            &no_sudo,
            DATE,
            &temps(&run),
        );
        assert_eq!(
            state(&event),
            (
                "falta_cargador",
                "No se encontró la carpeta de instalación de Zen."
            )
        );
    }

    /// `policies.json` (su texto es `old`) con las políticas de Smooty (ver [`add_smooty`]).
    /// `None` si no hay nada que cambiar; `Err` si no se entiende.
    fn merged_policies(old: Option<&str>) -> Result<Option<String>, String> {
        let text = old.unwrap_or("").trim();
        let before = parse_policies(text)?;
        let mut after = before.clone();
        add_smooty(&mut after)?;
        if after == before && !text.is_empty() {
            return Ok(None);
        }
        Ok(Some(pretty_policies(&after)?))
    }

    const BITWARDEN: &str = "{446900e4-71c2-419f-a6a7-df9c091e268b}";

    fn json(text: &str) -> serde_json::Value {
        serde_json::from_str(text).unwrap()
    }

    /// Las políticas de Smooty, solas.
    fn smooty_policies() -> serde_json::Value {
        serde_json::json!({"policies": {
            "ExtensionSettings": {BITWARDEN: {
                "installation_mode": "normal_installed",
                "install_url": "https://addons.mozilla.org/firefox/downloads/latest/bitwarden-password-manager/latest.xpi"
            }},
            "OverrideFirstRunPage": "",
            "OverridePostUpdatePage": ""
        }})
    }

    #[test]
    fn policies_from_nothing() {
        for old in [None, Some(""), Some("  \n")] {
            let new = merged_policies(old).unwrap().unwrap();
            assert_eq!(json(&new), smooty_policies(), "{old:?}");
            assert!(new.ends_with('\n'));
        }
    }

    /// Lo que ya tenía `policies.json` (de un paquete, por ejemplo) se conserva.
    #[test]
    fn policies_merged_with_what_was_there() {
        let old = r#"{"policies": {"DisableAppUpdate": true, "OverrideFirstRunPage": "https://zen/hola"}}"#;
        let new = json(&merged_policies(Some(old)).unwrap().unwrap());
        let policies = &new["policies"];
        assert_eq!(policies["DisableAppUpdate"], true);
        // Lo que eligió el paquete o la persona queda.
        assert_eq!(policies["OverrideFirstRunPage"], "https://zen/hola");
        assert_eq!(policies["OverridePostUpdatePage"], "");
        assert_eq!(
            policies["ExtensionSettings"][BITWARDEN]["installation_mode"],
            "normal_installed"
        );
    }

    #[test]
    fn policies_keep_other_extensions() {
        let old = r#"{"policies": {"ExtensionSettings": {
            "uBlock0@raymondhill.net": {"installation_mode": "force_installed", "install_url": "u"},
            "{446900e4-71c2-419f-a6a7-df9c091e268b}": {"installation_mode": "blocked"}
        }}}"#;
        let new = json(&merged_policies(Some(old)).unwrap().unwrap());
        let ext = &new["policies"]["ExtensionSettings"];
        assert_eq!(
            ext["uBlock0@raymondhill.net"]["installation_mode"],
            "force_installed"
        );
        // Si ya decía algo de Bitwarden, queda lo suyo.
        assert_eq!(
            ext[BITWARDEN],
            serde_json::json!({"installation_mode": "blocked"})
        );
    }

    #[test]
    fn policies_are_idempotent() {
        let once = merged_policies(None).unwrap().unwrap();
        assert_eq!(merged_policies(Some(&once)), Ok(None));
        // Con otro formato pero lo mismo adentro, tampoco se reescribe.
        let compact = serde_json::to_string(&smooty_policies()).unwrap();
        assert_eq!(merged_policies(Some(&compact)), Ok(None));
    }

    /// Un `policies.json` que no se entiende no se toca.
    #[test]
    fn policies_never_replace_what_cannot_be_read() {
        for old in [
            "{no es json",
            "[1, 2]",
            r#"{"policies": 3}"#,
            r#"{"policies": {"ExtensionSettings": []}}"#,
        ] {
            let err = merged_policies(Some(old)).unwrap_err();
            assert!(err.contains("policies.json"), "{old}: {err}");
        }
    }

    /// Lo que el instalador copia con `sudo`: el cargador a la carpeta de Zen y las
    /// políticas a `/etc/zen/policies/` (Zen la lee antes que la de su carpeta, y no la
    /// pisa una actualización). Deja cada archivo en la carpeta temporal y dice adónde va.
    /// Solo lo que falta o es otro.
    #[test]
    fn system_files_for_the_installer() {
        let root = tempfile::tempdir().unwrap();
        let dir = zen_dir(root.path(), false);
        let etc = root.path().join("etc/zen");
        let tmp = root.path().join("tmp");
        fs::create_dir(&tmp).unwrap();
        // Las del paquete: con `/etc/zen/policies/policies.json` Zen ya no las lee, así
        // que van también en el de Smooty.
        let package = r#"{"policies": {"DisableAppUpdate": true}}"#;
        write(&dir.join("distribution/policies.json"), package);

        let pairs = system_files(&dir, &etc, &tmp).unwrap();
        assert_eq!(
            pairs,
            [
                (tmp.join("config.js"), dir.join("config.js")),
                (
                    tmp.join("config-prefs.js"),
                    dir.join("defaults/pref/config-prefs.js")
                ),
                (
                    tmp.join("policies.json"),
                    etc.join("policies/policies.json")
                ),
            ]
        );
        for (rel, body) in LOADER {
            let name = Path::new(rel).file_name().unwrap();
            assert_eq!(read(&tmp.join(name)), body, "{rel}");
        }
        let policies = json(&read(&tmp.join("policies.json")));
        assert_eq!(policies["policies"]["DisableAppUpdate"], true);
        assert!(policies["policies"]["ExtensionSettings"][BITWARDEN].is_object());
        // La de la carpeta de Zen no se toca.
        assert_eq!(read(&dir.join("distribution/policies.json")), package);

        // Copiado todo, no queda nada por hacer.
        for (src, dest) in &pairs {
            fs::create_dir_all(dest.parent().unwrap()).unwrap();
            fs::copy(src, dest).unwrap();
        }
        assert_eq!(system_files(&dir, &etc, &tmp), Ok(Vec::new()));
    }

    /// Si ya hay políticas en `/etc/zen`, se mezcla con esas y se suman las del paquete
    /// que falten (Zen ya no lee las del paquete): lo de `/etc` gana, y en
    /// `ExtensionSettings` se suma cada extensión que falte.
    #[test]
    fn system_policies_merge_with_etc() {
        let root = tempfile::tempdir().unwrap();
        let dir = zen_dir(root.path(), true);
        let etc = root.path().join("etc/zen");
        let tmp = root.path().join("tmp");
        fs::create_dir(&tmp).unwrap();
        let package = r#"{"policies": {"DisableAppUpdate": true, "DontCheckDefaultBrowser": true,
            "ExtensionSettings": {"a@x": {"installation_mode": "normal_installed"},
                                  "b@x": {"installation_mode": "force_installed"}}}}"#;
        write(&dir.join("distribution/policies.json"), package);
        write(
            &etc.join("policies/policies.json"),
            r#"{"policies": {"DisableTelemetry": true, "DisableAppUpdate": false,
                "ExtensionSettings": {"a@x": {"installation_mode": "blocked"}}}}"#,
        );
        let pairs = system_files(&dir, &etc, &tmp).unwrap();
        assert_eq!(
            pairs,
            [(
                tmp.join("policies.json"),
                etc.join("policies/policies.json")
            )]
        );
        let policies = json(&read(&tmp.join("policies.json")));
        let p = &policies["policies"];
        assert_eq!(p["DisableTelemetry"], true);
        // Lo de `/etc` gana; lo que falta del paquete se suma.
        assert_eq!(p["DisableAppUpdate"], false);
        assert_eq!(p["DontCheckDefaultBrowser"], true);
        assert_eq!(
            p["ExtensionSettings"]["a@x"]["installation_mode"],
            "blocked"
        );
        assert_eq!(
            p["ExtensionSettings"]["b@x"]["installation_mode"],
            "force_installed"
        );
        assert!(p["ExtensionSettings"][BITWARDEN].is_object());
        // La del paquete no se toca.
        assert_eq!(read(&dir.join("distribution/policies.json")), package);

        // Con eso en `/etc`, no hay nada que hacer; si el paquete suma algo, se agrega.
        fs::copy(
            tmp.join("policies.json"),
            etc.join("policies/policies.json"),
        )
        .unwrap();
        assert_eq!(system_files(&dir, &etc, &tmp), Ok(Vec::new()));
        write(
            &dir.join("distribution/policies.json"),
            r#"{"policies": {"NoDefaultBookmarks": true}}"#,
        );
        let pairs = system_files(&dir, &etc, &tmp).unwrap();
        assert_eq!(pairs.len(), 1);
        let policies = json(&read(&tmp.join("policies.json")));
        assert_eq!(policies["policies"]["NoDefaultBookmarks"], true);
        assert_eq!(policies["policies"]["DisableAppUpdate"], false);

        // Sin políticas en ningún lado, las de Smooty solas.
        let other = tempfile::tempdir().unwrap();
        let dir = zen_dir(other.path(), true);
        let tmp = other.path().join("tmp");
        fs::create_dir(&tmp).unwrap();
        let etc = other.path().join("etc/zen");
        let pairs = system_files(&dir, &etc, &tmp).unwrap();
        assert_eq!(
            pairs,
            [(
                tmp.join("policies.json"),
                etc.join("policies/policies.json")
            )]
        );
        assert_eq!(json(&read(&tmp.join("policies.json"))), smooty_policies());
    }

    #[test]
    fn system_files_report_unreadable_policies() {
        for file in [
            "etc/zen/policies/policies.json",
            "zen-browser/distribution/policies.json",
        ] {
            let root = tempfile::tempdir().unwrap();
            let dir = zen_dir(root.path(), true);
            let tmp = root.path().join("tmp");
            fs::create_dir(&tmp).unwrap();
            write(&root.path().join(file), "{roto");
            let err = system_files(&dir, &root.path().join("etc/zen"), &tmp).unwrap_err();
            assert!(err.contains("policies.json"), "{file}: {err}");
            assert_eq!(read(&root.path().join(file)), "{roto");
        }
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
            install_dir_in(&[missing.as_path()], &which, uid()),
            Some(fs::canonicalize(&dir).unwrap())
        );
        // Una de las carpetas conocidas va antes.
        let other = zen_dir(&root.join("opt"), false);
        assert_eq!(
            install_dir_in(&[missing.as_path(), other.as_path()], &which, uid()),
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
        assert_eq!(install_dir_in(&[], &which, uid()), None);
    }

    #[test]
    fn install_dir_must_be_safe() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        let dir = zen_dir(root, false);
        let none = |_: &str| None;
        assert_eq!(
            install_dir_in(&[dir.as_path()], &none, uid()),
            Some(dir.clone())
        );
        // De otro usuario (la persona, si se espera root).
        assert_eq!(install_dir_in(&[dir.as_path()], &none, uid() + 1), None);
        // Que otros pueden escribir.
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o775)).unwrap();
        assert_eq!(install_dir_in(&[dir.as_path()], &none, uid()), None);
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o757)).unwrap();
        assert_eq!(install_dir_in(&[dir.as_path()], &none, uid()), None);
        // `Name=Zen` exacto.
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        write(&dir.join("application.ini"), "[App]\nName=Zenith\n");
        assert_eq!(install_dir_in(&[dir.as_path()], &none, uid()), None);
        write(&dir.join("application.ini"), "[App]\n  Name=Zen  \n");
        assert_eq!(install_dir_in(&[dir.as_path()], &none, uid()), Some(dir));
    }

    /// El CSS de una plantilla sin comentarios ni condiciones `<* … *>`, y con cada
    /// `{{…}}` cambiado por `X`.
    fn plain(tpl: &str) -> String {
        let mut out = String::new();
        let mut rest = tpl;
        while let Some(start) = rest.find("/*") {
            out.push_str(&rest[..start]);
            let end = rest[start..].find("*/").expect("comentario sin cerrar");
            rest = &rest[start + end + 2..];
        }
        out.push_str(rest);
        let out: Vec<&str> = out
            .lines()
            .filter(|line| !line.trim_start().starts_with("<*"))
            .collect();
        let mut out = out.join("\n");
        while let Some(start) = out.find("{{") {
            let end = out[start..].find("}}").expect("{{ sin cerrar") + start + 2;
            out.replace_range(start..end, "X");
        }
        out
    }

    /// Cada declaración de `css` con los encabezados de los bloques que la rodean.
    fn declarations(css: &str) -> Vec<(Vec<String>, String)> {
        let mut found = Vec::new();
        let mut stack: Vec<String> = Vec::new();
        let mut text = String::new();
        for c in css.chars() {
            match c {
                '{' => stack.push(std::mem::take(&mut text).trim().to_string()),
                ';' | '}' => {
                    let decl = std::mem::take(&mut text).trim().to_string();
                    if !decl.is_empty() {
                        found.push((stack.clone(), decl));
                    }
                    if c == '}' {
                        stack.pop().expect("} de más");
                    }
                }
                _ => text.push(c),
            }
        }
        assert!(
            stack.is_empty() && text.trim().is_empty(),
            "{stack:?} {text}"
        );
        found
    }

    /// Lo que pide el script de recarga: todo `!important` (una hoja de agente le gana
    /// así a la copia vieja), nada de `@import`/`@namespace` (no valen dentro del
    /// `@-moz-document` con que se envuelve la de la ventana) y, en la de los sitios,
    /// todo dentro de un `@-moz-document` (como hoja de agente llega a todas partes).
    #[test]
    fn bundled_templates_suit_the_reload_script() {
        let templates = [
            (
                "zen-chrome.css",
                include_str!("../../templates/zen-chrome.css"),
            ),
            (
                "zen-content.css",
                include_str!("../../templates/zen-content.css"),
            ),
        ];
        for (name, tpl) in templates {
            let css = plain(tpl);
            assert!(
                !css.contains("@import") && !css.contains("@namespace"),
                "{name}"
            );
            let found = declarations(&css);
            assert!(found.len() > 10, "{name}: {found:?}");
            for (blocks, decl) in found {
                assert!(decl.ends_with("!important"), "{name}: {decl}");
                if name == "zen-content.css" {
                    assert!(
                        blocks[0].starts_with("@-moz-document"),
                        "{name}: {blocks:?}"
                    );
                }
            }
        }
    }

    /// La pestaña vacía de Zen es transparente, con un blanco traslúcido: sin esto queda
    /// gris en el modo oscuro. Solo en ella, para no oscurecer páginas sin fondo propio.
    #[test]
    fn empty_tab_uses_the_palette_and_pages_do_not() {
        let css = plain(include_str!("../../templates/zen-chrome.css"));
        let found: Vec<_> = declarations(&css)
            .into_iter()
            .filter(|(_, decl)| decl.starts_with("--zen-transparent-browser-background:"))
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].0.iter().any(|b| b.contains("zen-has-empty-tab")),
            "{found:?}"
        );
    }

    #[test]
    fn template_checker_catches_mistakes() {
        let css = plain("/* a; */ :root { --a: {{colors.x}} !important; --b: red; }");
        let found = declarations(&css);
        assert_eq!(
            found[0],
            (vec![":root".to_string()], "--a: X !important".to_string())
        );
        assert_eq!(found[1].1, "--b: red");
        let css = plain("@-moz-document domain(\"a\") {\n<* if x *>\n a { b: c !important }\n}");
        assert_eq!(
            declarations(&css)[0].0,
            ["@-moz-document domain(\"a\")", "a"]
        );
    }
}
