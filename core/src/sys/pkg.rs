//! Paquetes: busca en los repos oficiales (la base local de pacman) y en AUR (su API, con
//! `curl`), baja el PKGBUILD de AUR e instala con `sudo`, mandando la salida por eventos.
//!
//! La contraseña nunca va en argumentos, variables de entorno, archivos ni eventos: `sudo -A`
//! corre el ayudante `SUDO_ASKPASS` (un enlace a este mismo programa llamado
//! `smooty-askpass`), que se la pide al núcleo por un socket `0600` en una carpeta privada
//! (`0700`) de `XDG_RUNTIME_DIR`, presentando un token al azar de esa instalación. El núcleo
//! atiende el socket solo mientras dura la instalación y al terminar borra el socket, el
//! enlace y la contraseña (pasa a cero). A paru y a yay se les pasa `--sudoflags -A` para
//! que sus `sudo` también lo usen; no se usa `--sudoloop`: cada `sudo` que haga falta
//! después de una compilación larga vuelve a pedir la contraseña al socket.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, ErrorKind, Read, Seek, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt, symlink};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::compositor::Env;
use crate::proto::{Event, PkgApp, PkgItem, Secret};
use crate::sys::weather::encode;
use crate::sys::webwall::Get;
use crate::sys::{Emit, cmd, files, panic_text};

/// Nombre con el que este programa hace de ayudante de `sudo` (ver `main.rs`).
pub const ASKPASS: &str = "smooty-askpass";

/// Variables con las que el ayudante encuentra al núcleo.
pub const SOCK_VAR: &str = "SMOOTY_ASKPASS_SOCK";
pub const TOKEN_VAR: &str = "SMOOTY_ASKPASS_TOKEN";

/// Dónde deja pacman su candado mientras instala.
pub const LOCK: &str = "/var/lib/pacman/db.lck";

/// sudo, pacman, paru y yay con su ruta fija (bajo la raíz de [`Tools`]): nunca los de una
/// carpeta de la persona en el `PATH`, que correrían como root o verían la contraseña.
pub(crate) const SUDO: &str = "/usr/bin/sudo";
pub(crate) const PACMAN: &str = "/usr/bin/pacman";
const MAKEPKG: &str = "/usr/bin/makepkg";

/// El guion que paru y yay usan de makepkg (`--makepkg`): corre el de verdad sin las
/// variables del ayudante.
const MAKEPKG_WRAPPER: &str = "smooty-makepkg";

const AUR: &str = "https://aur.archlinux.org/";

/// Resultados por origen.
const MAX_ITEMS: usize = 5;

/// Un PKGBUILD se muestra hasta 64 KiB.
const MAX_PKGBUILD: usize = 64 * 1024;

/// Lo que se lee de cada línea de la salida, y cuántos caracteres se muestran.
const MAX_LINE_BYTES: usize = 8 * 1024;
const MAX_LINE_CHARS: usize = 2000;

/// Lo buscado se corta en 100 caracteres.
const MAX_QUERY: usize = 100;

/// Líneas de salida que se mandan por ventana; las demás se cuentan y se avisa cuántas
/// fueron (una salida enorme no traba la shell).
const FLOW_WINDOW: Duration = Duration::from_millis(250);
const FLOW_LINES: u32 = 50;

/// `--max-time` de curl, en segundos, y margen antes de matarlo.
const CURL_SECS: u64 = 20;
const MARGIN: Duration = Duration::from_secs(5);

/// Las consultas a pacman son locales: si tardan esto, algo anda mal.
const QUERY_TIMEOUT: Duration = Duration::from_secs(30);

/// `sudo -v` espera al ayudante, que contesta enseguida.
const VALIDATE_TIMEOUT: Duration = Duration::from_secs(60);

/// Cuánto espera el ayudante al núcleo.
const ASK_TIMEOUT: Duration = Duration::from_secs(5);

/// Cuánto espera el núcleo el token de quien se conectó, y cuántos atiende a la vez: uno
/// que se conecta y no dice nada no traba a sudo.
const CALLER_TIMEOUT: Duration = Duration::from_secs(1);
const MAX_CALLERS: usize = 8;

/// Cuánto se espera a que se anote el proceso recién lanzado del que cuelga quien llamó.
const TIE_WAIT: Duration = Duration::from_millis(250);

/// Cada cuánto mira el socket si tiene que cerrar.
const POLL: Duration = Duration::from_millis(20);

/// Después de que termina la instalación, cuánto se espera la salida de un nieto que se
/// quedó con las tuberías.
const LINGER: Duration = Duration::from_secs(2);

pub(crate) const NO_PACMAN: &str = "Falta pacman para buscar e instalar paquetes.";
pub(crate) const NO_SUDO: &str = "Falta sudo para instalar paquetes.";
const NO_HELPER: &str = "Para AUR hace falta paru o yay.";
const NO_CURL: &str = "Falta curl para buscar en AUR.";
const BAD_NAME: &str = "El nombre del paquete no es válido.";
const BAD_ORIGIN: &str = "El origen del paquete no es válido.";
pub(crate) const BUSY: &str = "Ya hay una instalación en curso.";
const LOCKED: &str = "Otro programa está instalando: probá en un rato.";
const NOT_SUDOER: &str = "Tu usuario no puede usar sudo.";
const ACCOUNT_LOCKED: &str =
    "La cuenta está bloqueada por muchos intentos fallidos: esperá unos minutos.";
const OFFLINE: &str = "Sin conexión. Revisá el Wi-Fi y probá de nuevo.";
const SLOW: &str = "El sitio no respondió.";
const INSECURE: &str = "No se pudo hacer una conexión segura con el sitio.";
const CUT: &str = "Se cortó la conexión con el sitio.";
const UNREADABLE: &str = "No se entendió la respuesta del sitio.";
const TOO_MANY: &str = "Hay demasiados resultados en AUR: escribí algo más preciso.";
const NOT_IN_AUR: &str = "Ese paquete no está en AUR.";
const CUT_OFF: &str = "El instalador se cortó.";
const UPDATED: &str = "Smooty se actualizó: reinicialo para instalar paquetes.";
const NO_NETWORK: &str = "No se pudo bajar lo necesario: revisá la conexión y probá de nuevo.";
const CONFLICT: &str = "Hay archivos en conflicto y pacman no cambió nada: la salida dice cuáles.";
const DEPENDENCIES: &str =
    "Hay dependencias que no se pueden resolver y pacman no cambió nada: la salida dice cuáles.";
const NO_SPACE: &str = "No hay lugar suficiente en el disco.";
const STALE_DB: &str = "Las bases de paquetes están viejas: actualizá el sistema y probá de nuevo.";
const SIGNATURE: &str = "Falló la firma de un paquete: actualizá archlinux-keyring primero (sudo pacman -Sy archlinux-keyring).";

/// Pedidos para el trabajador de paquetes.
#[derive(Debug, PartialEq)]
pub enum PkgMsg {
    Search { id: u64, q: String },
    Helper,
    Pkgbuild(String),
    Install(Job),
}

/// Una instalación, como la pide la shell. La contraseña es un `Secret`: no sale en
/// `Debug` y se pone en cero al soltarse.
#[derive(Debug, PartialEq)]
pub struct Job {
    pub id: u64,
    pub name: String,
    pub origin: String,
    pub password: Secret,
}

/// Con qué se busca e instala.
#[derive(Clone)]
pub struct Tools {
    /// El `PATH` donde se busca curl, y el de los programas que se corren.
    pub path: Option<String>,
    /// Este programa: el ayudante de `sudo` es un enlace a él.
    pub exe: PathBuf,
    /// `XDG_RUNTIME_DIR`, donde va la carpeta privada del socket.
    pub runtime: Option<PathBuf>,
    /// Quién tiene que haber lanzado al ayudante para que el socket le conteste.
    pub parent: Parent,
    /// La raíz de la que cuelgan sudo, pacman, paru, yay, makepkg y el candado de pacman: `/`, salvo
    /// con `SMOOTY_ROOT` (como la pantalla de inicio; las pruebas ponen una de mentira).
    pub root: PathBuf,
    /// Pide una dirección de AUR.
    pub get: Get,
}

impl Tools {
    /// Los de verdad, con el `PATH` y el `XDG_RUNTIME_DIR` de `env`.
    pub fn from_env(env: &Env) -> Tools {
        let path = env.get("PATH").cloned();
        let get: Get = {
            let path = path.clone();
            Arc::new(move |url| {
                let curl = cmd::which("curl", path.as_deref()).ok_or(NO_CURL)?;
                curl_get(&curl, url)
            })
        };
        Tools {
            path,
            exe: std::env::current_exe().unwrap_or_default(),
            runtime: env
                .get("XDG_RUNTIME_DIR")
                .filter(|dir| !dir.is_empty())
                .map(PathBuf::from),
            parent: Parent::Root,
            root: PathBuf::from(
                env.get("SMOOTY_ROOT")
                    .filter(|root| !root.is_empty())
                    .map_or("/", String::as_str),
            ),
            get,
        }
    }

    /// `path` (absoluta) bajo la raíz.
    pub(crate) fn fixed(&self, path: &str) -> PathBuf {
        self.root.join(path.trim_start_matches('/'))
    }

    /// El programa `path` (absoluta) bajo la raíz, si está y se puede correr.
    pub(crate) fn program(&self, path: &str) -> Option<PathBuf> {
        let file = self.fixed(path);
        file.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .then_some(file)
    }

    /// El ayudante de AUR: paru si está, si no yay, con su ruta fija (bajo la raíz).
    pub fn helper(&self) -> &'static str {
        ["paru", "yay"]
            .into_iter()
            .find(|prog| self.program(&format!("/usr/bin/{prog}")).is_some())
            .unwrap_or("")
    }

    /// Un comando con el `PATH` de las herramientas y la salida en inglés (las etapas y las
    /// etiquetas de pacman se reconocen por su texto). `C.UTF-8` (que glibc trae adentro)
    /// y no `C`: así los nombres y descripciones con acentos no se rompen.
    pub(crate) fn command(&self, prog: &Path) -> Command {
        let mut command = Command::new(prog);
        command.env("LC_ALL", "C.UTF-8");
        if let Some(path) = &self.path {
            command.env("PATH", path);
        }
        command
    }

    /// Corre pacman con `args` y devuelve su salida, salga como salga.
    pub(crate) fn pacman(&self, args: &[&str]) -> Result<cmd::Output, String> {
        let pacman = self.program(PACMAN).ok_or(NO_PACMAN)?;
        let mut command = self.command(&pacman);
        command.args(args);
        collect(command, QUERY_TIMEOUT).map_err(|e| match e.kind() {
            ErrorKind::NotFound => NO_PACMAN.to_string(),
            _ => format!("Falló pacman: {e}"),
        })
    }
}

/// Si `name` sirve como nombre de paquete: minúsculas, números y `@._+-`, sin empezar con
/// `-` ni `.`, hasta 255.
pub fn valid_name(name: &str) -> bool {
    (1..=255).contains(&name.len())
        && !name.starts_with(['-', '.'])
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"@._+-".contains(&b))
}

/// Lo buscado, sin caracteres de control ni espacios de más, hasta 100 caracteres.
fn tidy_query(q: &str) -> String {
    let q: String = q
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_QUERY)
        .collect();
    q.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Un término para `pacman -Ss` (que busca con expresiones regulares), literal.
fn literal(term: &str) -> String {
    let mut out = String::with_capacity(term.len());
    for c in term.chars() {
        if "\\^$.|?*+()[]{}".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Qué tan bien coincide `name` con lo buscado: igual, empieza, contiene o nada (en la
/// descripción).
fn rank(name: &str, q: &str) -> u8 {
    let first = q
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_lowercase();
    if name == first {
        0
    } else if name.starts_with(&first) {
        1
    } else if name.contains(&first) {
        2
    } else {
        3
    }
}

/// Los paquetes de la salida de `pacman -Ss` (en inglés): `repo/nombre versión [(grupos)]
/// [[installed…]]` y la descripción en la línea siguiente, con sangría.
pub fn parse_search(text: &str) -> Vec<PkgItem> {
    let mut items: Vec<PkgItem> = Vec::new();
    for line in text.lines() {
        if let Some(desc) = line.strip_prefix("    ") {
            if let Some(item) = items.last_mut().filter(|item| item.desc.is_empty()) {
                item.desc = desc.trim().to_string();
            }
            continue;
        }
        let mut words = line.split_whitespace();
        let (Some(full), Some(version)) = (words.next(), words.next()) else {
            continue;
        };
        let Some((repo, name)) = full.split_once('/') else {
            continue;
        };
        if !valid_name(name) || repo.is_empty() {
            continue;
        }
        items.push(PkgItem {
            name: name.into(),
            version: version.into(),
            repo: repo.into(),
            installed: line.contains(" [installed"),
            ..PkgItem::default()
        });
    }
    items
}

/// Un tamaño de pacman (`1993.22 KiB`), en bytes.
fn bytes(size: &str) -> Option<u64> {
    let (value, unit) = size.trim().split_once(' ')?;
    let value: f64 = value.parse().ok()?;
    let power = ["B", "KiB", "MiB", "GiB", "TiB"]
        .iter()
        .position(|u| *u == unit.trim())?;
    let power = i32::try_from(power).ok()?;
    (value >= 0.0).then(|| (value * 1024f64.powi(power)).round() as u64)
}

/// `(repo, nombre, bytes instalados)` de cada paquete de la salida de `pacman -Si`.
pub fn parse_sizes(text: &str) -> Vec<(String, String, u64)> {
    size_field(text, "Installed Size")
}

/// `(repo, nombre, bytes)` de cada paquete de la salida de `pacman -Si`, con los bytes del
/// campo `field` (`Installed Size`, `Download Size`).
pub(crate) fn size_field(text: &str, field: &str) -> Vec<(String, String, u64)> {
    let mut out = Vec::new();
    let (mut repo, mut name) = (String::new(), String::new());
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Repository" => repo = value.into(),
            "Name" => name = value.into(),
            key if key == field => {
                if let Some(size) = bytes(value) {
                    out.push((repo.clone(), name.clone(), size));
                }
            }
            _ => {}
        }
    }
    out
}

/// Ordena: primero los que se llaman como lo buscado, después los que empiezan así, los que
/// lo contienen y el resto; los oficiales, más cortos primero; los de AUR, más votados primero.
fn best(mut items: Vec<PkgItem>, q: &str) -> Vec<PkgItem> {
    items.sort_by(|a, b| {
        let key = |i: &PkgItem| (rank(&i.name, q), u64::MAX - i.votes, i.name.len());
        key(a).cmp(&key(b)).then_with(|| a.name.cmp(&b.name))
    });
    items.truncate(MAX_ITEMS);
    items
}

/// Los paquetes instalados (`pacman -Qq`).
fn installed(t: &Tools) -> Result<HashSet<String>, String> {
    let out = t.pacman(&["-Qq"])?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect())
}

/// Los mejores 5 de los repos oficiales para `q`, con su tamaño instalado.
pub fn search_repo(t: &Tools, q: &str) -> Result<Vec<PkgItem>, String> {
    let terms: Vec<String> = q.split_whitespace().map(literal).collect();
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    let mut args = vec!["--color", "never", "-Ss", "--"];
    args.extend(terms.iter().map(String::as_str));
    let out = t.pacman(&args)?;
    let text = String::from_utf8_lossy(&out.stdout);
    // Sin resultados, pacman sale con 1 y no dice nada.
    if !out.status.success() && text.trim().is_empty() {
        let err = String::from_utf8_lossy(&out.stderr);
        let err = err.trim();
        return if err.is_empty() {
            Ok(Vec::new())
        } else {
            Err(format!("Falló pacman: {err}"))
        };
    }
    let mut items = best(parse_search(&text), q);
    let targets: Vec<String> = items
        .iter()
        .map(|i| format!("{}/{}", i.repo, i.name))
        .collect();
    if !targets.is_empty() {
        let mut args = vec!["--color", "never", "-Si", "--"];
        args.extend(targets.iter().map(String::as_str));
        // Sin tamaños igual se muestran.
        if let Ok(out) = t.pacman(&args) {
            let sizes = parse_sizes(&String::from_utf8_lossy(&out.stdout));
            for item in &mut items {
                if let Some((_, _, size)) = sizes
                    .iter()
                    .find(|(repo, name, _)| *repo == item.repo && *name == item.name)
                {
                    item.size = *size;
                }
            }
        }
    }
    Ok(items)
}

/// La búsqueda en AUR por nombre y descripción.
pub fn aur_search_url(q: &str) -> String {
    format!("{AUR}rpc/v5/search/{}?by=name-desc", encode(q))
}

/// Un paquete de la respuesta de AUR.
fn aur_item(v: &Value, installed: &HashSet<String>) -> Option<PkgItem> {
    let name = v.get("Name")?.as_str()?;
    if !valid_name(name) {
        return None;
    }
    Some(PkgItem {
        name: name.into(),
        version: v.get("Version")?.as_str()?.into(),
        repo: "aur".into(),
        desc: v
            .get("Description")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .into(),
        size: 0,
        votes: v.get("NumVotes").and_then(Value::as_u64).unwrap_or(0),
        installed: installed.contains(name),
        outdated: v.get("OutOfDate").is_some_and(|o| !o.is_null()),
    })
}

/// Los paquetes de una respuesta de la API de AUR. Un error de la API (demasiados
/// resultados, por ejemplo) es un error explicado; lo buscado demasiado corto, nada.
pub fn parse_aur(body: &str, installed: &HashSet<String>) -> Result<Vec<PkgItem>, String> {
    let v: Value = serde_json::from_str(body).map_err(|_| UNREADABLE)?;
    if let Some(error) = v.get("error").and_then(Value::as_str) {
        return match error {
            "Too many package results." => Err(TOO_MANY.into()),
            "Query arg too small." => Ok(Vec::new()),
            _ => Err(format!("AUR no pudo buscar: {error}")),
        };
    }
    let results = v
        .get("results")
        .and_then(Value::as_array)
        .ok_or(UNREADABLE)?;
    Ok(results
        .iter()
        .filter_map(|r| aur_item(r, installed))
        .collect())
}

fn status(code: u16) -> String {
    format!("El sitio contestó con un error ({code}).")
}

/// Los mejores 5 de AUR para `q`. Con menos de 2 letras no se busca.
pub fn search_aur(t: &Tools, q: &str) -> Result<Vec<PkgItem>, String> {
    if q.chars().count() < 2 {
        return Ok(Vec::new());
    }
    let body = match (t.get)(&aur_search_url(q))? {
        (200, body) => body,
        (code, _) => return Err(status(code)),
    };
    // Sin la lista de instalados igual se muestran.
    let mine = installed(t).unwrap_or_default();
    Ok(best(parse_aur(&body, &mine)?, q))
}

/// Contesta la búsqueda `id` de `origin` con `search` (también si entra en pánico).
fn answer(
    id: u64,
    origin: &str,
    emit: &dyn Fn(Event),
    search: impl FnOnce() -> Result<Vec<PkgItem>, String>,
) {
    let result = panic::catch_unwind(AssertUnwindSafe(search))
        .unwrap_or_else(|payload| Err(format!("Falló la búsqueda: {}", panic_text(&*payload))));
    let (items, error) = match result {
        Ok(items) => (items, String::new()),
        Err(error) => (Vec::new(), error),
    };
    emit(Event::PkgResults {
        id,
        origin: origin.into(),
        items,
        error,
    });
}

/// El PKGBUILD de `name`: se busca su paquete base en la API (un paquete dividido no se
/// llama como su base) y se baja de su repositorio. Hasta 64 KiB, sin caracteres de control.
pub fn pkgbuild(t: &Tools, name: &str) -> Result<String, String> {
    if !valid_name(name) {
        return Err(BAD_NAME.into());
    }
    // Un `+` en la dirección sería un espacio.
    let body = match (t.get)(&format!("{AUR}rpc/v5/info/{}", encode(name)))? {
        (200, body) => body,
        (code, _) => return Err(status(code)),
    };
    let v: Value = serde_json::from_str(&body).map_err(|_| UNREADABLE)?;
    let base = v
        .get("results")
        .and_then(Value::as_array)
        .and_then(|r| r.first())
        .ok_or(NOT_IN_AUR)?
        .get("PackageBase")
        .and_then(Value::as_str)
        .filter(|base| valid_name(base))
        .ok_or(UNREADABLE)?;
    let url = format!("{AUR}cgit/aur.git/plain/PKGBUILD?h={}", encode(base));
    let text = match (t.get)(&url)? {
        (200, text) => text,
        (404, _) => return Err(NOT_IN_AUR.into()),
        (code, _) => return Err(status(code)),
    };
    let mut text: String = text
        .chars()
        .filter(|c| *c == '\n' || *c == '\t' || !c.is_control())
        .collect();
    if text.len() > MAX_PKGBUILD {
        let mut end = MAX_PKGBUILD;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    Ok(text)
}

/// Los caracteres de formato que dan vuelta el texto o no se ven (bidi, ancho cero): con
/// ellos una línea podría mostrar otra cosa que lo que dice.
fn invisible(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// Una línea de la salida como se ve en una terminal: lo que quedó después del último
/// retorno de carro, sin colores ni secuencias de terminal ni caracteres de control (los
/// tabuladores pasan a espacios), hasta 2000 caracteres.
pub fn clean(line: &str) -> String {
    let line = line.trim_end_matches(['\r', '\n']);
    let line = line.rsplit('\r').next().unwrap_or_default();
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    let csi = |chars: &mut std::iter::Peekable<std::str::Chars>| {
        for c in chars.by_ref() {
            if ('\u{40}'..='\u{7e}').contains(&c) {
                break;
            }
        }
    };
    while let Some(c) = chars.next() {
        match c {
            // CSI de un byte (C1): como `ESC [`.
            '\u{9b}' => csi(&mut chars),
            '\u{1b}' => match chars.next() {
                // CSI: parámetros hasta una letra final.
                Some('[') => csi(&mut chars),
                // OSC, DCS y parecidos: hasta BEL o ESC \.
                Some(']' | 'P' | '_' | '^' | 'X') => {
                    while let Some(c) = chars.next() {
                        if c == '\u{7}' {
                            break;
                        }
                        if c == '\u{1b}' {
                            chars.next_if_eq(&'\\');
                            break;
                        }
                    }
                }
                // Juego de caracteres: ESC ( B y parecidos.
                Some('(' | ')' | '*' | '+') => {
                    chars.next();
                }
                _ => {}
            },
            '\t' => out.push_str("    "),
            c if c.is_control() || invisible(c) => {}
            c => out.push(c),
        }
    }
    let out = out.trim_end();
    match out.char_indices().nth(MAX_LINE_CHARS) {
        Some((end, _)) => out[..end].to_string(),
        None => out.to_string(),
    }
}

/// Las etapas de una instalación, en orden: nombre, avance al entrar y tope mientras dura.
const PHASES: [(&str, u8, u8); 6] = [
    ("resolviendo", 5, 14),
    ("descargando", 15, 59),
    ("pkgbuild", 15, 24),
    ("compilando", 25, 59),
    ("verificando", 60, 79),
    ("instalando", 80, 99),
];

/// Si `line` es la de pacman bajando un paquete (` btop-1.4.8-1-x86_64 downloading...`), y
/// no algo que dice una compilación.
fn pacman_download(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    matches!(words.as_slice(), [_, "downloading..."])
}

/// La etapa que empieza con `line` (de pacman, paru, yay o makepkg, en inglés).
fn phase_of(line: &str) -> Option<&'static str> {
    let line = line.trim_start_matches(' ');
    let starts = |p: &[&str]| p.iter().any(|p| line.starts_with(p));
    let has = |p: &[&str]| p.iter().any(|p| line.contains(p));
    if starts(&[":: Resolving", ":: Synchronizing"]) || has(&["resolving dependencies"]) {
        Some("resolviendo")
    } else if starts(&[":: Downloading PKGBUILDs"]) || has(&["Downloaded PKGBUILD"]) {
        Some("pkgbuild")
    } else if starts(&[
        "==> Making package",
        "==> Retrieving sources",
        // Las funciones del PKGBUILD que corre makepkg; no el «==> Starting build: '…'» de
        // mkinitcpio, que pacman corre al actualizar el kernel.
        "==> Starting prepare()",
        "==> Starting build()",
        "==> Starting check()",
        "==> Starting package()",
    ]) {
        Some("compilando")
    } else if starts(&[":: Retrieving"]) || pacman_download(line) {
        Some("descargando")
    } else if has(&["checking keyring", "checking package integrity"]) {
        Some("verificando")
    } else if starts(&[":: Processing package changes", "installing ", "upgrading "]) {
        Some("instalando")
    } else {
        None
    }
}

/// Cómo va una instalación según su salida. La etapa es la de la última línea que nombra
/// una (paru instala las dependencias de los repos antes de compilar), salvo «resolviendo»,
/// que no vuelve después de otra (paru resuelve de nuevo al instalar lo que compiló). El
/// avance nunca baja: sube al entrar en una etapa y, de a poco, con cada línea.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Progress {
    pub phase: &'static str,
    pub pct: u8,
    lines: u32,
}

impl Progress {
    /// Anota `line` y dice si cambió la etapa o el avance.
    pub fn feed(&mut self, line: &str) -> bool {
        let before = (self.phase, self.pct);
        match phase_of(line) {
            Some("resolviendo") if !matches!(self.phase, "" | "resolviendo") => self.step(),
            Some(phase) if phase != self.phase => {
                let (_, start, _) = PHASES
                    .iter()
                    .find(|p| p.0 == phase)
                    .copied()
                    .unwrap_or_default();
                self.phase = phase;
                self.pct = self.pct.max(start);
                self.lines = 0;
            }
            _ => self.step(),
        }
        before != (self.phase, self.pct)
    }

    /// Una línea más de la misma etapa: cada 4, un punto más, hasta el tope de la etapa.
    fn step(&mut self) {
        self.lines += 1;
        let top = PHASES.iter().find(|p| p.0 == self.phase).map_or(0, |p| p.2);
        if self.lines.is_multiple_of(4) && self.pct < top {
            self.pct += 1;
        }
    }
}

/// Cuántas líneas de la salida se mandan: hasta `FLOW_LINES` por ventana de `FLOW_WINDOW`.
/// De las que no, al empezar la ventana siguiente (o al terminar) se avisa cuántas fueron y
/// se manda la última: lo último que dice un programa suele ser lo que importa.
#[derive(Debug)]
pub struct Flow {
    start: Instant,
    sent: u32,
    skipped: u64,
    last: Option<String>,
}

impl Flow {
    pub fn new(now: Instant) -> Flow {
        Flow {
            start: now,
            sent: 0,
            skipped: 0,
            last: None,
        }
    }

    /// Las líneas que hay que mandar por `line` en `now`.
    pub fn admit(&mut self, line: String, now: Instant) -> Vec<String> {
        let mut out = Vec::new();
        if now.duration_since(self.start) >= FLOW_WINDOW {
            out.extend(self.flush());
            self.start = now;
            self.sent = 0;
        }
        if self.sent < FLOW_LINES {
            self.sent += 1;
            out.push(line);
        } else {
            self.skipped += 1;
            self.last = Some(line);
        }
        out
    }

    /// Sin líneas nuevas: si ya pasó la ventana, lo salteado que falta avisar.
    pub fn tick(&mut self, now: Instant) -> Vec<String> {
        if now.duration_since(self.start) < FLOW_WINDOW {
            return Vec::new();
        }
        self.start = now;
        self.sent = 0;
        self.flush()
    }

    /// Lo que falta mandar de lo salteado: cuántas líneas no se ven y la última.
    pub fn flush(&mut self) -> Vec<String> {
        let hidden = std::mem::take(&mut self.skipped).saturating_sub(1);
        let mut out = Vec::new();
        if hidden > 0 {
            out.push(format!("… (+{hidden})"));
        }
        out.extend(self.last.take());
        out
    }
}

/// Corta en líneas limpias lo que llega de a pedazos. De una línea enorme guarda solo los
/// primeros 8 KiB; el resto se descarta sin guardarlo.
#[derive(Default)]
struct Splitter {
    line: Vec<u8>,
}

impl Splitter {
    fn push(&mut self, mut bytes: &[u8], out: &mut dyn FnMut(String)) {
        while let Some(i) = bytes.iter().position(|&b| b == b'\n') {
            self.keep(&bytes[..i]);
            out(clean(&String::from_utf8_lossy(&std::mem::take(
                &mut self.line,
            ))));
            bytes = &bytes[i + 1..];
        }
        self.keep(bytes);
    }

    fn keep(&mut self, bytes: &[u8]) {
        let room = MAX_LINE_BYTES.saturating_sub(self.line.len());
        self.line.extend_from_slice(&bytes[..bytes.len().min(room)]);
    }

    /// La última línea, si quedó sin salto.
    fn finish(&mut self, out: &mut dyn FnMut(String)) {
        if !self.line.is_empty() {
            out(clean(&String::from_utf8_lossy(&std::mem::take(
                &mut self.line,
            ))));
        }
    }
}

/// Espera a `child` hasta `timeout`; si se pasa, lo mata (con `group`, a todo su grupo de
/// procesos: lo que lanzó también).
fn wait_for(child: &mut Child, timeout: Duration, group: bool) -> io::Result<ExitStatus> {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait()? {
            Some(status) => return Ok(status),
            None if Instant::now() < deadline => thread::sleep(POLL),
            None => {
                if group {
                    use rustix::process::{Pid, Signal, kill_process_group};
                    let _ = kill_process_group(Pid::from_child(child), Signal::KILL);
                }
                let _ = child.kill();
                let _ = child.wait();
                return Err(io::Error::new(ErrorKind::TimedOut, "tardó demasiado"));
            }
        }
    }
}

/// Lee todo `pipe` en un hilo propio (un proceso que escribe mucho en una tubería no se
/// traba esperando que alguien lea la otra).
fn drain(pipe: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        let _ = tx.send(buf);
    });
    rx
}

/// Corre `command` sin entrada y devuelve cómo salió y lo que escribió.
pub(crate) fn collect(command: Command, timeout: Duration) -> io::Result<cmd::Output> {
    collect_in(command, timeout, false)
}

/// Como [`collect`], en un grupo de procesos propio: si se pasa de `timeout`, se corta
/// también lo que lanzó (un guion que corre otros programas).
pub(crate) fn collect_group(mut command: Command, timeout: Duration) -> io::Result<cmd::Output> {
    command.process_group(0);
    collect_in(command, timeout, true)
}

fn collect_in(mut command: Command, timeout: Duration, group: bool) -> io::Result<cmd::Output> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let status = wait_for(&mut child, timeout, group)?;
    let take = |rx: Receiver<Vec<u8>>| rx.recv_timeout(LINGER).unwrap_or_default();
    Ok(cmd::Output {
        status,
        stdout: take(stdout),
        stderr: take(stderr),
    })
}

/// El archivo de la salida de una instalación: lo que se le da al instalador para escribir
/// y, abierto aparte (con su propia posición), lo que lee el núcleo.
pub struct Output {
    writer: fs::File,
    reader: fs::File,
}

impl Output {
    /// Crea `path` (nuevo, `0600`) y lo abre para escribir y para leer.
    fn create(path: &Path) -> io::Result<Output> {
        let writer = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        let reader = fs::OpenOptions::new().read(true).write(true).open(path)?;
        Ok(Output { writer, reader })
    }
}

/// Cada cuánto se libera lo ya leído del archivo de la salida.
const FREE_EVERY: u64 = 1024 * 1024;

/// Corre `command` sin entrada con su salida (las dos) en el archivo `log` (`0600`),
/// le pasa su pid a `spawned` y la lee de ahí a medida que crece: cada línea va a `on` como `Some`, y cada rato sin
/// nada nuevo, `None`. Con un archivo, y no una tubería, si el núcleo se cae a mitad de
/// camino pacman sigue escribiendo y no muere (SIGPIPE). Lo ya leído se libera (el archivo
/// está en `XDG_RUNTIME_DIR`, en memoria). No tiene tiempo límite: una compilación puede
/// tardar horas, y cortar pacman a mitad de camino rompe el sistema.
fn stream(
    mut command: Command,
    log: &Output,
    spawned: &dyn Fn(u32),
    on: &mut dyn FnMut(Option<String>),
) -> io::Result<ExitStatus> {
    let reader = &log.reader;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(log.writer.try_clone()?)
        .stderr(log.writer.try_clone()?)
        .spawn()?;
    spawned(child.id());
    let mut free = |offset: u64, len: u64| {
        use rustix::fs::{FallocateFlags, fallocate};
        let flags = FallocateFlags::PUNCH_HOLE | FallocateFlags::KEEP_SIZE;
        // Si el sistema de archivos no sabe, queda como está.
        let _ = fallocate(reader, flags, offset, len);
    };
    // Otro paso de la misma instalación sigue desde donde quedó el anterior.
    let mut source = reader;
    let start = source.stream_position()?;
    follow(&mut source, start, &mut free, &mut child, on)
}

/// Lee la salida de `child` de `reader` (que está en `start`) a medida que crece (ver
/// [`stream`]) y libera con `free` lo ya leído. Si leer falla, espera igual a que `child`
/// termine (no lo corta: es pacman a mitad de camino) antes de devolver el error.
fn follow(
    reader: &mut dyn Read,
    start: u64,
    free: &mut dyn FnMut(u64, u64),
    child: &mut Child,
    on: &mut dyn FnMut(Option<String>),
) -> io::Result<ExitStatus> {
    let mut split = Splitter::default();
    let mut buf = vec![0u8; 64 * 1024];
    let (mut read, mut freed) = (start, start);
    let mut ended = None;
    // Sin esperarlo, quedaría un zombi y la instalación se daría por terminada con pacman
    // todavía corriendo. Escribe en un archivo: no se traba aunque nadie lo lea.
    let fail = |child: &mut Child, e: io::Error| {
        let _ = child.wait();
        Err(e)
    };
    loop {
        let n = match reader.read(&mut buf) {
            Ok(n) => n,
            Err(e) => return fail(child, e),
        };
        if n > 0 {
            split.push(&buf[..n], &mut |line| on(Some(line)));
            read += n as u64;
            if read - freed >= FREE_EVERY {
                free(freed, read - freed);
                freed = read;
            }
            continue;
        }
        if let Some(status) = ended {
            split.finish(&mut |line| on(Some(line)));
            return Ok(status);
        }
        // Al terminar se lee una vez más: lo último que escribió antes de salir.
        ended = match child.try_wait() {
            Ok(ended) => ended,
            Err(e) => return fail(child, e),
        };
        if ended.is_none() {
            on(None);
            thread::sleep(POLL * 5);
        }
    }
}

/// `text` entre comillas simples para `sh`.
fn sh_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Compara dos textos sin cortar en la primera diferencia (no se puede adivinar el token
/// por cuánto tarda en contestar).
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// 32 bytes al azar, en hexadecimal.
fn token() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Si `exe` (de `/proc/self/exe`) es un programa que se reemplazó o se borró mientras corre,
/// como al actualizar Smooty: el kernel le agrega " (deleted)".
fn replaced(exe: &Path) -> bool {
    exe.as_os_str().as_bytes().ends_with(b" (deleted)")
}

/// Quién tiene que haber lanzado al ayudante para que el socket le conteste.
#[derive(Clone, Debug, PartialEq)]
pub enum Parent {
    /// Un proceso que corre como root: `sudo`, que es setuid. Es lo de verdad.
    Root,
    /// Un proceso de este programa (para las pruebas, con un `sudo` de mentira).
    Exe(PathBuf),
}

/// Un proceso según `/proc`: su padre, su usuario efectivo, cuándo arrancó (en tics desde
/// el arranque de la PC: junto con el pid, lo identifica aunque el número se reuse) y su
/// programa (el de un proceso de root no se puede leer).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Proc {
    pub ppid: u32,
    pub euid: Option<u32>,
    pub start: u64,
    pub exe: Option<PathBuf>,
}

/// El valor de `key` en un `/proc/<pid>/status` (`PPid:\t1234`).
fn status_value<'a>(status: &'a str, key: &str) -> Option<&'a str> {
    status.lines().find_map(|line| {
        let (k, v) = line.split_once(':')?;
        (k == key).then(|| v.trim())
    })
}

/// El padre de un proceso, según su `status`.
pub fn status_ppid(status: &str) -> Option<u32> {
    status_value(status, "PPid")?.parse().ok()
}

/// El usuario efectivo de un proceso, según su `status` (`Uid: real efectivo guardado fs`).
pub fn status_euid(status: &str) -> Option<u32> {
    status_value(status, "Uid")?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

/// El padre (campo 4) y el arranque (campo 22) de un `/proc/<pid>/stat`. El nombre (campo
/// 2) va entre paréntesis y puede tener espacios o paréntesis: se cuenta desde el último.
pub fn stat_fields(stat: &str) -> Option<(u32, u64)> {
    let rest = &stat[stat.rfind(')')? + 1..];
    let fields: Vec<&str> = rest.split_whitespace().collect();
    Some((fields.get(1)?.parse().ok()?, fields.get(19)?.parse().ok()?))
}

/// Lo que dice `/proc` de `pid`, si existe.
pub fn read_proc(pid: u32) -> Option<Proc> {
    if pid == 0 {
        return None;
    }
    let at = |what: &str| PathBuf::from(format!("/proc/{pid}/{what}"));
    let (ppid, start) = stat_fields(&fs::read_to_string(at("stat")).ok()?)?;
    let status = fs::read_to_string(at("status")).unwrap_or_default();
    Some(Proc {
        ppid,
        euid: status_euid(&status),
        start,
        exe: fs::read_link(at("exe")).ok(),
    })
}

/// Un proceso que el núcleo lanzó para esta instalación: un `sudo` (el ayudante es su
/// hijo) o paru/yay (lanzan el `sudo` cuyo hijo es el ayudante).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spawned {
    pub pid: u32,
    pub start: u64,
    pub sudo: bool,
}

/// Borra de `<runtime>/smooty/` las carpetas `pkg-<pid>` que dejaron núcleos que ya no
/// están (se cayeron a mitad de una instalación). Solo carpetas de verdad, sin seguir
/// enlaces.
pub fn sweep(runtime: &Path) {
    let smooty = runtime.join("smooty");
    let Ok(entries) = fs::read_dir(&smooty) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name
            .to_str()
            .and_then(|n| n.strip_prefix("pkg-"))
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        let real_dir = entry.file_type().is_ok_and(|t| t.is_dir());
        if !real_dir || pid == std::process::id() || Path::new(&format!("/proc/{pid}")).exists() {
            continue;
        }
        let dir = entry.path();
        if let Ok(files) = fs::read_dir(&dir) {
            // Los enlaces se borran, no se siguen.
            for file in files.flatten() {
                let _ = fs::remove_file(file.path());
            }
        }
        let _ = fs::remove_dir(&dir);
    }
}

/// Si el socket le contesta al proceso `pid` (de `uid`), mirando `/proc` con `look`. Tiene
/// que ser de este usuario (`me`), ser el ayudante (`exe`, ya resuelto) y su padre tiene que
/// ser como dice `parent` (de root: `sudo`) y ser un proceso que lanzó el núcleo
/// (`spawned`: el `sudo` mismo) o el hijo de uno (el `sudo` que lanzó paru o yay). Los
/// arranques comparan el mismo proceso aunque se reuse el número, y al final se mira que
/// quien llamó siga siendo el mismo. Un `build()` de AUR no tiene cómo: el ayudante que
/// corra (o el que corra un `sudo` suyo) no es hijo de ningún proceso nuestro, y uno que
/// quedó huérfano pasa a ser hijo de init (o de `systemd --user`).
pub fn trusted(
    pid: u32,
    uid: u32,
    me: u32,
    exe: &Path,
    parent: &Parent,
    spawned: &[Spawned],
    look: &dyn Fn(u32) -> Option<Proc>,
) -> bool {
    if uid != me {
        return false;
    }
    let Some(peer) = look(pid) else {
        return false;
    };
    if peer.exe.as_deref() != Some(exe) {
        return false;
    }
    let Some(p) = look(peer.ppid) else {
        return false;
    };
    let parent_ok = match parent {
        Parent::Root => p.euid == Some(0),
        Parent::Exe(path) => p.exe.as_deref() == Some(path.as_path()),
    };
    let ours = |pid: u32, start: u64, sudo: bool| {
        spawned
            .iter()
            .any(|s| s.pid == pid && s.start == start && s.sudo == sudo)
    };
    let tied = ours(peer.ppid, p.start, true)
        || look(p.ppid).is_some_and(|g| ours(p.ppid, g.start, false));
    parent_ok
        && tied
        && look(pid).is_some_and(|again| again.start == peer.start && again.ppid == peer.ppid)
}

/// Si vale la pena esperar a que se anote el padre de quien llamó: solo si es el ayudante,
/// su padre es como dice `parent` (de root: un `sudo`) y ese padre lo lanzó el núcleo
/// mismo (`core`), recién, sin tiempo de anotarlo. Cualquier otro se rechaza enseguida:
/// así no puede ocupar los lugares del socket esperando.
fn worth_waiting(
    pid: u32,
    core: u32,
    exe: &Path,
    parent: &Parent,
    look: &dyn Fn(u32) -> Option<Proc>,
) -> bool {
    let Some(peer) = look(pid).filter(|peer| peer.exe.as_deref() == Some(exe)) else {
        return false;
    };
    look(peer.ppid).is_some_and(|p| {
        p.ppid == core
            && match parent {
                Parent::Root => p.euid == Some(0),
                Parent::Exe(path) => p.exe.as_deref() == Some(path.as_path()),
            }
    })
}

/// Lo que mira el socket antes de dar la contraseña.
struct Door {
    token: String,
    uid: u32,
    exe: PathBuf,
    parent: Parent,
    /// Los procesos que lanzó el núcleo (ver [`trusted`]).
    spawned: Mutex<Vec<Spawned>>,
}

/// Lo que guarda el socket: la contraseña y cuántas veces más puede darla (`None`: todas
/// las que pidan).
struct Vault {
    password: Secret,
    left: Option<u32>,
    /// Pidieron la contraseña cuando ya no se podía dar (sudo reintentando una incorrecta).
    /// Esas conexiones quedan abiertas sin respuesta hasta que se corta el `sudo`.
    retried: bool,
    held: Vec<UnixStream>,
}

/// El socket que le da la contraseña al ayudante de `sudo` durante una instalación. Al
/// soltarse deja de atender y borra el socket, el enlace del ayudante y la contraseña.
pub struct Askpass {
    sock: PathBuf,
    link: PathBuf,
    /// El guion de makepkg, si se hizo (ver [`Askpass::makepkg`]).
    wrapper: Option<PathBuf>,
    /// Donde va la salida de la instalación (ver [`stream`]), y el archivo abierto.
    log: PathBuf,
    output: Output,
    token: String,
    vault: Arc<Mutex<Vault>>,
    door: Arc<Door>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Askpass {
    /// Abre el socket en `<runtime>/smooty/pkg-<pid>/` (privada) y deja ahí el enlace del
    /// ayudante a `exe`. Mientras valida, da la contraseña una sola vez: si es incorrecta,
    /// `sudo` no la prueba tres veces (y no bloquea la cuenta por intentos fallidos). Solo le
    /// contesta al ayudante lanzado como dice `parent` (ver [`trusted`]).
    pub fn start(
        runtime: &Path,
        exe: &Path,
        password: Secret,
        parent: Parent,
    ) -> io::Result<Askpass> {
        let token = token()?;
        let uid = files::my_uid()?;
        // `/proc/<pid>/exe` del ayudante es el programa ya resuelto.
        let real = fs::canonicalize(exe)?;
        let sub = format!("pkg-{}", std::process::id());
        let dir = files::private_dir_in(runtime, &sub, uid)?;
        let sock = dir.join("askpass.sock");
        let link = dir.join(ASKPASS);
        let log = dir.join("salida.log");
        let open = || -> io::Result<(UnixListener, Output)> {
            // Lo que haya dejado un núcleo anterior con el mismo número.
            for old in [&sock, &link, &log, &dir.join(MAKEPKG_WRAPPER)] {
                let _ = fs::remove_file(old);
            }
            symlink(exe, &link)?;
            let listener = UnixListener::bind(&sock)?;
            fs::set_permissions(&sock, fs::Permissions::from_mode(0o600))?;
            listener.set_nonblocking(true)?;
            Ok((listener, Output::create(&log)?))
        };
        let (listener, output) = open().inspect_err(|_| {
            let _ = fs::remove_file(&sock);
            let _ = fs::remove_file(&link);
            let _ = fs::remove_file(&log);
            let _ = fs::remove_dir(&dir);
        })?;
        let vault = Arc::new(Mutex::new(Vault {
            password,
            left: Some(1),
            retried: false,
            held: Vec::new(),
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let door = Arc::new(Door {
            token: token.clone(),
            uid,
            exe: real,
            parent,
            spawned: Mutex::new(Vec::new()),
        });
        let thread = {
            let (vault, stop, door) = (vault.clone(), stop.clone(), door.clone());
            thread::spawn(move || serve_askpass(&listener, &door, &vault, &stop))
        };
        Ok(Askpass {
            sock,
            link,
            wrapper: None,
            log,
            output,
            token,
            vault,
            door,
            stop,
            thread: Some(thread),
        })
    }

    /// Las variables con las que `sudo` encuentra al ayudante y el ayudante al socket.
    pub fn vars(&self) -> [(&'static str, &OsStr); 3] {
        [
            ("SUDO_ASKPASS", self.link.as_os_str()),
            (SOCK_VAR, self.sock.as_os_str()),
            (TOKEN_VAR, OsStr::new(&self.token)),
        ]
    }

    /// Deja en la carpeta privada un guion que corre `makepkg` sin `SUDO_ASKPASS` ni las
    /// variables del socket, para pasárselo a paru o yay con `--makepkg`: así el `build()`
    /// de un PKGBUILD (y lo que baje: npm, pip, cargo…) no las ve. Lo devuelve.
    pub fn makepkg(&mut self, makepkg: &Path) -> io::Result<PathBuf> {
        let Some(dir) = self.link.parent() else {
            return Err(io::Error::other("sin carpeta"));
        };
        let path = dir.join(MAKEPKG_WRAPPER);
        let _ = fs::remove_file(&path);
        let text = format!(
            "#!/bin/sh\nunset SUDO_ASKPASS {SOCK_VAR} {TOKEN_VAR}\nexec {} \"$@\"\n",
            sh_quote(&makepkg.to_string_lossy())
        );
        self.wrapper = Some(path.clone());
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o700)
            .open(&path)?;
        file.write_all(text.as_bytes())?;
        Ok(path)
    }

    /// Si, validando, la volvieron a pedir: sudo está reintentando una contraseña incorrecta.
    pub fn retried(&self) -> bool {
        self.vault.lock().unwrap_or_else(|e| e.into_inner()).retried
    }

    /// Anota un proceso que lanzó el núcleo: un `sudo` (`sudo`) o paru/yay. Solo a los
    /// ayudantes que cuelgan de ellos se les da la contraseña (ver [`trusted`]).
    pub fn allow(&self, pid: u32, sudo: bool) {
        if let Some(proc) = read_proc(pid) {
            self.door
                .spawned
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(Spawned {
                    pid,
                    start: proc.start,
                    sudo,
                });
        }
    }

    /// Cierra las llamadas que quedaron sin respuesta (ver [`Askpass::retried`]).
    pub fn release(&self) {
        self.vault
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .held
            .clear();
    }

    /// La contraseña ya se validó: se da todas las veces que la pidan.
    pub fn unlimit(&self) {
        self.vault.lock().unwrap_or_else(|e| e.into_inner()).left = None;
    }
}

impl Drop for Askpass {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let _ = fs::remove_file(&self.sock);
        let _ = fs::remove_file(&self.link);
        if let Some(wrapper) = &self.wrapper {
            let _ = fs::remove_file(wrapper);
        }
        // Vacío antes de borrarlo (con el archivo que se tiene abierto, no por el nombre): un
        // demonio que se quedó con la salida (lo lanzó un hook) no sigue ocupando memoria con
        // lo escrito.
        let _ = self.output.writer.set_len(0);
        let _ = fs::remove_file(&self.log);
        if let Some(dir) = self.link.parent() {
            let _ = fs::remove_dir(dir);
        }
        let mut vault = self.vault.lock().unwrap_or_else(|e| e.into_inner());
        cmd::wipe_string(&mut vault.password.0);
        // Una conexión que todavía atiende un hilo ya no recibe nada.
        vault.left = Some(0);
        vault.held.clear();
        cmd::wipe_string(&mut self.token);
    }
}

/// Atiende el socket hasta que se levanta `stop`: cada conexión en su hilo, hasta
/// `MAX_CALLERS` a la vez (las de más se cierran).
fn serve_askpass(
    listener: &UnixListener,
    door: &Arc<Door>,
    vault: &Arc<Mutex<Vault>>,
    stop: &AtomicBool,
) {
    let busy = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                if busy.fetch_add(1, Ordering::SeqCst) >= MAX_CALLERS {
                    busy.fetch_sub(1, Ordering::SeqCst);
                    continue;
                }
                let (door, vault, busy) = (door.clone(), vault.clone(), busy.clone());
                thread::spawn(move || {
                    let _ = answer_askpass(stream, &door, &vault);
                    busy.fetch_sub(1, Ordering::SeqCst);
                });
            }
            // Nadie llamó (o falló una llamada): se vuelve a mirar en un rato.
            Err(_) => thread::sleep(POLL),
        }
    }
}

/// Mira quién llamó (ver [`trusted`]), lee el token (una línea) y, si es el de esta
/// instalación y todavía se puede, contesta con la contraseña. Si no, cierra sin decir nada.
fn answer_askpass(mut stream: UnixStream, door: &Door, vault: &Mutex<Vault>) -> io::Result<()> {
    let cred = rustix::net::sockopt::socket_peercred(&stream)?;
    let pid = u32::try_from(cred.pid.as_raw_pid()).unwrap_or(0);
    let uid = cred.uid.as_raw();
    // Recién lanzado, el `sudo` puede llamar antes de que se lo anote: se espera un poco,
    // solo si cuelga de un `sudo` que lanzó el núcleo mismo (ver [`worth_waiting`]).
    let since = Instant::now();
    let core = std::process::id();
    loop {
        let spawned = door
            .spawned
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if trusted(
            pid,
            uid,
            door.uid,
            &door.exe,
            &door.parent,
            &spawned,
            &read_proc,
        ) {
            break;
        }
        if since.elapsed() > TIE_WAIT
            || uid != door.uid
            || !worth_waiting(pid, core, &door.exe, &door.parent, &read_proc)
        {
            return Ok(());
        }
        thread::sleep(POLL / 2);
    }
    let token = door.token.as_str();
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(CALLER_TIMEOUT))?;
    stream.set_write_timeout(Some(CALLER_TIMEOUT))?;
    // El ayudante manda el token y una línea, y cierra su lado.
    let mut got = Vec::new();
    (&mut stream)
        .take(token.len() as u64 + 2)
        .read_to_end(&mut got)?;
    let got = got.strip_suffix(b"\n").unwrap_or(&got);
    if !same(got, token.as_bytes()) {
        return Ok(());
    }
    let mut vault = vault.lock().unwrap_or_else(|e| e.into_inner());
    match &mut vault.left {
        // Sin contestar ni cerrar: si el ayudante terminara sin nada, PAM anotaría otro
        // intento fallido antes de que se corte el `sudo`.
        Some(0) => {
            vault.retried = true;
            vault.held.push(stream);
            return Ok(());
        }
        Some(left) => *left -= 1,
        None => {}
    }
    stream.write_all(vault.password.0.as_bytes())
}

/// Lo que hace el ayudante: pide la contraseña al socket `sock` con `token`. Vacía es un
/// error (sudo no tiene que probar nada).
pub fn ask(sock: &Path, token: &str) -> io::Result<Vec<u8>> {
    let mut stream = UnixStream::connect(sock)?;
    stream.set_read_timeout(Some(ASK_TIMEOUT))?;
    stream.set_write_timeout(Some(ASK_TIMEOUT))?;
    stream.write_all(format!("{token}\n").as_bytes())?;
    stream.shutdown(std::net::Shutdown::Write)?;
    // Con lugar de antemano: si el vector creciera, la copia vieja quedaría sin borrar. Una
    // contraseña de más de 4 KiB no es de nadie.
    let mut password = Vec::with_capacity(4097);
    if let Err(e) = (&mut stream).take(4096).read_to_end(&mut password) {
        cmd::wipe(&mut password);
        return Err(e);
    }
    if password.is_empty() {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "sin contraseña",
        ));
    }
    Ok(password)
}

/// Lo que dijo la salida de una instalación que sirve para explicar un fallo: la última línea
/// de error y si alguna línea dijo que un espejo no tiene un archivo (404: las bases están
/// viejas), que no hay red (sin el sitio o sin respuesta) o que falló una firma.
#[derive(Debug, Default)]
pub(crate) struct Said {
    last_error: String,
    not_found: bool,
    offline: bool,
    signature: bool,
}

impl Said {
    /// Anota una línea de la salida.
    pub fn hear(&mut self, line: &str) {
        if let Some(e) = error_in(line) {
            self.last_error = e.to_string();
        }
        let has = |p: &[&str]| p.iter().any(|p| line.contains(p));
        // Por qué no se bajó un archivo, solo de lo que dice pacman al bajarlo (`failed
        // retrieving file '…' from … : <motivo>`): un «timed out» de una compilación no cuenta.
        if has(&["failed retrieving file"]) {
            self.not_found |= has(&["returned error: 404"]);
            self.offline |= has(&["Could not resolve host", "timed out", "Timeout was reached"]);
        }
        self.signature |= has(&["(PGP signature)", "unknown trust"]);
    }

    /// Lo que se le muestra a la persona cuando la instalación falla, para lo que se
    /// reconoce, en palabras claras; si no, la última línea de error y, sin ninguna, cómo
    /// terminó.
    pub fn reason(&self, status: ExitStatus) -> String {
        let last = self.last_error.as_str();
        let says = |p: &[&str]| p.iter().any(|p| last.contains(p));
        let retrieving = says(&["failed retrieving file", "failed to retrieve some files"]);
        if says(&["unable to lock database"]) {
            LOCKED.into()
        } else if self.signature {
            SIGNATURE.into()
        } else if says(&["failed to synchronize"]) {
            NO_NETWORK.into()
        } else if retrieving && self.not_found {
            STALE_DB.into()
        } else if says(&["conflicting files"]) {
            CONFLICT.into()
        } else if says(&[
            "unresolvable package conflicts",
            "could not satisfy dependencies",
            "conflicting dependencies",
        ]) {
            DEPENDENCIES.into()
        } else if says(&["not enough free disk space", "too full"]) {
            NO_SPACE.into()
        } else if retrieving && self.offline {
            NO_NETWORK.into()
        } else if !last.is_empty() {
            last.into()
        } else {
            match status.code() {
                Some(code) => format!("El instalador terminó con el código {code}."),
                None => CUT_OFF.into(),
            }
        }
    }
}

/// El error que dice `line`, si dice uno (`error: …` de pacman y paru, `==> ERROR: …` de
/// makepkg).
fn error_in(line: &str) -> Option<&str> {
    let line = line.trim_start();
    line.strip_prefix("error:")
        .or_else(|| line.strip_prefix("==> ERROR:"))
        .map(str::trim)
        .filter(|e| !e.is_empty())
}

/// El valor de `key` en la sección `[Desktop Entry]` de un `.desktop`.
fn desktop_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let mut inside = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
        } else if inside
            && let Some((k, v)) = line.split_once('=')
            && k.trim() == key
        {
            return Some(v.trim());
        }
    }
    None
}

/// Las apps que trajo `name`: sus `.desktop` de `share/applications` que se muestran.
fn apps(t: &Tools, name: &str) -> Vec<PkgApp> {
    let Ok(out) = t.pacman(&["-Qlq", "--", name]) else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|path| path.contains("/share/applications/") && path.ends_with(".desktop"))
        .filter_map(|path| {
            let text = fs::read_to_string(path).ok()?;
            let hidden = |key| desktop_value(&text, key) == Some("true");
            if hidden("NoDisplay") || hidden("Hidden") {
                return None;
            }
            Some(PkgApp {
                name: desktop_value(&text, "Name")?.into(),
                desktop: path.into(),
            })
        })
        .collect()
}

/// Por qué `sudo -v` no aceptó la contraseña.
#[derive(Debug, PartialEq)]
enum Refusal {
    Mal,
    Locked,
    NotSudoer,
    Other(String),
}

/// Lo que dijo `sudo` al rechazar (en inglés). Sin nada que reconocer, su última línea.
fn refusal(stderr: &str) -> Refusal {
    let says = |p: &[&str]| p.iter().any(|p| stderr.contains(p));
    if says(&["account is locked", "locked due to", "temporarily locked"]) {
        Refusal::Locked
    } else if says(&["incorrect password attempt", "Sorry, try again."]) {
        Refusal::Mal
    } else if says(&["not in the sudoers", "may not run sudo", "not allowed to"]) {
        Refusal::NotSudoer
    } else {
        match stderr.lines().map(str::trim).rfind(|l| !l.is_empty()) {
            Some(line) => Refusal::Other(clean(line)),
            None => Refusal::Mal,
        }
    }
}

/// Valida la contraseña con `sudo -k -A -v`. Si sudo la vuelve a pedir (era incorrecta y
/// reintenta), se lo corta sin contestarle: así PAM no anota un segundo intento fallido
/// (pam_faillock bloquea la cuenta a los 3).
fn validate(t: &Tools, sudo: &Path, askpass: &Askpass) -> Result<(), Refusal> {
    let mut check = t.command(sudo);
    check
        .args(["-k", "-A", "-v"])
        .envs(askpass.vars())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = check.spawn().map_err(|e| match e.kind() {
        ErrorKind::NotFound => Refusal::Other(NO_SUDO.into()),
        _ => Refusal::Other(format!("No se pudo validar la contraseña: {e}")),
    })?;
    askpass.allow(child.id(), true);
    let stderr = drain(child.stderr.take());
    let deadline = Instant::now() + VALIDATE_TIMEOUT;
    let status = loop {
        if askpass.retried() {
            // sudo es de la persona (su usuario real): se lo puede cortar. Después se cierra
            // la llamada que quedó sin respuesta: el ayudante termina y suelta el stderr de
            // sudo, y lo que dijo (una cuenta bloqueada) gana sobre «contraseña incorrecta».
            let _ = child.kill();
            let _ = child.wait();
            askpass.release();
            let stderr = stderr.recv_timeout(LINGER).unwrap_or_default();
            return Err(match refusal(&String::from_utf8_lossy(&stderr)) {
                Refusal::Locked => Refusal::Locked,
                _ => Refusal::Mal,
            });
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => thread::sleep(POLL),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Refusal::Other(
                    "No se pudo validar la contraseña: sudo no respondió.".into(),
                ));
            }
        }
    };
    if status.success() {
        return Ok(());
    }
    let stderr = stderr.recv_timeout(LINGER).unwrap_or_default();
    Err(refusal(&String::from_utf8_lossy(&stderr)))
}

/// De dónde se instala.
enum Origin {
    Repo,
    Aur(&'static str),
}

/// Lo listo para correr con `sudo`: el socket con la contraseña ya validada (se da todas las
/// veces que la pidan) y, para paru o yay, el guion de makepkg.
pub(crate) struct Authorized {
    pub askpass: Askpass,
    pub wrapper: PathBuf,
}

/// Lo común antes de correr algo con `sudo` para el pedido `id`: que pacman no esté ocupado,
/// la contraseña (vacía o con saltos de línea, ni se prueba), `XDG_RUNTIME_DIR`, que este
/// programa no se haya reemplazado, el socket (y, con `aur`, el guion de makepkg) y la
/// validación con `sudo -k -A -v`. Cuenta con `pkg_state` lo que pasa (`validando`, `mal` o
/// el error) y, si no se puede seguir, devuelve `None` sin dejar nada.
pub(crate) fn authorize(
    t: &Tools,
    id: u64,
    sudo: &Path,
    password: Secret,
    aur: bool,
    emit: &dyn Fn(Event),
) -> Option<Authorized> {
    let fail = |msg: &str| {
        emit(failed(id, msg));
        None
    };
    if t.fixed(LOCK).exists() {
        return fail(LOCKED);
    }
    if password.0.is_empty() || password.0.contains(['\n', '\r', '\0']) {
        emit(state(id, "mal", "", 0));
        return None;
    }
    let Some(runtime) = &t.runtime else {
        return fail("No se pudo preparar la instalación: falta XDG_RUNTIME_DIR.");
    };
    // El ayudante es un enlace a este programa: si ya no está, sudo no lo encuentra.
    if replaced(&t.exe) {
        return fail(UPDATED);
    }
    let mut askpass = match Askpass::start(runtime, &t.exe, password, t.parent.clone()) {
        Ok(askpass) => askpass,
        Err(e) => return fail(&format!("No se pudo preparar la instalación: {e}")),
    };
    let wrapper = if aur {
        match askpass.makepkg(&t.fixed(MAKEPKG)) {
            Ok(wrapper) => wrapper,
            Err(e) => return fail(&format!("No se pudo preparar la instalación: {e}")),
        }
    } else {
        PathBuf::new()
    };

    emit(state(id, "validando", "", 0));
    if let Err(refusal) = validate(t, sudo, &askpass) {
        drop(askpass);
        return match refusal {
            Refusal::Mal => {
                emit(state(id, "mal", "", 0));
                None
            }
            Refusal::Locked => fail(ACCOUNT_LOCKED),
            Refusal::NotSudoer => fail(NOT_SUDOER),
            Refusal::Other(msg) => fail(&msg),
        };
    }
    askpass.unlimit();
    Some(Authorized { askpass, wrapper })
}

/// paru o yay (`prog`, que es `helper`) con `args`, sin revisar el PKGBUILD (paru lo
/// mostraría aun con `--noconfirm`), con el guion de makepkg y con `sudo -A`.
pub(crate) fn aur_command(
    t: &Tools,
    prog: &Path,
    helper: &str,
    wrapper: &Path,
    args: &[&str],
) -> Command {
    let mut c = t.command(prog);
    c.args(args);
    if helper == "paru" {
        c.arg("--skipreview");
    }
    c.arg("--makepkg").arg(wrapper).args(["--sudoflags", "-A"]);
    c
}

/// Corre los pasos de una instalación y cuenta cómo va con `pkg_state` y `pkg_out`: la
/// etapa y el avance siguen de un paso al otro, y para explicar un fallo se queda con lo que
/// dijo el último paso (ver [`Said`]).
pub(crate) struct Runner<'a> {
    id: u64,
    emit: &'a dyn Fn(Event),
    progress: Progress,
    flow: Flow,
    said: Said,
}

impl<'a> Runner<'a> {
    /// Avisa que empieza a correr.
    pub fn start(id: u64, emit: &'a dyn Fn(Event)) -> Runner<'a> {
        emit(state(id, "corriendo", "", 0));
        Runner {
            id,
            emit,
            progress: Progress::default(),
            flow: Flow::new(Instant::now()),
            said: Said::default(),
        }
    }

    fn out(&self, lines: Vec<String>) {
        for line in lines {
            (self.emit)(Event::PkgOut { id: self.id, line });
        }
    }

    /// Muestra en la salida el comando de un paso, antes de correrlo: después de lo que
    /// faltaba del paso anterior y siempre, aunque la salida venga salteada.
    pub fn show(&mut self, command: &str) {
        let mut lines = self.flow.flush();
        lines.push(format!("$ {command}"));
        self.out(lines);
    }

    /// Corre `command` con las variables del socket, sin tiempo límite (ver [`stream`]).
    /// `sudo` dice si es un `sudo` (si no, paru o yay, que lanzan el suyo). Cada línea
    /// limpia pasa también por `seen`.
    pub fn step(
        &mut self,
        mut command: Command,
        askpass: &Askpass,
        sudo: bool,
        seen: &mut dyn FnMut(&str),
    ) -> io::Result<ExitStatus> {
        self.said = Said::default();
        command.envs(askpass.vars());
        let spawned = |pid| askpass.allow(pid, sudo);
        stream(command, &askpass.output, &spawned, &mut |line| {
            let Some(line) = line else {
                let lines = self.flow.tick(Instant::now());
                self.out(lines);
                return;
            };
            seen(&line);
            self.said.hear(&line);
            let changed = self.progress.feed(&line);
            let lines = self.flow.admit(line, Instant::now());
            self.out(lines);
            if changed {
                (self.emit)(state(
                    self.id,
                    "corriendo",
                    self.progress.phase,
                    self.progress.pct,
                ));
            }
        })
    }

    /// Termina: manda lo que faltaba de la salida y devuelve el `pkg_state` final según
    /// `result` (el último paso que se corrió): si salió bien, el que arma `ok` con la etapa;
    /// si no, el error.
    pub fn finish(
        mut self,
        result: io::Result<ExitStatus>,
        ok: impl FnOnce(&'static str) -> Event,
    ) -> Event {
        let lines = self.flow.flush();
        self.out(lines);
        match result {
            Ok(status) if status.success() => ok(self.progress.phase),
            Ok(status) => failed(self.id, &self.said.reason(status)),
            Err(e) => failed(self.id, &format!("No se pudo correr el instalador: {e}")),
        }
    }
}

/// Instala el paquete de `job` y cuenta cómo va con `pkg_state` y `pkg_out`. Antes de
/// correr nada revisa el nombre, que esté lo necesario y que pacman no esté ocupado, y
/// valida la contraseña con `sudo -k -A -v`: si no sirve, `mal`.
pub fn install(t: &Tools, job: Job, emit: &dyn Fn(Event)) {
    let id = job.id;
    let fail = |msg: &str| emit(failed(id, msg));
    if !valid_name(&job.name) {
        return fail(BAD_NAME);
    }
    let origin = match job.origin.as_str() {
        "repo" => Origin::Repo,
        "aur" => match t.helper() {
            "" => return fail(NO_HELPER),
            helper => Origin::Aur(helper),
        },
        _ => return fail(BAD_ORIGIN),
    };
    let Some(sudo) = t.program(SUDO) else {
        return fail(NO_SUDO);
    };
    let prog = match origin {
        Origin::Repo => t.program(PACMAN).ok_or(NO_PACMAN),
        Origin::Aur(helper) => t.program(&format!("/usr/bin/{helper}")).ok_or(NO_HELPER),
    };
    let prog = match prog {
        Ok(prog) => prog,
        Err(msg) => return fail(msg),
    };
    let aur = matches!(origin, Origin::Aur(_));
    let Some(ready) = authorize(t, id, &sudo, job.password, aur, emit) else {
        return;
    };

    let base = ["-S", "--needed", "--noconfirm", "--color", "never"];
    let mut command = match origin {
        Origin::Repo => {
            let mut c = t.command(&sudo);
            c.arg("-A").arg(&prog).args(base);
            c
        }
        Origin::Aur(helper) => aur_command(t, &prog, helper, &ready.wrapper, &base),
    };
    command.arg("--").arg(&job.name);

    let mut runner = Runner::start(id, emit);
    let result = runner.step(command, &ready.askpass, !aur, &mut |_| {});
    // Ya no hace falta: se borra antes de avisar cómo terminó.
    drop(ready);
    emit(runner.finish(result, |phase| Event::PkgState {
        id,
        state: "ok".into(),
        phase: phase.into(),
        pct: 100,
        error: String::new(),
        apps: apps(t, &job.name),
        reboot: None,
    }));
}

/// El último de los pedidos que se juntaron en `rx`, esperando si no hay ninguno.
fn latest<T>(rx: &Receiver<T>) -> Option<T> {
    let mut next = rx.recv().ok()?;
    while let Ok(newer) = rx.try_recv() {
        next = newer;
    }
    Some(next)
}

/// La instalación `id` está en `state` (sin error ni apps).
fn state(id: u64, state: &str, phase: &str, pct: u8) -> Event {
    Event::PkgState {
        id,
        state: state.into(),
        phase: phase.into(),
        pct,
        error: String::new(),
        apps: Vec::new(),
        reboot: None,
    }
}

/// La instalación `id` no se pudo hacer por `msg`.
pub(crate) fn failed(id: u64, msg: &str) -> Event {
    Event::PkgState {
        id,
        state: "error".into(),
        phase: String::new(),
        pct: 0,
        error: msg.into(),
        apps: Vec::new(),
        reboot: None,
    }
}

/// Una instalación a la vez entre Paquetes y «Actualizar todo»: los dos trabajadores
/// comparten este candado.
#[derive(Clone, Default)]
pub struct OneAtATime(Arc<AtomicBool>);

impl OneAtATime {
    /// El turno, si no hay otra instalación en curso; se suelta al soltar lo que devuelve.
    pub(crate) fn take(&self) -> Option<Busy> {
        (!self.0.swap(true, Ordering::SeqCst)).then(|| Busy(self.0.clone()))
    }
}

/// Se suelta al terminar una instalación, también si entra en pánico.
pub(crate) struct Busy(Arc<AtomicBool>);

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Corre `work` (una instalación `id`) en su hilo con el turno `guard`; si entra en pánico,
/// lo cuenta como el error de esa instalación.
pub(crate) fn spawn_install(
    guard: Busy,
    id: u64,
    emit: Emit,
    work: impl FnOnce(&dyn Fn(Event)) + Send + 'static,
) {
    thread::spawn(move || {
        let _guard = guard;
        let done = panic::catch_unwind(AssertUnwindSafe(|| work(&*emit)));
        if let Err(payload) = done {
            let msg = format!("Falló la instalación: {}", panic_text(&*payload));
            emit(failed(id, &msg));
        }
    });
}

/// Atiende los pedidos hasta que se suelta el `Sender`. Cada cosa en su hilo: la búsqueda
/// en los repos (al instante, y después le pasa la misma a AUR, para que llegue en ese
/// orden), la de AUR (por internet), los PKGBUILD y la instalación (una a la vez, también
/// con «Actualizar todo»: ver [`OneAtATime`]). De las búsquedas que se juntan mientras se
/// contesta una, solo importa la última.
pub fn run(tools: Tools, turn: OneAtATime, rx: Receiver<PkgMsg>, emit: Emit) {
    if let Some(runtime) = &tools.runtime {
        sweep(runtime);
    }
    let tools = Arc::new(tools);
    emit(Event::PkgHelper {
        aur: tools.helper().into(),
    });
    let (aur_tx, aur_rx) = mpsc::channel::<(u64, String)>();
    {
        let (tools, emit) = (tools.clone(), emit.clone());
        thread::spawn(move || {
            while let Some((id, q)) = latest(&aur_rx) {
                answer(id, "aur", &*emit, || search_aur(&tools, &q));
            }
        });
    }
    let (repo_tx, repo_rx) = mpsc::channel::<(u64, String)>();
    {
        let (tools, emit) = (tools.clone(), emit.clone());
        thread::spawn(move || {
            while let Some((id, q)) = latest(&repo_rx) {
                answer(id, "repo", &*emit, || search_repo(&tools, &q));
                let _ = aur_tx.send((id, q));
            }
        });
    }
    let (pkgbuild_tx, pkgbuild_rx) = mpsc::channel::<String>();
    {
        let (tools, emit) = (tools.clone(), emit.clone());
        thread::spawn(move || {
            while let Some(name) = latest(&pkgbuild_rx) {
                let result = panic::catch_unwind(AssertUnwindSafe(|| pkgbuild(&tools, &name)))
                    .unwrap_or_else(|payload| {
                        Err(format!("Falló la bajada: {}", panic_text(&*payload)))
                    });
                let (text, error) = match result {
                    Ok(text) => (text, String::new()),
                    Err(error) => (String::new(), error),
                };
                emit(Event::PkgPkgbuild { name, text, error });
            }
        });
    }
    // Si un hilo ya no está, el pedido se pierde: no hay a quién dárselo.
    for msg in rx {
        match msg {
            PkgMsg::Search { id, q } => {
                let _ = repo_tx.send((id, tidy_query(&q)));
            }
            PkgMsg::Helper => emit(Event::PkgHelper {
                aur: tools.helper().into(),
            }),
            PkgMsg::Pkgbuild(name) => {
                let _ = pkgbuild_tx.send(name);
            }
            PkgMsg::Install(job) => {
                let Some(guard) = turn.take() else {
                    emit(failed(job.id, BUSY));
                    continue;
                };
                let tools = tools.clone();
                spawn_install(guard, job.id, emit.clone(), move |emit| {
                    install(&tools, job, emit);
                });
            }
        }
    }
}

/// El error de curl, en palabras de la persona.
fn explain(e: io::Error) -> String {
    let text = e.to_string();
    let says = |codes: &[&str]| codes.iter().any(|c| text.contains(&format!("curl: ({c})")));
    if e.kind() == ErrorKind::NotFound {
        NO_CURL.into()
    } else if e.kind() == ErrorKind::TimedOut || says(&["28"]) {
        SLOW.into()
    } else if says(&["5", "6", "7"]) {
        OFFLINE.into()
    } else if says(&["35", "60"]) {
        INSECURE.into()
    } else if says(&["18", "52", "56", "63"]) {
        CUT.into()
    } else {
        format!("No se pudo conectar: {text}")
    }
}

/// Si `url` es https a AUR, sin nada raro.
pub fn allowed(url: &str) -> bool {
    url.starts_with(AUR) && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Pide `url` a AUR con curl sin leer `~/.curlrc` (`-q` tiene que ir primero), solo por
/// https, sin seguir redirecciones, sin interpretar corchetes, con tiempo y tamaño máximos.
fn curl_get(prog: &Path, url: &str) -> Result<(u16, String), String> {
    if !allowed(url) {
        return Err("La dirección no es de AUR.".into());
    }
    let max = CURL_SECS.to_string();
    let args = [
        "-q",
        "-sS",
        "-g",
        "--proto",
        "=https",
        "--connect-timeout",
        "5",
        "--max-time",
        &max,
        "--max-filesize",
        "4194304",
        "-w",
        "\n%{http_code}",
        url,
    ];
    let out = cmd::run(prog, &args, Duration::from_secs(CURL_SECS) + MARGIN).map_err(explain)?;
    let (body, code) = out.rsplit_once('\n').ok_or(UNREADABLE)?;
    let code = code.trim().parse().map_err(|_| UNREADABLE)?;
    Ok((code, body.to_string()))
}

/// El trabajador de verdad. No se lo espera al cerrar: una instalación puede tardar horas.
pub fn worker(env: Env, turn: OneAtATime, rx: Receiver<PkgMsg>, emit: Emit) {
    run(Tools::from_env(&env), turn, rx, emit);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys::cmd::write_program;
    use std::os::unix::fs::MetadataExt;

    const SS: &str = include_str!("../../tests/fixtures/pkg/pacman-Ss-firefox.txt");
    const SI: &str = include_str!("../../tests/fixtures/pkg/pacman-Si-firefox.txt");
    const AUR_BTOP: &str = include_str!("../../tests/fixtures/pkg/aur-search-btop.json");
    const PACMAN_OUT: &str = include_str!("../../tests/fixtures/pkg/pacman-install-btop.txt");
    const PARU_OUT: &str = include_str!("../../tests/fixtures/pkg/paru-install-vscode.txt");
    const SYU_OUT: &str = include_str!("../../tests/fixtures/upd/pacman-Syu.txt");

    fn names(items: &[PkgItem]) -> Vec<&str> {
        items.iter().map(|i| i.name.as_str()).collect()
    }

    fn no_get() -> Get {
        Arc::new(|url| panic!("no tenía que pedir {url}"))
    }

    /// Herramientas con los programas de mentira de `bin` (el `PATH`) y de `root/usr/bin`
    /// (sudo, pacman y makepkg, con su ruta fija bajo la raíz de mentira), y una carpeta
    /// privada en `dir`.
    fn tools(dir: &Path, get: Get) -> Tools {
        let bin = dir.join("bin");
        let runtime = dir.join("run");
        for d in [
            &bin,
            &runtime,
            &dir.join("root/usr/bin"),
            &dir.join("root/var/lib/pacman"),
        ] {
            fs::create_dir_all(d).unwrap();
            fs::set_permissions(d, fs::Permissions::from_mode(0o700)).unwrap();
        }
        Tools {
            path: Some(bin.to_string_lossy().into_owned()),
            root: dir.join("root"),
            exe: PathBuf::from("/bin/true"),
            runtime: Some(runtime),
            parent: Parent::Root,
            get,
        }
    }

    /// Dónde va el programa de mentira `name`: los de ruta fija bajo la raíz, los demás en
    /// el `PATH`.
    fn fake_path(dir: &Path, name: &str) -> PathBuf {
        match name {
            "sudo" | "pacman" | "makepkg" | "paru" | "yay" => dir.join("root/usr/bin").join(name),
            _ => dir.join("bin").join(name),
        }
    }

    /// Un programa de mentira que anota sus argumentos en `<dir>/<name>.log` y después hace
    /// `body`. El `PATH` tiene solo `<dir>/bin` y la raíz es `<dir>/root` (nunca el sudo de
    /// verdad): los demás programas van con su ruta.
    fn fake(dir: &Path, name: &str, body: &str) {
        let log = dir.join(format!("{name}.log"));
        write_program(
            &fake_path(dir, name),
            &format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\n{body}\n",
                log.display()
            ),
        );
    }

    fn log(dir: &Path, name: &str) -> String {
        fs::read_to_string(dir.join(format!("{name}.log"))).unwrap_or_default()
    }

    /// Junta los eventos que se emiten.
    fn sink() -> (Arc<Mutex<Vec<Event>>>, impl Fn(Event)) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = events.clone();
        (events, move |e| sink.lock().unwrap().push(e))
    }

    fn states(events: &[Event]) -> Vec<(String, String)> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::PkgState { state, error, .. } => Some((state.clone(), error.clone())),
                _ => None,
            })
            .collect()
    }

    fn job(name: &str, origin: &str, password: &str) -> Job {
        Job {
            id: 7,
            name: name.into(),
            origin: origin.into(),
            password: Secret(password.into()),
        }
    }

    #[test]
    fn names_are_checked_before_running_anything() {
        for good in [
            "btop",
            "lib32-gcc-libs",
            "gtk+3",
            "python-pip",
            "r8168-dkms",
            "a@b",
            "x_y.z",
        ] {
            assert!(valid_name(good), "{good}");
        }
        let long = "a".repeat(256);
        for bad in [
            "", "-rf", "--root=/", "../x", ".x", "a b", "Btop", "a/b", "a;b", "a\nb", "ñandú",
            &long,
        ] {
            assert!(!valid_name(bad), "{bad:?}");
        }
        assert!(valid_name(&"a".repeat(255)));
    }

    #[test]
    fn bad_names_never_reach_sudo() {
        let dir = tempfile::tempdir().unwrap();
        let t = tools(dir.path(), no_get());
        fake(dir.path(), "sudo", "exit 0");
        fake(dir.path(), "pacman", "exit 0");
        fake(dir.path(), "paru", "exit 0");
        for (name, origin) in [
            ("-rf", "repo"),
            ("../x", "aur"),
            ("a b", "repo"),
            ("Btop", "repo"),
        ] {
            let (events, emit) = sink();
            install(&t, job(name, origin, "clave"), &emit);
            assert_eq!(
                states(&events.lock().unwrap()),
                [("error".into(), BAD_NAME.into())]
            );
        }
        let (events, emit) = sink();
        install(&t, job("btop", "otro", "clave"), &emit);
        assert_eq!(
            states(&events.lock().unwrap()),
            [("error".into(), BAD_ORIGIN.into())]
        );
        assert_eq!(log(dir.path(), "sudo"), "");
    }

    #[test]
    fn repo_search_output_parses() {
        let items = parse_search(SS);
        assert_eq!(items.len(), 13);
        let firefox = items.iter().find(|i| i.name == "firefox").unwrap();
        assert_eq!(
            *firefox,
            PkgItem {
                name: "firefox".into(),
                version: "162.0.2-1".into(),
                repo: "extra".into(),
                desc: "Fast, Private & Safe Web Browser".into(),
                installed: true,
                ..PkgItem::default()
            }
        );
        let by = |n: &str| items.iter().find(|i| i.name == n).unwrap();
        // Instalado con otra versión también cuenta; con grupos, igual.
        assert!(by("firefox-ublock-origin").installed);
        assert!(!by("firefox-tridactyl").installed);
        assert_eq!(by("firefox-tridactyl").version, "1.25.0-1");
        assert_eq!(by("passff-host").version, "1:1.2.5-3");
        assert_eq!(by("dump_syms").desc, "Symbol dumper for Firefox");
    }

    #[test]
    fn installed_sizes_parse() {
        let sizes = parse_sizes(SI);
        assert_eq!(sizes.len(), 5);
        assert_eq!(
            sizes[4],
            ("extra".into(), "firefox-i18n-es-ar".into(), 533750)
        );
        assert_eq!(sizes[0].1, "firefox");
        assert_eq!(sizes[0].2, (308.14f64 * 1048576.0).round() as u64);
        assert_eq!(bytes("12 B"), Some(12));
        assert_eq!(bytes("1.50 GiB"), Some(1610612736));
        assert_eq!(bytes("raro"), None);
    }

    #[test]
    fn best_five_start_with_what_was_searched() {
        let items = best(parse_search(SS), "firefox");
        assert_eq!(
            names(&items),
            [
                "firefox",
                "firefoxpwa",
                "firefox-pgo-data",
                "firefox-tridactyl",
                "firefox-i18n-es-ar"
            ]
        );
        // Sin ninguno que empiece así, los que lo tienen en la descripción.
        let items = best(parse_search(SS), "browser");
        assert_eq!(items.len(), 5);
    }

    #[test]
    fn aur_answer_parses_and_ranks() {
        let mine: HashSet<String> = ["btop-theme-catppuccin".to_string()].into();
        let items = best(parse_aur(AUR_BTOP, &mine).unwrap(), "btop");
        assert_eq!(
            names(&items),
            [
                "btop-git",
                "btop-theme-catppuccin",
                "btops-git",
                "btop-gpu-git",
                "btop-no-gpu"
            ]
        );
        assert_eq!(
            items[0],
            PkgItem {
                name: "btop-git".into(),
                version: "1.4.4.r1292.bdddfc4-1".into(),
                repo: "aur".into(),
                desc: "A monitor of resources".into(),
                size: 0,
                votes: 14,
                installed: false,
                outdated: false,
            }
        );
        assert!(items[1].installed);
        assert!(items[2].outdated);
        let too_many = r#"{"error":"Too many package results.","resultcount":0,"results":[],"type":"error","version":5}"#;
        assert_eq!(parse_aur(too_many, &mine), Err(TOO_MANY.into()));
        let small = r#"{"error":"Query arg too small.","resultcount":0,"results":[],"type":"error","version":5}"#;
        assert_eq!(parse_aur(small, &mine), Ok(vec![]));
        for bad in ["", "<html>", "{}"] {
            assert_eq!(parse_aur(bad, &mine), Err(UNREADABLE.into()), "{bad}");
        }
        // Un nombre que no se podría instalar no se muestra.
        let odd = r#"{"results":[{"Name":"-rf","Version":"1-1"},{"Name":"ok","Version":"1-1","Description":null}]}"#;
        assert_eq!(names(&parse_aur(odd, &mine).unwrap()), ["ok"]);
    }

    #[test]
    fn aur_urls_are_exact_and_only_https_to_aur() {
        assert_eq!(
            aur_search_url("visual studio"),
            "https://aur.archlinux.org/rpc/v5/search/visual%20studio?by=name-desc"
        );
        assert_eq!(
            aur_search_url("a/../b?x"),
            "https://aur.archlinux.org/rpc/v5/search/a%2F..%2Fb%3Fx?by=name-desc"
        );
        assert!(allowed("https://aur.archlinux.org/rpc/v5/info/x"));
        for bad in [
            "http://aur.archlinux.org/rpc",
            "https://aur.archlinux.org.malo.example/",
            "https://malo.example/https://aur.archlinux.org/",
            "https://aur.archlinux.org/a b",
        ] {
            assert!(!allowed(bad), "{bad}");
        }
        let err = curl_get(Path::new("/bin/false"), "https://malo.example/").unwrap_err();
        assert_eq!(err, "La dirección no es de AUR.");
    }

    #[test]
    fn curl_errors_in_words() {
        let say = |text: &str| explain(io::Error::other(text.to_string()));
        assert_eq!(
            say("curl: (6) Could not resolve host: aur.archlinux.org"),
            OFFLINE
        );
        assert_eq!(say("curl: (28) Operation timed out"), SLOW);
        assert_eq!(say("curl: (60) SSL"), INSECURE);
        assert_eq!(say("curl: (56) Recv failure"), CUT);
        assert_eq!(explain(io::Error::new(ErrorKind::NotFound, "no")), NO_CURL);
    }

    #[test]
    fn repo_search_runs_pacman_in_english_with_literal_terms() {
        let dir = tempfile::tempdir().unwrap();
        let t = tools(dir.path(), no_get());
        let ss = dir.path().join("ss.txt");
        let si = dir.path().join("si.txt");
        fs::write(&ss, SS).unwrap();
        fs::write(&si, SI).unwrap();
        fake(
            dir.path(),
            "pacman",
            &format!(
                "echo \"$LC_ALL\" >> '{}/lang'\ncase \"$3\" in -Ss) /bin/cat '{}';; -Si) /bin/cat '{}';; esac",
                dir.path().display(),
                ss.display(),
                si.display()
            ),
        );
        let items = search_repo(&t, "firefox").unwrap();
        assert_eq!(items[0].name, "firefox");
        assert_eq!(items[0].size, (308.14f64 * 1048576.0).round() as u64);
        assert_eq!(items[4].size, 533750);
        let calls = log(dir.path(), "pacman");
        let calls: Vec<&str> = calls.lines().collect();
        assert_eq!(calls[0], "--color never -Ss -- firefox");
        assert_eq!(
            calls[1],
            "--color never -Si -- extra/firefox extra/firefoxpwa extra/firefox-pgo-data extra/firefox-tridactyl extra/firefox-i18n-es-ar"
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("lang")).unwrap(),
            "C.UTF-8\nC.UTF-8\n"
        );

        // Lo buscado es literal para la expresión regular de pacman.
        search_repo(&t, "c++ .*").unwrap();
        assert!(log(dir.path(), "pacman").contains("-Ss -- c\\+\\+ \\.\\*\n"));
    }

    #[test]
    fn repo_search_without_results_or_pacman() {
        let dir = tempfile::tempdir().unwrap();
        let t = tools(dir.path(), no_get());
        assert_eq!(search_repo(&t, "x"), Err(NO_PACMAN.into()));
        fake(dir.path(), "pacman", "exit 1");
        assert_eq!(search_repo(&t, "nada"), Ok(vec![]));
        assert_eq!(search_repo(&t, "  "), Ok(vec![]));
        fake(
            dir.path(),
            "pacman",
            "echo 'error: could not open database' >&2; exit 1",
        );
        assert_eq!(
            search_repo(&t, "x"),
            Err("Falló pacman: error: could not open database".into())
        );
    }

    #[test]
    fn aur_search_needs_two_letters_and_marks_installed() {
        let dir = tempfile::tempdir().unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let get: Get = {
            let asked = asked.clone();
            Arc::new(move |url: &str| {
                asked.lock().unwrap().push(url.to_string());
                Ok((200, AUR_BTOP.to_string()))
            })
        };
        let t = tools(dir.path(), get);
        fake(
            dir.path(),
            "pacman",
            "[ \"$1\" = -Qq ] && printf 'btop-git\\nbash\\n'",
        );
        assert_eq!(search_aur(&t, "b"), Ok(vec![]));
        assert!(asked.lock().unwrap().is_empty());
        let items = search_aur(&t, "btop").unwrap();
        assert_eq!(items.len(), 5);
        assert!(items[0].installed);
        assert_eq!(
            *asked.lock().unwrap(),
            ["https://aur.archlinux.org/rpc/v5/search/btop?by=name-desc"]
        );
        let t = tools(dir.path(), Arc::new(|_: &str| Ok((503, String::new()))));
        assert_eq!(
            search_aur(&t, "btop"),
            Err("El sitio contestó con un error (503).".into())
        );
        let t = tools(dir.path(), Arc::new(|_: &str| Err(OFFLINE.to_string())));
        assert_eq!(search_aur(&t, "btop"), Err(OFFLINE.into()));
    }

    #[test]
    fn pkgbuild_comes_from_the_package_base_and_is_cut() {
        let dir = tempfile::tempdir().unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let get: Get = {
            let asked = asked.clone();
            Arc::new(move |url: &str| {
                asked.lock().unwrap().push(url.to_string());
                if url.contains("/info/") {
                    Ok((200, r#"{"results":[{"Name":"foo-libs","PackageBase":"foo"}],"type":"multiinfo"}"#.into()))
                } else {
                    Ok((
                        200,
                        format!(
                            "pkgname=(foo foo-libs)\n\u{1b}[31mx\u{7}\n{}",
                            "a".repeat(70_000)
                        ),
                    ))
                }
            })
        };
        let t = tools(dir.path(), get);
        let text = pkgbuild(&t, "foo-libs").unwrap();
        assert!(
            text.starts_with("pkgname=(foo foo-libs)\n[31mx\n"),
            "{}",
            &text[..40]
        );
        assert_eq!(text.len(), MAX_PKGBUILD);
        assert_eq!(
            *asked.lock().unwrap(),
            [
                "https://aur.archlinux.org/rpc/v5/info/foo-libs",
                "https://aur.archlinux.org/cgit/aur.git/plain/PKGBUILD?h=foo"
            ]
        );
        assert_eq!(
            pkgbuild(&tools(dir.path(), no_get()), "../x"),
            Err(BAD_NAME.into())
        );
        let none = tools(
            dir.path(),
            Arc::new(|_: &str| Ok((200, r#"{"results":[]}"#.into()))),
        );
        assert_eq!(pkgbuild(&none, "nada"), Err(NOT_IN_AUR.into()));
    }

    #[test]
    fn output_lines_are_cleaned_and_cut() {
        assert_eq!(
            clean("\u{1b}[1m\u{1b}[32m==>\u{1b}[0m\u{1b}[1m Making package: x 1-1\u{1b}[0m"),
            "==> Making package: x 1-1"
        );
        assert_eq!(clean("\u{1b}]0;título\u{7}hola"), "hola");
        assert_eq!(clean("\u{1b}]8;;https://x\u{1b}\\enlace"), "enlace");
        assert_eq!(clean("\u{1b}(Bnormal\u{1b}=x"), "normalx");
        assert_eq!(clean(" 10%\r 50%\r100% listo\r\n"), "100% listo");
        assert_eq!(clean("a\tb\u{0}\u{8}c\u{7f}d"), "a    bcd");
        assert_eq!(clean("fin   "), "fin");
        // CSI de un byte (C1) y los caracteres invisibles que dan vuelta o esconden texto.
        assert_eq!(clean("\u{9b}31mrojo\u{9b}0m"), "rojo");
        assert_eq!(
            clean("a\u{202E}b\u{2066}c\u{200B}d\u{2060}e\u{FEFF}f\u{200F}g\u{2069}h\u{202A}i"),
            "abcdefghi"
        );
        let long = "ñ".repeat(3000);
        assert_eq!(clean(&long).chars().count(), MAX_LINE_CHARS);
    }

    #[test]
    fn stream_reads_a_growing_file_and_frees_what_it_read() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("salida.log");
        let mut command = Command::new("/bin/sh");
        command.args([
            "-c",
            "/usr/bin/seq 1 400000; echo error >&2; /bin/sleep 0.3; printf 'sin salto'",
        ]);
        let (mut lines, mut ticks) = (Vec::new(), 0);
        let output = Output::create(&log).unwrap();
        let status = stream(command, &output, &|_| {}, &mut |line| match line {
            Some(line) => lines.push(line),
            None => ticks += 1,
        })
        .unwrap();
        assert!(status.success());
        assert_eq!(lines.len(), 400_002);
        assert_eq!(lines[..2], ["1", "2"]);
        assert_eq!(lines[400_000..], ["error", "sin salto"]);
        assert!(ticks > 0);
        let meta = fs::metadata(&log).unwrap();
        assert_eq!(meta.mode() & 0o777, 0o600);
        // Casi 2,7 MB escritos; lo leído ya no ocupa lugar (tmpfs, ext4, btrfs y xfs saben
        // liberar un pedazo de un archivo).
        assert!(meta.len() > 2_000_000);
        assert!(meta.blocks() * 512 < meta.len() / 2, "{meta:?}");
        // Ya existe: no se pisa una salida que no es de esta instalación.
        assert!(Output::create(&log).is_err());
    }

    /// Con varios pasos en la misma salida («Actualizar todo»: pacman y después paru), lo
    /// que escribe el segundo también se libera al leerlo.
    #[test]
    fn a_second_step_frees_what_it_wrote_too() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("salida.log");
        let output = Output::create(&log).unwrap();
        let mut lines = 0;
        for _ in 0..2 {
            let mut command = Command::new("/bin/sh");
            command.args(["-c", "/usr/bin/seq 1 400000"]);
            let status = stream(command, &output, &|_| {}, &mut |line| {
                lines += usize::from(line.is_some());
            })
            .unwrap();
            assert!(status.success());
        }
        assert_eq!(lines, 800_000);
        let meta = fs::metadata(&log).unwrap();
        assert!(meta.len() > 5_000_000);
        assert!(meta.blocks() * 512 < meta.len() / 4, "{meta:?}");
    }

    #[test]
    fn a_read_error_still_waits_for_the_installer() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("roto"))
            }
        }
        let mut child = Command::new("/bin/sleep").arg("0.3").spawn().unwrap();
        let start = Instant::now();
        let err = follow(&mut Broken, 0, &mut |_, _| {}, &mut child, &mut |_| {}).unwrap_err();
        assert_eq!(err.to_string(), "roto");
        // No se lo cortó ni quedó sin esperar: terminó solo y bien.
        assert!(start.elapsed() >= Duration::from_millis(250));
        assert!(child.try_wait().unwrap().unwrap().success());
    }

    #[test]
    fn huge_lines_are_read_only_in_part() {
        let mut input = vec![b'x'; 1_000_000];
        input.extend_from_slice(b"\nok\nsin fin");
        let mut lines = Vec::new();
        let mut split = Splitter::default();
        // De a pedazos, cortados en cualquier lado.
        for chunk in input.chunks(4093) {
            split.push(chunk, &mut |l| lines.push(l));
        }
        assert_eq!(lines.len(), 2);
        split.finish(&mut |l| lines.push(l));
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].len(), MAX_LINE_CHARS);
        assert_eq!(lines[1..], ["ok", "sin fin"]);
    }

    /// Las etapas por las que pasa una salida, en orden, y si el avance nunca bajó.
    fn phases(out: &str) -> (Vec<&'static str>, bool) {
        let mut p = Progress::default();
        let mut seen: Vec<&'static str> = Vec::new();
        let mut last = 0;
        let mut up = true;
        for line in out.lines() {
            p.feed(&clean(line));
            up &= p.pct >= last;
            last = p.pct;
            if seen.last() != Some(&p.phase) && !p.phase.is_empty() {
                seen.push(p.phase);
            }
        }
        (seen, up && last < 100)
    }

    #[test]
    fn phases_follow_pacman_and_paru() {
        assert_eq!(
            phases(PACMAN_OUT),
            (
                vec!["resolviendo", "descargando", "verificando", "instalando"],
                true
            )
        );
        // paru resuelve de nuevo al instalar lo que compiló: no vuelve a «resolviendo»; las
        // fuentes que baja makepkg son parte de compilar.
        assert_eq!(
            phases(PARU_OUT),
            (
                vec![
                    "resolviendo",
                    "pkgbuild",
                    "compilando",
                    "verificando",
                    "instalando"
                ],
                true
            )
        );
        // paru instala las dependencias de los repos antes de compilar.
        let deps = ":: Resolving dependencies...\n:: Downloading PKGBUILDs...\n:: Retrieving packages...\nchecking keyring...\n:: Processing package changes...\ninstalling gcc...\n==> Making package: x 1-1\n";
        assert_eq!(
            phases(deps).0,
            [
                "resolviendo",
                "pkgbuild",
                "descargando",
                "verificando",
                "instalando",
                "compilando"
            ]
        );
        // Actualizar es instalar; «downloading» solo cuenta en la línea de pacman, no en lo
        // que dice una compilación.
        let mut p = Progress::default();
        p.feed("==> Making package: x 1-1");
        for line in [
            "npm: downloading left-pad...",
            "  -> Downloading x.tar.gz...",
            "downloading crates ...",
        ] {
            p.feed(line);
            assert_eq!(p.phase, "compilando", "{line}");
        }
        p.feed(" btop-1.4.8-1-x86_64 downloading...");
        assert_eq!(p.phase, "descargando");
        p.feed("upgrading btop...");
        assert_eq!(p.phase, "instalando");
        // Las etapas de makepkg son compilar; el «==> Starting build: '…'» de mkinitcpio (un
        // gancho de pacman al actualizar el kernel) no.
        for line in [
            "==> Starting prepare()...",
            "==> Starting build()...",
            "==> Starting check()...",
            "==> Starting package()...",
        ] {
            let mut p = Progress::default();
            p.feed("upgrading linux...");
            p.feed(line);
            assert_eq!(p.phase, "compilando", "{line}");
        }
        assert_eq!(
            phases(SYU_OUT),
            (
                vec!["resolviendo", "descargando", "verificando", "instalando"],
                true
            )
        );
        // Actualizar todo empieza bajando las bases de los repos: es parte de resolver.
        let mut p = Progress::default();
        p.feed(":: Synchronizing package databases...");
        assert_eq!(p.phase, "resolviendo");
        // Muchas líneas de una etapa suben el avance, pero no más que su tope.
        let mut p = Progress::default();
        p.feed("==> Making package: x 1-1");
        assert_eq!(p.pct, 25);
        for _ in 0..1000 {
            p.feed("compiling…");
        }
        assert_eq!(p.pct, 59);
    }

    #[test]
    fn flow_skips_floods_and_says_how_many() {
        let t0 = Instant::now();
        let mut flow = Flow::new(t0);
        let mut out = Vec::new();
        for n in 0..60 {
            out.extend(flow.admit(n.to_string(), t0));
        }
        assert_eq!(out.len(), 50);
        assert_eq!(out.last().map(String::as_str), Some("49"));
        // Se avisa cuántas no se ven y se manda la última.
        let later = t0 + FLOW_WINDOW;
        assert_eq!(flow.admit("otra".into(), later), ["… (+9)", "59", "otra"]);
        assert!(flow.flush().is_empty());
        // «otra» ya fue una de las 50 de esta ventana: una sola salteada va sin aviso.
        for n in 0..50 {
            flow.admit(n.to_string(), later);
        }
        assert_eq!(flow.flush(), ["49"]);
        for n in 0..60 {
            flow.admit(n.to_string(), later);
        }
        assert_eq!(flow.flush(), ["… (+59)", "59"]);
        // Sin líneas nuevas, el aviso llega igual cuando pasa la ventana.
        for n in 0..60 {
            flow.admit(n.to_string(), later);
        }
        assert!(flow.tick(later + FLOW_WINDOW / 2).is_empty());
        assert_eq!(flow.tick(later + FLOW_WINDOW), ["… (+59)", "59"]);
        assert!(flow.tick(later + FLOW_WINDOW * 3).is_empty());
    }

    #[test]
    fn errors_for_the_person() {
        assert_eq!(
            error_in("error: target not found: btop"),
            Some("target not found: btop")
        );
        assert_eq!(
            error_in("==> ERROR: A failure occurred in build()."),
            Some("A failure occurred in build().")
        );
        assert_eq!(error_in("warning: btop-1 is up to date"), None);
        let failed = Command::new("sh").args(["-c", "exit 3"]).status().unwrap();
        // Lo que se le dice a la persona según toda la salida del instalador.
        let explain = |out: &str| {
            let mut said = Said::default();
            for line in out.lines() {
                said.hear(line);
            }
            said.reason(failed)
        };
        assert_eq!(explain(""), "El instalador terminó con el código 3.");
        assert_eq!(explain("error: target not found: x"), "target not found: x");
        // Ocupado, sin red, bases viejas (un espejo contesta 404), una firma que falla,
        // archivos en conflicto (`--noconfirm` no los resuelve), dependencias imposibles o
        // sin lugar: un error claro.
        for (out, msg) in [
            (
                "error: failed to init transaction (unable to lock database)",
                LOCKED,
            ),
            (
                "error: failed to synchronize all databases (download library error)",
                NO_NETWORK,
            ),
            (
                "error: failed retrieving file 'core.db' from mirror : Could not resolve host: mirror",
                NO_NETWORK,
            ),
            (
                "error: failed retrieving file 'x.pkg.tar.zst' from mirror : Operation timed out after 10000 milliseconds\nwarning: failed to retrieve some files\nerror: failed to commit transaction (failed to retrieve some files)",
                NO_NETWORK,
            ),
            (
                "error: failed retrieving file 'firefox-146.0-1-x86_64.pkg.tar.zst' from mirror : The requested URL returned error: 404\nwarning: failed to retrieve some files\nerror: failed to commit transaction (failed to retrieve some files)",
                STALE_DB,
            ),
            (
                "error: mesa: signature from \"Laurent Carlier\" is unknown trust\n:: File /var/cache/pacman/pkg/mesa.pkg.tar.zst is corrupted (invalid or corrupted package (PGP signature)).\nerror: failed to commit transaction (invalid or corrupted package)",
                SIGNATURE,
            ),
            (
                "error: failed to commit transaction (invalid or corrupted package (PGP signature))",
                SIGNATURE,
            ),
            (
                "error: failed to commit transaction (conflicting files)",
                CONFLICT,
            ),
            (
                "error: unresolvable package conflicts detected",
                DEPENDENCIES,
            ),
            (
                "error: failed to prepare transaction (could not satisfy dependencies)",
                DEPENDENCIES,
            ),
            (
                "error: Partition / too full: 63 blocks needed, 10 blocks free",
                NO_SPACE,
            ),
            ("error: not enough free disk space", NO_SPACE),
        ] {
            assert_eq!(explain(out), msg, "{out}");
        }
        // Un «timed out» que no es de pacman bajando un archivo (lo dice una compilación de
        // AUR) no es falta de red: el error es el de la compilación.
        assert_eq!(
            explain(
                "curl: (28) Connection timed out after 10001 milliseconds\nCould not resolve host: x\n==> ERROR: A failure occurred in build()."
            ),
            "A failure occurred in build()."
        );
        // Un espejo que no contestó y otro que sí: si después falla otra cosa, se dice esa.
        assert_eq!(
            explain(
                "error: failed retrieving file 'mesa.pkg.tar.zst' from m1 : Operation timed out after 10000 milliseconds\n mesa downloading...\nerror: could not open file /var/lib/pacman/local/x/desc: No such file or directory"
            ),
            "could not open file /var/lib/pacman/local/x/desc: No such file or directory"
        );
        // Un archivo que no se pudo bajar, sin 404 ni falta de red: lo que dijo pacman.
        assert_eq!(
            explain("error: failed to commit transaction (failed to retrieve some files)"),
            "failed to commit transaction (failed to retrieve some files)"
        );
    }

    #[test]
    fn makepkg_wrapper_runs_the_real_one_without_the_helper_variables() {
        assert_eq!(sh_quote("/usr/bin/makepkg"), "'/usr/bin/makepkg'");
        assert_eq!(sh_quote("/a b/it's"), "'/a b/it'\\''s'");
        let dir = tempfile::tempdir().unwrap();
        let runtime = tools(dir.path(), no_get()).runtime.unwrap();
        let mut askpass = Askpass::start(
            &runtime,
            Path::new("/bin/true"),
            Secret("x".into()),
            Parent::Root,
        )
        .unwrap();
        let out = dir.path().join("env.txt");
        let real = dir.path().join("it's makepkg");
        write_program(
            &real,
            &format!(
                "#!/bin/sh\n/usr/bin/env > '{}'\necho \"$@\" >> '{}'\n",
                out.display(),
                out.display()
            ),
        );
        let wrapper = askpass.makepkg(&real).unwrap();
        assert_eq!(fs::metadata(&wrapper).unwrap().mode() & 0o777, 0o700);
        let status = Command::new(&wrapper)
            .args(["--printsrcinfo", "a b"])
            .envs(askpass.vars())
            .env("OTRA", "sí")
            .status()
            .unwrap();
        assert!(status.success());
        let seen = fs::read_to_string(&out).unwrap();
        assert!(
            seen.contains("OTRA=sí") && seen.ends_with("--printsrcinfo a b\n"),
            "{seen}"
        );
        for var in [
            "SUDO_ASKPASS=",
            "SMOOTY_ASKPASS_SOCK=",
            "SMOOTY_ASKPASS_TOKEN=",
        ] {
            assert!(!seen.contains(var), "{seen}");
        }
        drop(askpass);
        assert!(!wrapper.exists());
    }

    #[test]
    fn sudo_refusals_in_words() {
        assert_eq!(
            refusal("Sorry, try again.\nsudo: 1 incorrect password attempt\n"),
            Refusal::Mal
        );
        assert_eq!(
            refusal("sudo: 2 incorrect password attempts\n"),
            Refusal::Mal
        );
        assert_eq!(refusal(""), Refusal::Mal);
        assert_eq!(
            refusal("The account is locked due to 3 failed logins.\n(10 minutes left to unlock)\n"),
            Refusal::Locked
        );
        assert_eq!(
            refusal("sudo: account temporarily locked\n"),
            Refusal::Locked
        );
        assert_eq!(
            refusal("ana is not in the sudoers file.\n"),
            Refusal::NotSudoer
        );
        assert_eq!(
            refusal("Sorry, user ana may not run sudo on pc.\n"),
            Refusal::NotSudoer
        );
        assert_eq!(
            refusal("sudo: sorry, you must have a tty to run sudo\n\n"),
            Refusal::Other("sudo: sorry, you must have a tty to run sudo".into())
        );
    }

    #[test]
    fn tokens_compare_whole() {
        assert!(same(b"abc", b"abc"));
        assert!(!same(b"abc", b"abd"));
        assert!(!same(b"abc", b"ab"));
        let a = token().unwrap();
        assert_eq!(a.len(), 64);
        assert_ne!(a, token().unwrap());
    }

    /// Este programa y su padre: así el socket le contesta a esta misma prueba.
    /// Este programa, la regla de su padre y el pid del padre (que se anota como el `sudo`
    /// que lanzó el núcleo): así el socket le contesta a esta misma prueba.
    fn me() -> (PathBuf, Parent, u32) {
        let status = fs::read_to_string("/proc/self/status").unwrap();
        let ppid = status_ppid(&status).unwrap();
        let parent = fs::read_link(format!("/proc/{ppid}/exe")).unwrap();
        (std::env::current_exe().unwrap(), Parent::Exe(parent), ppid)
    }

    #[test]
    fn askpass_answers_only_the_token_and_once_while_validating() {
        let dir = tempfile::tempdir().unwrap();
        let t = tools(dir.path(), no_get());
        let runtime = t.runtime.unwrap();
        let (exe, parent, ppid) = me();
        let askpass = Askpass::start(&runtime, &exe, Secret("clave".into()), parent).unwrap();
        askpass.allow(ppid, true);
        let vars: Vec<(String, PathBuf)> = askpass
            .vars()
            .iter()
            .map(|(k, v)| (k.to_string(), PathBuf::from(v)))
            .collect();
        let (link, sock) = (vars[0].1.clone(), vars[1].1.clone());
        let token = vars[2].1.to_string_lossy().into_owned();
        assert_eq!(vars[0].0, "SUDO_ASKPASS");
        assert_eq!(link.file_name().unwrap(), ASKPASS);
        assert_eq!(fs::read_link(&link).unwrap(), exe);
        let folder = sock.parent().unwrap();
        assert_eq!(fs::metadata(folder).unwrap().mode() & 0o777, 0o700);
        assert_eq!(fs::metadata(&sock).unwrap().mode() & 0o777, 0o600);

        // Con otro token no hay nada (ni gasta el intento).
        let wrong = "0".repeat(64);
        assert!(ask(&sock, &wrong).is_err());
        assert!(ask(&sock, &format!("{token}x")).is_err());
        assert!(ask(&sock, "").is_err());
        assert_eq!(ask(&sock, &token).unwrap(), b"clave");
        assert!(!askpass.retried());
        // Validando, una sola vez: la segunda queda sin respuesta (ni cierre) hasta que se
        // suelta el socket, y se avisa para cortar el `sudo`.
        let pending = {
            let (sock, token) = (sock.clone(), token.clone());
            thread::spawn(move || ask(&sock, &token))
        };
        let start = Instant::now();
        while !askpass.retried() {
            assert!(start.elapsed() < Duration::from_secs(2));
            thread::sleep(POLL);
        }
        askpass.unlimit();
        for _ in 0..3 {
            assert_eq!(ask(&sock, &token).unwrap(), b"clave");
        }
        drop(askpass);
        assert!(pending.join().unwrap().is_err());
        assert!(start.elapsed() < Duration::from_secs(2));
        assert!(!sock.exists() && fs::symlink_metadata(&link).is_err());
        assert!(!folder.exists());
        assert!(ask(&sock, &token).is_err());
    }

    #[test]
    fn askpass_answers_only_the_helper_launched_by_sudo() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = tools(dir.path(), no_get()).runtime.unwrap();
        let (exe, parent, ppid) = me();
        let reach = |exe: &Path, parent: Parent, allow: Option<(u32, bool)>| {
            let askpass = Askpass::start(&runtime, exe, Secret("clave".into()), parent).unwrap();
            if let Some((pid, sudo)) = allow {
                askpass.allow(pid, sudo);
            }
            askpass.unlimit();
            let vars = askpass.vars();
            let (sock, token) = (
                PathBuf::from(vars[1].1),
                vars[2].1.to_string_lossy().into_owned(),
            );
            ask(&sock, &token).is_ok()
        };
        let ours = Some((ppid, true));
        assert!(reach(&exe, parent.clone(), ours));
        // Otro programa que el ayudante, otro padre, o un padre que el núcleo no lanzó (o
        // anotado como paru y no como sudo): nada.
        assert!(!reach(Path::new("/bin/true"), parent.clone(), ours));
        assert!(!reach(
            &exe,
            Parent::Exe("/usr/bin/sudo-falso".into()),
            ours
        ));
        assert!(!reach(&exe, parent.clone(), None));
        assert!(!reach(&exe, parent, Some((ppid, false))));
    }

    #[test]
    fn the_output_is_emptied_through_its_own_file() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = tools(dir.path(), no_get()).runtime.unwrap();
        let askpass = Askpass::start(
            &runtime,
            Path::new("/bin/true"),
            Secret("x".into()),
            Parent::Root,
        )
        .unwrap();
        let path = askpass.sock.with_file_name("salida.log");
        assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
        let mut writer = fs::OpenOptions::new().append(true).open(&path).unwrap();
        writer.write_all(&[b'x'; 100]).unwrap();
        // Aunque el nombre ya no apunte a ese archivo, se vacía el que se tiene abierto.
        let aside = dir.path().join("aparte");
        fs::rename(&path, &aside).unwrap();
        drop(askpass);
        assert_eq!(fs::metadata(&aside).unwrap().len(), 0);
    }

    #[test]
    fn foreign_callers_are_turned_away_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = tools(dir.path(), no_get()).runtime.unwrap();
        let (exe, parent, _) = me();
        let askpass = Askpass::start(&runtime, &exe, Secret("clave".into()), parent).unwrap();
        let vars = askpass.vars();
        let (sock, token) = (
            PathBuf::from(vars[1].1),
            vars[2].1.to_string_lossy().into_owned(),
        );
        // Su padre no es un proceso que lanzó el núcleo: no se lo espera.
        let start = Instant::now();
        assert!(ask(&sock, &token).is_err());
        assert!(start.elapsed() < TIE_WAIT / 2, "{:?}", start.elapsed());
    }

    #[test]
    fn a_silent_caller_does_not_hold_up_sudo() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = tools(dir.path(), no_get()).runtime.unwrap();
        let (exe, parent, ppid) = me();
        let askpass = Askpass::start(&runtime, &exe, Secret("clave".into()), parent).unwrap();
        askpass.allow(ppid, true);
        let vars = askpass.vars();
        let (sock, token) = (
            PathBuf::from(vars[1].1),
            vars[2].1.to_string_lossy().into_owned(),
        );
        // Se conectan y no dicen nada.
        let silent: Vec<UnixStream> = (0..3)
            .map(|_| UnixStream::connect(&sock).unwrap())
            .collect();
        let start = Instant::now();
        assert_eq!(ask(&sock, &token).unwrap(), b"clave");
        assert!(
            start.elapsed() < Duration::from_millis(900),
            "{:?}",
            start.elapsed()
        );
        drop(silent);
    }

    #[test]
    fn leftovers_of_dead_cores_are_swept() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = tools(dir.path(), no_get()).runtime.unwrap();
        let smooty = runtime.join("smooty");
        let mine = std::process::id();
        let dead = 999_999_999u32;
        for pid in [mine, 1, dead] {
            let d = smooty.join(format!("pkg-{pid}"));
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("askpass.sock"), "").unwrap();
            symlink("/bin/true", d.join(ASKPASS)).unwrap();
        }
        // Un enlace con ese nombre no se sigue, y lo que no es `pkg-<número>` no se toca.
        let outside = dir.path().join("afuera");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("archivo"), "").unwrap();
        symlink(&outside, smooty.join("pkg-999999998")).unwrap();
        fs::create_dir(smooty.join("zen")).unwrap();
        sweep(&runtime);
        assert!(!smooty.join(format!("pkg-{dead}")).exists());
        assert!(smooty.join(format!("pkg-{mine}/askpass.sock")).exists());
        assert!(smooty.join("pkg-1/askpass.sock").exists());
        assert!(outside.join("archivo").exists());
        assert!(smooty.join("zen").exists());
        // Sin carpeta, nada.
        sweep(&dir.path().join("no-está"));
    }

    #[test]
    fn proc_status_and_stat() {
        let status = "Name:\tsmooty-askpass\nUmask:\t0022\nState:\tR (running)\nTgid:\t4242\nPid:\t4242\nPPid:\t4200\nTracerPid:\t0\nUid:\t1000\t0\t0\t0\nGid:\t1000\t1000\t1000\t1000\n";
        assert_eq!(status_ppid(status), Some(4200));
        assert_eq!(status_euid(status), Some(0));
        assert_eq!(status_euid("Uid:\t1000\t1000\t1000\t1000\n"), Some(1000));
        assert_eq!(status_ppid("Name:\tx\n"), None);
        assert_eq!(status_euid("Uid:\t1000\n"), None);
        // Un nombre con espacios y paréntesis no corre los campos.
        let stat = "4242 (a) b (c) S 4200 4242 4200 0 -1 4194560 100 0 0 0 1 0 0 0 20 0 1 0 987654 1000 100 18446744073709551615";
        assert_eq!(stat_fields(stat), Some((4200, 987654)));
        assert_eq!(stat_fields("4242 (x) S"), None);
        let me = read_proc(std::process::id()).unwrap();
        assert_eq!(me.exe, Some(std::env::current_exe().unwrap()));
        assert_eq!(read_proc(0), None);
    }

    /// Un `/proc` de mentira: el árbol de una instalación de verdad, más lo que puede armar
    /// el `build()` de un PKGBUILD.
    fn fake_proc(pid: u32) -> Option<Proc> {
        let helper = Some(PathBuf::from("/usr/bin/smooty-core"));
        let p = |ppid, euid, start, exe: Option<PathBuf>| {
            Some(Proc {
                ppid,
                euid: Some(euid),
                start,
                exe,
            })
        };
        match pid {
            1 => p(0, 0, 1, None),
            // El núcleo, el sudo que lanzó para los repos y su ayudante.
            100 => p(50, 1000, 10, Some("/usr/bin/smooty-core".into())),
            200 => p(100, 0, 20, None),
            201 => p(200, 1000, 21, helper),
            // paru (lanzado por el núcleo), el sudo que lanza y su ayudante.
            300 => p(100, 1000, 30, Some("/usr/bin/paru".into())),
            301 => p(300, 0, 31, None),
            302 => p(301, 1000, 32, helper),
            // makepkg, lanzado por paru; el `bash` del `build()`, un sudo suyo y su ayudante.
            310 => p(300, 1000, 40, Some("/usr/bin/bash".into())),
            311 => p(310, 1000, 41, Some("/usr/bin/bash".into())),
            312 => p(311, 0, 42, None),
            313 => p(312, 1000, 43, helper),
            // Un ayudante huérfano: ahora es hijo de init.
            320 => p(1, 1000, 44, helper),
            // Un ayudante lanzado directo por el `build()`.
            321 => p(311, 1000, 45, helper),
            // Otro programa (python) colgado del sudo de verdad.
            322 => p(200, 1000, 46, Some("/usr/bin/python".into())),
            _ => None,
        }
    }

    #[test]
    fn only_a_root_parent_launched_by_the_core_is_waited_for() {
        let exe = Path::new("/usr/bin/smooty-core");
        // 201 cuelga del sudo 200, hijo del núcleo (100): todavía puede faltar anotarlo.
        assert!(worth_waiting(201, 100, exe, &Parent::Root, &fake_proc));
        // El sudo de paru (su padre no es el núcleo), un huérfano, uno del `build()`, otro
        // programa u otro núcleo: se rechazan enseguida.
        for pid in [302, 313, 320, 321, 322, 999] {
            assert!(
                !worth_waiting(pid, 100, exe, &Parent::Root, &fake_proc),
                "{pid}"
            );
        }
        assert!(!worth_waiting(201, 101, exe, &Parent::Root, &fake_proc));
    }

    #[test]
    fn only_helpers_hanging_from_our_processes_are_trusted() {
        let exe = Path::new("/usr/bin/smooty-core");
        let spawned = [
            Spawned {
                pid: 200,
                start: 20,
                sudo: true,
            },
            Spawned {
                pid: 300,
                start: 30,
                sudo: false,
            },
        ];
        let ok = |pid: u32, spawned: &[Spawned]| {
            trusted(pid, 1000, 1000, exe, &Parent::Root, spawned, &fake_proc)
        };
        // Lo de verdad: el ayudante del sudo de los repos y el del sudo de paru.
        assert!(ok(201, &spawned));
        assert!(ok(302, &spawned));
        // El sudo de un `build()`, un huérfano, uno lanzado por el `build()` y otro programa.
        for pid in [313, 320, 321, 322, 999] {
            assert!(!ok(pid, &spawned), "{pid}");
        }
        // Otro usuario.
        assert!(!trusted(
            201,
            1001,
            1000,
            exe,
            &Parent::Root,
            &spawned,
            &fake_proc
        ));
        // Un número reusado: el sudo anotado arrancó en otro momento.
        let reused = [Spawned {
            pid: 200,
            start: 19,
            sudo: true,
        }];
        assert!(!ok(201, &reused));
        let reused = [Spawned {
            pid: 300,
            start: 29,
            sudo: false,
        }];
        assert!(!ok(302, &reused));
        // Anotados con otro papel: paru no es el padre del ayudante, ni sudo su abuelo.
        let swapped = [
            Spawned {
                pid: 200,
                start: 20,
                sudo: false,
            },
            Spawned {
                pid: 300,
                start: 30,
                sudo: true,
            },
        ];
        assert!(!ok(201, &swapped) && !ok(302, &swapped));
        // Un padre que no es root, aunque sea nuestro.
        let not_root = |pid: u32| {
            let mut proc = fake_proc(pid)?;
            if pid == 200 {
                proc.euid = Some(1000);
            }
            Some(proc)
        };
        assert!(!trusted(
            201,
            1000,
            1000,
            exe,
            &Parent::Root,
            &spawned,
            &not_root
        ));
        // Quien llamó dejó de ser el mismo mientras se miraba.
        let calls = std::cell::Cell::new(0);
        let changing = |pid: u32| {
            let mut proc = fake_proc(pid)?;
            if pid == 201 {
                calls.set(calls.get() + 1);
                if calls.get() > 1 {
                    proc.start += 1;
                }
            }
            Some(proc)
        };
        assert!(!trusted(
            201,
            1000,
            1000,
            exe,
            &Parent::Root,
            &spawned,
            &changing
        ));
        // Para las pruebas: el padre por su programa en vez de por root.
        let sh = Parent::Exe("/usr/bin/bash".into());
        let spawned_sh = [Spawned {
            pid: 311,
            start: 41,
            sudo: true,
        }];
        assert!(trusted(321, 1000, 1000, exe, &sh, &spawned_sh, &fake_proc));
        assert!(!trusted(
            321,
            1000,
            1000,
            exe,
            &Parent::Root,
            &spawned_sh,
            &fake_proc
        ));
    }

    #[test]
    fn askpass_needs_a_private_folder() {
        let dir = tempfile::tempdir().unwrap();
        let open = dir.path().join("abierta");
        fs::create_dir(&open).unwrap();
        fs::set_permissions(&open, fs::Permissions::from_mode(0o777)).unwrap();
        assert!(
            Askpass::start(
                &open,
                Path::new("/bin/true"),
                Secret("x".into()),
                Parent::Root
            )
            .is_err()
        );
    }

    #[test]
    fn an_updated_smooty_is_detected() {
        // Si el programa se reemplazó mientras corre, `/proc/self/exe` lo dice así.
        assert!(replaced(Path::new("/usr/bin/smooty-core (deleted)")));
        assert!(!replaced(Path::new("/usr/bin/smooty-core")));
        assert!(!replaced(Path::new("/home/ana/(deleted)/smooty-core")));
        assert!(!replaced(Path::new("")));
    }

    #[test]
    fn an_updated_smooty_asks_to_be_restarted() {
        let dir = tempfile::tempdir().unwrap();
        let mut t = tools(dir.path(), no_get());
        t.exe = PathBuf::from("/usr/bin/smooty-core (deleted)");
        fake(dir.path(), "sudo", "exit 0");
        fake(dir.path(), "pacman", "exit 0");
        let (events, emit) = sink();
        install(&t, job("btop", "repo", "x"), &emit);
        assert_eq!(
            states(&events.lock().unwrap()),
            [("error".into(), UPDATED.into())]
        );
        assert_eq!(log(dir.path(), "sudo"), "");
    }

    #[test]
    fn wrong_password_is_mal_and_nothing_runs() {
        let dir = tempfile::tempdir().unwrap();
        let t = tools(dir.path(), no_get());
        fake(dir.path(), "sudo", "echo 'Sorry, try again.' >&2; exit 1");
        fake(dir.path(), "pacman", "exit 0");
        let (events, emit) = sink();
        install(&t, job("btop", "repo", "mala"), &emit);
        assert_eq!(
            states(&events.lock().unwrap()),
            [
                ("validando".into(), String::new()),
                ("mal".into(), String::new())
            ]
        );
        assert_eq!(log(dir.path(), "sudo"), "-k -A -v\n");
        assert_eq!(log(dir.path(), "pacman"), "");
        // No quedó nada de la instalación.
        let left: Vec<_> = fs::read_dir(t.runtime.as_ref().unwrap().join("smooty"))
            .unwrap()
            .collect();
        assert!(left.is_empty(), "{left:?}");

        // Vacía o con un salto de línea, ni se prueba.
        let (events, emit) = sink();
        install(&t, job("btop", "repo", ""), &emit);
        install(&t, job("btop", "repo", "a\nb"), &emit);
        assert_eq!(
            states(&events.lock().unwrap()),
            [("mal".into(), String::new()), ("mal".into(), String::new())]
        );
        assert_eq!(log(dir.path(), "sudo"), "-k -A -v\n");
    }

    #[test]
    fn sudo_refusals_and_missing_tools_are_explained() {
        let dir = tempfile::tempdir().unwrap();
        let t = tools(dir.path(), no_get());
        let run = |j: Job| {
            let (events, emit) = sink();
            install(&t, j, &emit);
            let s = states(&events.lock().unwrap());
            s.last().unwrap().clone()
        };
        assert_eq!(
            run(job("btop", "repo", "x")),
            ("error".into(), NO_SUDO.into())
        );
        fake(
            dir.path(),
            "sudo",
            "echo 'ana is not in the sudoers file.' >&2; exit 1",
        );
        assert_eq!(
            run(job("btop", "repo", "x")),
            ("error".into(), NO_PACMAN.into())
        );
        assert_eq!(
            run(job("btop", "aur", "x")),
            ("error".into(), NO_HELPER.into())
        );
        fake(dir.path(), "pacman", "exit 0");
        assert_eq!(
            run(job("btop", "repo", "x")),
            ("error".into(), NOT_SUDOER.into())
        );
        fs::write(t.root.join("var/lib/pacman/db.lck"), "").unwrap();
        assert_eq!(
            run(job("btop", "repo", "x")),
            ("error".into(), LOCKED.into())
        );
        assert_eq!(log(dir.path(), "sudo"), "-k -A -v\n");
    }

    #[test]
    fn worker_answers_helper_searches_in_order_and_one_install_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let get: Get = Arc::new(|_: &str| Ok((200, AUR_BTOP.to_string())));
        let t = tools(dir.path(), get);
        let ss = dir.path().join("ss.txt");
        fs::write(&ss, "extra/btop 1.4.8-1\n    A monitor of resources\n").unwrap();
        fake(
            dir.path(),
            "pacman",
            &format!("case \"$3\" in -Ss) /bin/cat '{}';; esac", ss.display()),
        );
        fake(dir.path(), "yay", "exit 0");
        // Un sudo que tarda en validar: la segunda instalación llega mientras tanto.
        let gate = dir.path().join("gate");
        fake(
            dir.path(),
            "sudo",
            &format!(
                "while [ ! -e '{}' ]; do /bin/sleep 0.02; done; exit 1",
                gate.display()
            ),
        );
        let (tx, rx) = mpsc::channel();
        let (events, emit) = sink();
        let emit: Emit = Arc::new(emit);
        let worker = thread::spawn(move || run(t, OneAtATime::default(), rx, emit));
        tx.send(PkgMsg::Search {
            id: 1,
            q: " btop\n".into(),
        })
        .unwrap();
        tx.send(PkgMsg::Install(job("btop", "repo", "x"))).unwrap();
        let wait = |n: usize| {
            let start = Instant::now();
            while events.lock().unwrap().len() < n {
                assert!(
                    start.elapsed() < Duration::from_secs(5),
                    "{:?}",
                    events.lock().unwrap()
                );
                thread::sleep(POLL);
            }
        };
        wait(4);
        let mut second = job("btop", "repo", "x");
        second.id = 8;
        tx.send(PkgMsg::Install(second)).unwrap();
        wait(5);
        fs::write(&gate, "").unwrap();
        wait(6);
        tx.send(PkgMsg::Helper).unwrap();
        wait(7);
        drop(tx);
        worker.join().unwrap();
        let events = events.lock().unwrap();
        assert_eq!(events[0], Event::PkgHelper { aur: "yay".into() });
        let results: Vec<(&str, usize)> = events
            .iter()
            .filter_map(|e| match e {
                Event::PkgResults {
                    id: 1,
                    origin,
                    items,
                    error,
                } if error.is_empty() => Some((origin.as_str(), items.len())),
                _ => None,
            })
            .collect();
        assert_eq!(results, [("repo", 1), ("aur", 5)]);
        let busy = Event::PkgState {
            id: 8,
            state: "error".into(),
            phase: String::new(),
            pct: 0,
            error: BUSY.into(),
            apps: vec![],
            reboot: None,
        };
        assert!(events.contains(&busy), "{events:?}");
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::PkgState { id: 7, state, .. } if state == "mal"))
        );
        assert_eq!(events.last(), Some(&Event::PkgHelper { aur: "yay".into() }));
    }

    #[test]
    fn apps_are_the_visible_desktop_files() {
        let dir = tempfile::tempdir().unwrap();
        let t = tools(dir.path(), no_get());
        let apps_dir = dir.path().join("share/applications");
        fs::create_dir_all(&apps_dir).unwrap();
        fs::write(apps_dir.join("btop.desktop"), "[Desktop Entry]\nType=Application\nName=btop++\nExec=btop\n[Desktop Action x]\nName=Otra\n").unwrap();
        fs::write(
            apps_dir.join("oculta.desktop"),
            "[Desktop Entry]\nName=Oculta\nNoDisplay=true\n",
        )
        .unwrap();
        fake(
            dir.path(),
            "pacman",
            &format!(
                "printf '%s\\n' /usr/bin/btop '{0}/btop.desktop' '{0}/oculta.desktop' '{0}/falta.desktop'",
                apps_dir.display()
            ),
        );
        assert_eq!(
            apps(&t, "btop"),
            [PkgApp {
                name: "btop++".into(),
                desktop: apps_dir.join("btop.desktop").to_string_lossy().into_owned(),
            }]
        );
        assert_eq!(log(dir.path(), "pacman"), "-Qlq -- btop\n");
    }
}
