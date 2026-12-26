//! Portapapeles con `cliphist`: el historial, sus miniaturas y los fijados.
//!
//! El historial es de `cliphist`; este módulo lo lee, decodifica las miniaturas y
//! guarda aparte los fijados (un archivo por fijado), porque `cliphist` le cambia el id
//! a una entrada cada vez que se vuelve a copiar. El trabajador además mantiene vivo
//! `wl-paste --watch cliphist store`, que es lo que llena el historial.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use super::pidfile::{self, Tracked};
use super::{cmd, panic_text};
use crate::compositor::Env;
use crate::proto::{ClipItem, Event};

/// Fuente de los errores del portapapeles.
const SOURCE: &str = "clip";
/// Tiempo límite de cada llamada a `cliphist` y `wl-copy`.
const TIMEOUT: Duration = Duration::from_secs(5);
/// Cada cuánto se revisan el vigía y los cambios.
const TICK: Duration = Duration::from_millis(500);
/// Cuántas imágenes, de las más nuevas, tienen miniatura.
const THUMBS: usize = 30;
/// Largo de la vista previa, como la de `cliphist`.
const PREVIEW: usize = 100;
/// Formatos de imagen que se muestran.
const IMAGES: [&str; 6] = ["png", "jpeg", "jpg", "gif", "webp", "bmp"];
/// Lo que dice `cliphist list` cuando todavía no se copió nada.
const NO_HISTORY: &str = "please store something first";
/// Cuántas entradas, de las más nuevas, se miran para confirmar que `cliphist store`
/// guardó lo que se le dio (pudo entrar otra copia en el medio).
const STORED: usize = 5;
/// Espera antes de relanzar el vigía: la primera, y el tope al que llega duplicándose.
const FIRST_DELAY: Duration = Duration::from_secs(1);
const MAX_DELAY: Duration = Duration::from_secs(30);

/// Pedido para el trabajador del portapapeles. `pinned` dice si `id` es un fijado.
pub enum ClipMsg {
    /// La shell empieza (`true`) o deja (`false`) de mirar el historial.
    Watch(bool),
    Copy {
        id: String,
        pinned: bool,
    },
    Delete {
        id: String,
        pinned: bool,
    },
    /// Fija la entrada, o la desfija si `pinned`.
    Pin {
        id: String,
        pinned: bool,
    },
    /// El texto entero de la entrada, para las acciones con IA: contesta `clip_text`.
    Text {
        id: String,
        pinned: bool,
    },
}

/// Lo más largo que se devuelve del texto de una entrada, en letras.
pub const TEXT_MAX: usize = 8000;

/// Las líneas `id<tab>vista` de `cliphist list`; las demás se saltean.
pub fn parse_list(out: &str) -> Vec<(String, String)> {
    out.lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(id, _)| numeric(id))
        .map(|(id, view)| (id.to_string(), view.to_string()))
        .collect()
}

fn numeric(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())
}

/// Si la vista es la de una entrada binaria, del formato que sea.
fn is_binary(view: &str) -> bool {
    view.starts_with("[[ binary data ") && view.ends_with(" ]]")
}

/// Formato y tamaño de la vista `[[ binary data 12 KiB png 1920x1080 ]]`, si es de una
/// imagen que se pueda mostrar.
pub fn binary_info(preview: &str) -> Option<(String, String)> {
    let inner = preview
        .strip_prefix("[[ binary data ")?
        .strip_suffix(" ]]")?;
    let mut words = inner.split_whitespace().rev();
    let (size, format) = (words.next()?, words.next()?);
    let (width, height) = size.split_once('x')?;
    (IMAGES.contains(&format) && numeric(width) && numeric(height))
        .then(|| (format.to_string(), size.to_string()))
}

/// La vista previa de un texto, como la arma `cliphist`: en una línea y recortada.
pub fn preview(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(PREVIEW) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line,
    }
}

/// FNV-1a de 64 bits, en 16 dígitos hex.
pub fn hash(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// El formato de imagen de `bytes`, según la firma del principio.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(b"\xFF\xD8\xFF") {
        Some("jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("webp")
    // Con solo `BM`, un texto como "BMW" pasaría por imagen: los 4 bytes reservados
    // de la cabecera son cero.
    } else if bytes.starts_with(b"BM") && bytes.get(6..10) == Some(&[0; 4]) {
        Some("bmp")
    } else {
        None
    }
}

/// Dónde está cada cosa del portapapeles.
pub struct Paths {
    /// Base de `cliphist`: solo se mira cuándo cambió.
    pub db: PathBuf,
    /// Miniaturas.
    pub cache: PathBuf,
    /// Fijados.
    pub pins: PathBuf,
}

impl Paths {
    /// Las rutas según el entorno; `None` sin `HOME`.
    pub fn from_env(env: &Env) -> Option<Paths> {
        let var = |name: &str| env.get(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let home = var("HOME")?;
        let cache = var("XDG_CACHE_HOME").unwrap_or_else(|| home.join(".cache"));
        let runtime = var("XDG_RUNTIME_DIR").unwrap_or_else(|| home.join(".cache"));
        Some(Paths {
            db: cache.join("cliphist/db"),
            cache: runtime.join("smooty/clip"),
            pins: home.join(".config/smooty/pinned"),
        })
    }
}

/// Corre un programa con argumentos y entrada, y devuelve su salida.
pub type Pipe<'a> = &'a dyn Fn(&str, &[&str], &[u8]) -> io::Result<Vec<u8>>;
/// Como `Pipe`, sin mirar la salida (`cmd::feed`).
pub type Feed<'a> = &'a dyn Fn(&str, &[&str], &[u8]) -> io::Result<()>;

/// Cómo se corren `cliphist` y `wl-copy`.
pub struct Tools<'a> {
    pub pipe: Pipe<'a>,
    pub feed: Feed<'a>,
}

/// La entrada que esperan `cliphist decode` y `cliphist delete`.
fn entry(id: &str) -> Vec<u8> {
    format!("{id}\t\n").into_bytes()
}

/// El archivo del fijado `id`. El id llega de afuera: solo vale un nombre suelto.
fn pin_file(p: &Paths, id: &str) -> Result<PathBuf, String> {
    let plain = Path::new(id).file_name().is_some_and(|name| name == id);
    if plain {
        Ok(p.pins.join(id))
    } else {
        Err(missing(id))
    }
}

fn missing(id: &str) -> String {
    format!("no encontré la entrada {id}")
}

/// Mensaje de una falla de `prog`; `what` completa "no se pudo…".
fn describe(prog: &str, what: &str, error: &io::Error) -> String {
    if error.kind() == ErrorKind::NotFound {
        format!("no está instalado {prog}")
    } else {
        format!("no se pudo {what}: {error}")
    }
}

/// Los bytes de la entrada `id` del historial.
fn decode(id: &str, t: &Tools) -> Result<Vec<u8>, String> {
    match (t.pipe)("cliphist", &["decode"], &entry(id)) {
        Ok(bytes) if !bytes.is_empty() => Ok(bytes),
        Err(e) if e.kind() == ErrorKind::NotFound => Err(describe("cliphist", "leer", &e)),
        _ => Err(missing(id)),
    }
}

fn read_pin(p: &Paths, id: &str) -> Result<Vec<u8>, String> {
    fs::read(pin_file(p, id)?).map_err(|_| missing(id))
}

/// El fijado de `file`, si es un texto o una imagen.
fn pin_item(file: &Path) -> Option<ClipItem> {
    let id = file.file_name()?.to_str()?.to_string();
    let ext = file.extension()?.to_str()?;
    let mut item = ClipItem {
        id,
        kind: "text".into(),
        text: String::new(),
        image: String::new(),
        info: String::new(),
    };
    if ext == "txt" {
        item.text = preview(&String::from_utf8_lossy(&fs::read(file).ok()?));
    } else if IMAGES.contains(&ext) {
        item.kind = "image".into();
        item.image = file.to_string_lossy().into_owned();
        item.info = ext.to_string();
    } else {
        return None;
    }
    Some(item)
}

/// Los fijados, del más nuevo al más viejo.
fn pins(p: &Paths) -> Vec<ClipItem> {
    let Ok(dir) = fs::read_dir(&p.pins) else {
        return Vec::new();
    };
    let mut found: Vec<(SystemTime, ClipItem)> = dir
        .filter_map(Result::ok)
        .filter_map(|file| Some((modified(&file.path())?, pin_item(&file.path())?)))
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    found.into_iter().map(|(_, item)| item).collect()
}

fn thumb(p: &Paths, id: &str, format: &str) -> PathBuf {
    p.cache.join(format!("{id}.{format}"))
}

/// El historial y los fijados, como los muestra la shell.
pub fn snapshot(p: &Paths, t: &Tools) -> Event {
    read(p, t).0
}

/// Los textos fijados: de cada vista previa, los hashes de los que la tienen.
fn pinned_texts(pins: &[ClipItem]) -> HashMap<&str, Vec<&str>> {
    let mut texts: HashMap<&str, Vec<&str>> = HashMap::new();
    for pin in pins.iter().filter(|pin| pin.kind == "text") {
        let stem = pin.id.strip_suffix(".txt").unwrap_or(&pin.id);
        texts.entry(&pin.text).or_default().push(stem);
    }
    texts
}

/// Si la entrada de texto `id` ya está entre los fijados. Con la vista entera alcanza;
/// si está recortada, otro texto puede empezar igual y hay que comparar el contenido.
fn is_pinned(id: &str, view: &str, pinned: &HashMap<&str, Vec<&str>>, t: &Tools) -> bool {
    pinned.get(view).is_some_and(|stems| {
        !view.ends_with('…')
            || decode(id, t).is_ok_and(|bytes| stems.contains(&hash(&bytes).as_str()))
    })
}

/// El historial ya mostrado, sin lo que está en `pins`, para cuando no se puede volver a
/// listar. Una vista recortada que coincide se queda solo si se lee y es otro texto: la
/// que se acaba de fijar ya no está en `cliphist`.
fn unpinned(items: &[ClipItem], pins: &[ClipItem], t: &Tools) -> Vec<ClipItem> {
    let pinned = pinned_texts(pins);
    let repeated = |item: &ClipItem| {
        item.kind == "text"
            && pinned.get(item.text.as_str()).is_some_and(|stems| {
                !item.text.ends_with('…')
                    || !decode(&item.id, t)
                        .is_ok_and(|bytes| !stems.contains(&hash(&bytes).as_str()))
            })
    };
    items
        .iter()
        .filter(|item| !repeated(item))
        .cloned()
        .collect()
}

/// Como `snapshot`, y además por qué no se pudo leer el historial, si falló.
fn read(p: &Paths, t: &Tools) -> (Event, Option<String>) {
    let pins = pins(p);
    let (listed, available, error) = match (t.pipe)("cliphist", &["list"], b"") {
        Ok(out) => (out, true, None),
        Err(e) if e.kind() == ErrorKind::NotFound => (Vec::new(), false, None),
        Err(e) if e.to_string().contains(NO_HISTORY) => (Vec::new(), true, None),
        Err(e) => (
            Vec::new(),
            true,
            Some(format!("no se pudo leer el historial: {e}")),
        ),
    };
    let listed = String::from_utf8_lossy(&listed);
    let pinned = pinned_texts(&pins);
    // Solo las `THUMBS` imágenes más nuevas tienen miniatura (ver `fill_thumbs`).
    let mut images = 0;
    let items = parse_list(&listed)
        .into_iter()
        .filter_map(|(id, view)| {
            let mut item = ClipItem {
                id,
                kind: "text".into(),
                text: String::new(),
                image: String::new(),
                info: String::new(),
            };
            if let Some((format, size)) = binary_info(&view) {
                images += 1;
                let file = thumb(p, &item.id, &format);
                if images <= THUMBS && file.exists() {
                    item.image = file.to_string_lossy().into_owned();
                }
                item.kind = "image".into();
                item.info = format!("{format} {size}");
            } else if is_binary(&view) || is_pinned(&item.id, &view, &pinned, t) {
                return None;
            } else {
                item.text = view;
            }
            Some(item)
        })
        .collect();
    let event = Event::Clip {
        available,
        pins,
        items,
    };
    (event, error)
}

/// Deja en la carpeta solo las miniaturas de las `max` imágenes más nuevas de `items`
/// (está en la memoria, y el historial puede tener cientos) y decodifica las que falten.
/// Devuelve si escribió alguna.
pub fn fill_thumbs(p: &Paths, items: &[ClipItem], t: &Tools, max: usize) -> bool {
    let newest: Vec<&ClipItem> = items
        .iter()
        .filter(|item| item.kind == "image")
        .take(max)
        .collect();
    let ids: HashSet<&str> = newest.iter().map(|item| item.id.as_str()).collect();
    if let Ok(dir) = fs::read_dir(&p.cache) {
        for file in dir.filter_map(Result::ok).map(|file| file.path()) {
            let stem = file.file_stem().and_then(|stem| stem.to_str());
            if !stem.is_some_and(|stem| ids.contains(stem)) {
                let _ = fs::remove_file(&file);
            }
        }
    }
    let mut wrote = false;
    for item in newest {
        let Some(format) = item.info.split(' ').next() else {
            continue;
        };
        let file = thumb(p, &item.id, format);
        if file.exists() {
            continue;
        }
        let Ok(bytes) = decode(&item.id, t) else {
            continue;
        };
        wrote |= write_private(&file, &bytes).is_ok();
    }
    wrote
}

/// Escribe `bytes` en `file`, legible solo por la persona (lo copiado puede ser una
/// contraseña) y entero o nada: primero a un temporal y después se renombra.
fn write_private(file: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = file.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let written = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)
        .and_then(|mut out| out.write_all(bytes))
        .and_then(|()| fs::rename(&tmp, file));
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

/// Vuelve a copiar una entrada del historial o un fijado.
pub fn copy(p: &Paths, id: &str, pinned: bool, t: &Tools) -> Result<(), String> {
    let bytes = if pinned {
        read_pin(p, id)?
    } else {
        decode(id, t)?
    };
    let mime = sniff(&bytes).map(|format| format!("image/{format}"));
    let args: Vec<&str> = match &mime {
        Some(mime) => vec!["-t", mime],
        None => Vec::new(),
    };
    (t.feed)("wl-copy", &args, &bytes).map_err(|e| describe("wl-copy", "copiar", &e))
}

/// El texto entero de una entrada del historial o de un fijado (`cliphist list` solo da una
/// vista de 100 letras en una línea), hasta `TEXT_MAX` letras. Una imagen no es texto.
pub fn text(p: &Paths, id: &str, pinned: bool, t: &Tools) -> Result<String, String> {
    let bytes = if pinned {
        read_pin(p, id)?
    } else {
        decode(id, t)?
    };
    if sniff(&bytes).is_some() {
        return Err("la entrada es una imagen, no un texto".into());
    }
    Ok(String::from_utf8_lossy(&bytes)
        .chars()
        .take(TEXT_MAX)
        .collect())
}

/// Borra una entrada del historial o un fijado.
pub fn delete(p: &Paths, id: &str, pinned: bool, t: &Tools) -> Result<(), String> {
    if pinned {
        return fs::remove_file(pin_file(p, id)?).map_err(|_| missing(id));
    }
    (t.pipe)("cliphist", &["delete"], &entry(id))
        .map(drop)
        .map_err(|e| describe("cliphist", "borrar", &e))
}

/// Devuelve `bytes` al historial y confirma que quedaron: `cliphist store` puede
/// descartarlos (por grandes, por ejemplo) sin avisar.
fn store(bytes: &[u8], t: &Tools) -> Result<(), String> {
    let failed = |e| describe("cliphist", "desfijar", &e);
    (t.pipe)("cliphist", &["store"], bytes).map_err(failed)?;
    let listed = (t.pipe)("cliphist", &["list"], b"").map_err(failed)?;
    let stored = parse_list(&String::from_utf8_lossy(&listed))
        .iter()
        .take(STORED)
        .any(|(id, _)| decode(id, t).is_ok_and(|kept| kept == bytes));
    if stored {
        Ok(())
    } else {
        Err("no se pudo desfijar: cliphist no guardó la entrada".into())
    }
}

/// Fija una entrada del historial, o la desfija si `pinned`. En los dos sentidos se
/// guarda primero la copia nueva y recién después se borra la vieja.
pub fn pin(p: &Paths, id: &str, pinned: bool, t: &Tools) -> Result<(), String> {
    if pinned {
        let bytes = read_pin(p, id)?;
        // `cliphist` descarta lo que está en blanco: se perdería.
        if String::from_utf8_lossy(&bytes).trim().is_empty() {
            return Err("no se puede desfijar una entrada en blanco".into());
        }
        store(&bytes, t)?;
        return delete(p, id, true, t);
    }
    let bytes = decode(id, t)?;
    let name = format!("{}.{}", hash(&bytes), sniff(&bytes).unwrap_or("txt"));
    write_private(&p.pins.join(name), &bytes).map_err(|e| format!("no se pudo fijar: {e}"))?;
    delete(p, id, false, t)
}

/// Mantiene vivo `wl-paste --watch cliphist store`, con su pid anotado. Si se cae, lo
/// relanza esperando cada vez más.
struct Watcher {
    path: Option<String>,
    pid_file: Option<PathBuf>,
    running: Option<(Tracked, Instant)>,
    delay: Duration,
    retry_at: Instant,
}

impl Watcher {
    fn new(env: &Env) -> Watcher {
        Watcher {
            path: env.get("PATH").cloned(),
            pid_file: pidfile::path(env, "clip"),
            running: None,
            delay: FIRST_DELAY,
            retry_at: Instant::now(),
        }
    }

    fn tick(&mut self) {
        if let Some((child, since)) = &mut self.running {
            if matches!(child.child().try_wait(), Ok(None)) {
                return;
            }
            // Si venía andando bien, las esperas arrancan de nuevo.
            if since.elapsed() >= MAX_DELAY {
                self.delay = FIRST_DELAY;
            }
            self.running = None;
            self.wait();
        }
        if Instant::now() < self.retry_at {
            return;
        }
        let find = |prog| cmd::which(prog, self.path.as_deref());
        let (Some(paste), Some(_)) = (find("wl-paste"), find("cliphist")) else {
            return;
        };
        let spawned = Tracked::spawn(
            Command::new(paste)
                .arg("--watch")
                .arg("cliphist")
                .arg("store")
                // `wl-paste` busca `cliphist` en el `PATH`: que sea donde se lo encontró.
                .env("PATH", self.path.as_deref().unwrap_or_default())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null()),
            self.pid_file.clone(),
        );
        match spawned {
            Ok(child) => self.running = Some((child, Instant::now())),
            Err(_) => self.wait(),
        }
    }

    fn wait(&mut self) {
        self.retry_at = Instant::now() + self.delay;
        self.delay = (self.delay * 2).min(MAX_DELAY);
    }

    /// Le pide al vigía que termine y lo espera un segundo; si no, `Tracked` lo mata.
    fn stop(mut self) {
        let Some((mut child, _)) = self.running.take() else {
            return;
        };
        if matches!(child.child().try_wait(), Ok(None)) {
            pidfile::signal(child.id(), "TERM");
            let limit = Instant::now() + Duration::from_secs(1);
            while matches!(child.child().try_wait(), Ok(None)) && Instant::now() < limit {
                thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Lo que se le muestra a la shell mientras mira, y cuándo cambió por última vez.
#[derive(Default)]
struct View {
    watched: bool,
    last: Option<Event>,
    /// La última falla al leer el historial, para no repetirla en cada cambio.
    error: Option<String>,
    stamps: (Option<SystemTime>, Option<SystemTime>),
}

/// Emite el historial y, si faltaban miniaturas, otra vez con ellas. Sin `force`, no
/// repite lo que ya se mandó: hay versiones de `cliphist` que tocan la base al listar.
fn refresh(view: &mut View, p: &Paths, t: &Tools, force: bool, emit: &dyn Fn(Event)) {
    view.stamps = (modified(&p.db), modified(&p.pins));
    let (event, error) = read(p, t);
    if let Some(msg) = &error {
        if force || view.error != error {
            emit(Event::error_from(SOURCE, msg.clone()));
        }
        view.error = error;
        // Queda el historial que ya se mostraba y no se toca ninguna miniatura, pero
        // los fijados se mandan igual: no salen de `cliphist`. Lo recién fijado se saca
        // del historial, para no mostrarlo dos veces.
        let event = match (&view.last, event) {
            (
                Some(Event::Clip {
                    available, items, ..
                }),
                Event::Clip { pins, .. },
            ) => {
                let items = unpinned(items, &pins, t);
                Event::Clip {
                    available: *available,
                    pins,
                    items,
                }
            }
            (_, event) => event,
        };
        if view.last.as_ref() != Some(&event) {
            view.last = Some(event.clone());
            emit(event);
        }
        return;
    }
    view.error = None;
    if force || view.last.as_ref() != Some(&event) {
        view.last = Some(event.clone());
        emit(event.clone());
    }
    if let Event::Clip { items, .. } = &event
        && fill_thumbs(p, items, t, THUMBS)
    {
        // Si ahora no se puede listar, queda lo que se acaba de mandar.
        if let (event, None) = read(p, t) {
            view.last = Some(event.clone());
            emit(event);
        }
    }
}

fn handle(msg: ClipMsg, view: &mut View, p: Option<&Paths>, t: &Tools, emit: &dyn Fn(Event)) {
    let Some(p) = p else {
        if matches!(msg, ClipMsg::Watch(true)) {
            emit(Event::Clip {
                available: false,
                pins: Vec::new(),
                items: Vec::new(),
            });
        }
        return;
    };
    // Leer el texto no cambia nada: contesta y listo.
    if let ClipMsg::Text { id, pinned } = msg {
        let (text, error) = match text(p, &id, pinned, t) {
            Ok(text) => (text, String::new()),
            Err(e) => (String::new(), e),
        };
        emit(Event::ClipText {
            id,
            pinned,
            text,
            error,
        });
        return;
    }
    let result = match msg {
        ClipMsg::Text { .. } => Ok(()),
        ClipMsg::Watch(watched) => {
            view.watched = watched;
            // La shell empieza de cero: no hay nada mostrado.
            view.last = None;
            Ok(())
        }
        ClipMsg::Copy { id, pinned } => copy(p, &id, pinned, t),
        ClipMsg::Delete { id, pinned } => delete(p, &id, pinned, t),
        ClipMsg::Pin { id, pinned } => pin(p, &id, pinned, t),
    };
    if let Err(msg) = result {
        emit(Event::error_from(SOURCE, msg));
    }
    if view.watched {
        refresh(view, p, t, true, emit);
    }
}

/// Corre `job` sin que un pánico se lleve puesto al trabajador.
fn guarded(emit: &dyn Fn(Event), job: impl FnOnce()) {
    if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(job)) {
        emit(Event::error_from(
            SOURCE,
            format!("falló el portapapeles: {}", panic_text(&*payload)),
        ));
    }
}

/// Atiende los pedidos del portapapeles hasta que se suelta el `Sender`.
pub fn worker(env: Env, rx: Receiver<ClipMsg>, emit: &dyn Fn(Event)) {
    if let Some(file) = pidfile::path(&env, "clip") {
        pidfile::reap(&file, &["wl-paste"], "TERM", Duration::from_secs(1));
    }
    let path = env.get("PATH").cloned();
    let find = |prog: &str| {
        cmd::which(prog, path.as_deref()).ok_or_else(|| io::Error::from(ErrorKind::NotFound))
    };
    let pipe =
        |prog: &str, args: &[&str], input: &[u8]| cmd::pipe(find(prog)?, args, input, TIMEOUT);
    let feed =
        |prog: &str, args: &[&str], input: &[u8]| cmd::feed(find(prog)?, args, input, TIMEOUT);
    let tools = Tools {
        pipe: &pipe,
        feed: &feed,
    };
    let paths = Paths::from_env(&env);
    let mut view = View::default();
    let mut watcher = Watcher::new(&env);
    loop {
        watcher.tick();
        match rx.recv_timeout(TICK) {
            Ok(msg) => guarded(emit, || {
                handle(msg, &mut view, paths.as_ref(), &tools, emit);
            }),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if view.watched
            && let Some(p) = &paths
            && view.stamps != (modified(&p.db), modified(&p.pins))
        {
            guarded(emit, || refresh(&mut view, p, &tools, false, emit));
        }
    }
    watcher.stop();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::os::unix::fs::PermissionsExt;

    const PNG: &[u8] = include_bytes!("../../tests/fixtures/clip/punto.png");

    type Call = (String, Vec<String>, Vec<u8>);

    /// `cliphist` y `wl-copy` de mentira: anota cada llamada y contesta lo que dice
    /// `answer` según el programa, los argumentos y la entrada.
    struct Fake<F> {
        calls: RefCell<Vec<Call>>,
        answer: F,
    }

    impl<F: Fn(&str, &[&str], &[u8]) -> io::Result<Vec<u8>>> Fake<F> {
        fn new(answer: F) -> Fake<F> {
            Fake {
                calls: RefCell::new(Vec::new()),
                answer,
            }
        }

        fn call(&self, prog: &str, args: &[&str], input: &[u8]) -> io::Result<Vec<u8>> {
            self.calls.borrow_mut().push((
                prog.into(),
                args.iter().map(|a| a.to_string()).collect(),
                input.to_vec(),
            ));
            (self.answer)(prog, args, input)
        }

        fn with<T>(&self, run: impl FnOnce(&Tools) -> T) -> T {
            let pipe = |p: &str, a: &[&str], i: &[u8]| self.call(p, a, i);
            let feed = |p: &str, a: &[&str], i: &[u8]| self.call(p, a, i).map(drop);
            run(&Tools {
                pipe: &pipe,
                feed: &feed,
            })
        }
    }

    fn paths() -> (tempfile::TempDir, Paths) {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths {
            db: dir.path().join("db"),
            cache: dir.path().join("cache"),
            pins: dir.path().join("pinned"),
        };
        fs::create_dir_all(&paths.cache).unwrap();
        fs::create_dir_all(&paths.pins).unwrap();
        (dir, paths)
    }

    fn listing(out: &'static str) -> impl Fn(&str, &[&str], &[u8]) -> io::Result<Vec<u8>> {
        move |_, args, _| {
            Ok(match args.first() {
                Some(&"list") => out.as_bytes().to_vec(),
                _ => Vec::new(),
            })
        }
    }

    fn parts(event: Event) -> (bool, Vec<ClipItem>, Vec<ClipItem>) {
        match event {
            Event::Clip {
                available,
                pins,
                items,
            } => (available, pins, items),
            other => panic!("no es un evento clip: {other:?}"),
        }
    }

    #[test]
    fn parse_list_skips_garbage() {
        let out = "12\thola\tmundo\nbasura\nx\tno\n3\t[[ binary data 1 KiB png 2x2 ]]\n";
        assert_eq!(
            parse_list(out),
            [
                ("12".to_string(), "hola\tmundo".to_string()),
                (
                    "3".to_string(),
                    "[[ binary data 1 KiB png 2x2 ]]".to_string()
                ),
            ]
        );
    }

    #[test]
    fn binary_info_png() {
        assert_eq!(
            binary_info("[[ binary data 12 KiB png 1920x1080 ]]"),
            Some(("png".into(), "1920x1080".into()))
        );
        assert_eq!(binary_info("hola"), None);
        assert_eq!(binary_info("[[ binary data 12 KiB png ]]"), None);
    }

    #[test]
    fn non_image_binary_is_skipped() {
        assert_eq!(binary_info("[[ binary data 4 KiB zip ]]"), None);
        let (_dir, p) = paths();
        let fake = Fake::new(listing("7\t[[ binary data 4 KiB zip ]]\n6\thola\n"));
        let (_, _, items) = parts(fake.with(|t| snapshot(&p, t)));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "6");
    }

    #[test]
    fn preview_collapses_and_cuts() {
        assert_eq!(preview("  a\n\tb  "), "a b");
        assert_eq!(preview(&"x".repeat(101)), format!("{}…", "x".repeat(100)));
        assert_eq!(preview(&"ñ".repeat(100)), "ñ".repeat(100));
    }

    #[test]
    fn hash_stable() {
        assert_eq!(hash(b""), "cbf29ce484222325");
        assert_eq!(hash(b"a"), "af63dc4c8601ec8c");
    }

    #[test]
    fn sniff_formats() {
        assert_eq!(sniff(PNG), Some("png"));
        assert_eq!(sniff(b"\xFF\xD8\xFF\xE0"), Some("jpeg"));
        assert_eq!(sniff(b"GIF89a..."), Some("gif"));
        assert_eq!(sniff(b"RIFF\x01\x00\x00\x00WEBPVP8 "), Some("webp"));
        assert_eq!(
            sniff(b"BM\x46\x00\x00\x00\x00\x00\x00\x00\x36"),
            Some("bmp")
        );
        assert_eq!(sniff(b"BMW es una marca"), None);
        assert_eq!(sniff(b"hola"), None);
    }

    #[test]
    fn paths_follow_the_environment() {
        let env = |pairs: &[(&str, &str)]| -> Env {
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect()
        };
        let p = Paths::from_env(&env(&[("HOME", "/h")])).unwrap();
        assert_eq!(p.db, PathBuf::from("/h/.cache/cliphist/db"));
        assert_eq!(p.cache, PathBuf::from("/h/.cache/smooty/clip"));
        assert_eq!(p.pins, PathBuf::from("/h/.config/smooty/pinned"));
        let p = Paths::from_env(&env(&[
            ("HOME", "/h"),
            ("XDG_CACHE_HOME", "/c"),
            ("XDG_RUNTIME_DIR", "/r"),
        ]))
        .unwrap();
        assert_eq!(p.db, PathBuf::from("/c/cliphist/db"));
        assert_eq!(p.cache, PathBuf::from("/r/smooty/clip"));
        assert!(Paths::from_env(&Env::new()).is_none());
    }

    #[test]
    fn snapshot_orders_and_hides_pinned_text() {
        let (_dir, p) = paths();
        fs::write(p.pins.join("x.txt"), "hola  mundo").unwrap();
        let fake = Fake::new(listing("5\thola mundo\n4\tchau\n"));
        let (available, pins, items) = parts(fake.with(|t| snapshot(&p, t)));
        assert!(available);
        assert_eq!(items.len(), 1);
        assert_eq!(
            (items[0].id.as_str(), items[0].kind.as_str()),
            ("4", "text")
        );
        assert_eq!(items[0].text, "chau");
        assert_eq!(pins[0].text, "hola mundo");
        assert_eq!(pins[0].id, "x.txt");
    }

    #[test]
    fn snapshot_shows_images_and_newest_pins_first() {
        let (_dir, p) = paths();
        let old = p.pins.join("a.txt");
        fs::write(&old, "viejo").unwrap();
        fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(std::time::SystemTime::UNIX_EPOCH)
            .unwrap();
        fs::write(p.pins.join("b.png"), PNG).unwrap();
        fs::write(p.pins.join("resto.tmp"), "a medias").unwrap();
        fs::write(p.cache.join("2.png"), PNG).unwrap();
        let fake = Fake::new(listing(
            "2\t[[ binary data 1 KiB png 2x2 ]]\n1\t[[ binary data 1 KiB png 4x4 ]]\n",
        ));
        let (_, pins, items) = parts(fake.with(|t| snapshot(&p, t)));
        let ids: Vec<&str> = pins.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["b.png", "a.txt"]);
        assert_eq!(pins[0].kind, "image");
        assert_eq!(pins[0].info, "png");
        assert_eq!(pins[0].image, p.pins.join("b.png").to_str().unwrap());
        assert_eq!(items[0].kind, "image");
        assert_eq!(items[0].info, "png 2x2");
        assert_eq!(items[0].image, p.cache.join("2.png").to_str().unwrap());
        assert_eq!(items[1].image, "");
    }

    #[test]
    fn snapshot_without_cliphist_is_unavailable() {
        let (_dir, p) = paths();
        fs::write(p.pins.join("x.txt"), "fijo").unwrap();
        let fake = Fake::new(|_, _, _| Err(io::Error::from(ErrorKind::NotFound)));
        let (available, pins, items) = parts(fake.with(|t| snapshot(&p, t)));
        assert!(!available);
        assert!(items.is_empty());
        // Los fijados son de Smooty: se muestran igual (la shell decide).
        assert_eq!(pins.len(), 1);
    }

    #[test]
    fn fill_thumbs_limits_and_cleans() {
        let (_dir, p) = paths();
        fs::write(p.cache.join("9.png"), PNG).unwrap();
        let list = "3\t[[ binary data 1 KiB png 2x2 ]]\n\
                    2\t[[ binary data 1 KiB png 2x2 ]]\n\
                    1\t[[ binary data 1 KiB png 2x2 ]]\n";
        let fake = Fake::new(move |_, args, _| {
            Ok(match args.first() {
                Some(&"list") => list.as_bytes().to_vec(),
                _ => PNG.to_vec(),
            })
        });
        let (_, _, items) = parts(fake.with(|t| snapshot(&p, t)));
        assert!(fake.with(|t| fill_thumbs(&p, &items, t, 2)));
        let decoded: Vec<Vec<u8>> = fake
            .calls
            .borrow()
            .iter()
            .filter(|c| c.1 == ["decode"])
            .map(|c| c.2.clone())
            .collect();
        assert_eq!(decoded, [b"3\t\n".to_vec(), b"2\t\n".to_vec()]);
        assert!(p.cache.join("3.png").exists());
        assert!(p.cache.join("2.png").exists());
        assert!(!p.cache.join("1.png").exists());
        assert!(!p.cache.join("9.png").exists());
        // Con las dos ya hechas no se escribe nada ni se pasa a las más viejas.
        assert!(!fake.with(|t| fill_thumbs(&p, &items, t, 2)));
        assert!(!p.cache.join("1.png").exists());
    }

    #[test]
    fn fill_thumbs_keeps_only_the_newest() {
        let (_dir, p) = paths();
        // Las tres ya tienen miniatura y siguen en el historial: igual sobra una.
        for id in ["3", "2", "1"] {
            fs::write(p.cache.join(format!("{id}.png")), PNG).unwrap();
        }
        let list = "3\t[[ binary data 1 KiB png 2x2 ]]\n\
                    2\t[[ binary data 1 KiB png 2x2 ]]\n\
                    1\t[[ binary data 1 KiB png 2x2 ]]\n";
        let fake = Fake::new(listing(list));
        let (_, _, items) = parts(fake.with(|t| snapshot(&p, t)));
        assert!(!fake.with(|t| fill_thumbs(&p, &items, t, 2)));
        let mut left: Vec<String> = fs::read_dir(&p.cache)
            .unwrap()
            .map(|f| f.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["2.png", "3.png"]);
    }

    #[test]
    fn only_the_newest_images_show_a_thumb() {
        let (_dir, p) = paths();
        let list: String = (1..=THUMBS + 1)
            .rev()
            .map(|id| format!("{id}\t[[ binary data 1 KiB png 2x2 ]]\n"))
            .collect();
        // Aunque quede una miniatura vieja en la carpeta, la más vieja no la muestra.
        for id in 1..=THUMBS + 1 {
            fs::write(p.cache.join(format!("{id}.png")), PNG).unwrap();
        }
        let fake = Fake::new(move |_, _, _| Ok(list.as_bytes().to_vec()));
        let (_, _, items) = parts(fake.with(|t| snapshot(&p, t)));
        assert_eq!(items.len(), THUMBS + 1);
        assert!(items[..THUMBS].iter().all(|item| !item.image.is_empty()));
        assert_eq!(items[THUMBS].id, "1");
        assert_eq!(items[THUMBS].image, "");
    }

    #[test]
    fn pin_moves_entry_to_pins() {
        let (_dir, p) = paths();
        fs::remove_dir(&p.pins).unwrap();
        let fake = Fake::new(|_, args, _| {
            Ok(match args.first() {
                Some(&"decode") => b"hola".to_vec(),
                _ => Vec::new(),
            })
        });
        fake.with(|t| pin(&p, "12", false, t)).unwrap();
        let file = p.pins.join(format!("{}.txt", hash(b"hola")));
        assert_eq!(fs::read(&file).unwrap(), b"hola");
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o077, 0);
        assert_eq!(fs::read_dir(&p.pins).unwrap().count(), 1);
        let calls = fake.calls.borrow();
        let last = calls.last().unwrap();
        assert_eq!(last.0, "cliphist");
        assert_eq!(last.1, ["delete"]);
        assert_eq!(last.2, b"12\t\n");
    }

    /// `cliphist` con un historial de una sola entrada, la última que se guardó, si
    /// `stores`; si no, `store` la descarta sin avisar.
    fn history(stores: bool) -> impl Fn(&str, &[&str], &[u8]) -> io::Result<Vec<u8>> {
        let kept = RefCell::new(b"otra".to_vec());
        move |_, args, input| {
            Ok(match args.first() {
                Some(&"store") => {
                    if stores {
                        *kept.borrow_mut() = input.to_vec();
                    }
                    Vec::new()
                }
                Some(&"list") => b"8\tvista\n".to_vec(),
                Some(&"decode") => kept.borrow().clone(),
                _ => Vec::new(),
            })
        }
    }

    #[test]
    fn unpin_stores_back_and_removes() {
        let (_dir, p) = paths();
        fs::write(p.pins.join("x.txt"), "hola").unwrap();
        let fake = Fake::new(history(true));
        fake.with(|t| pin(&p, "x.txt", true, t)).unwrap();
        let calls = fake.calls.borrow();
        assert_eq!(calls[0].1, ["store"]);
        assert_eq!(calls[0].2, b"hola");
        assert!(!p.pins.join("x.txt").exists());
    }

    #[test]
    fn unpin_keeps_the_pin_if_the_entry_was_not_stored() {
        let (_dir, p) = paths();
        fs::write(p.pins.join("x.txt"), "hola").unwrap();
        let fake = Fake::new(history(false));
        let err = fake.with(|t| pin(&p, "x.txt", true, t)).unwrap_err();
        assert!(err.contains("no se pudo desfijar"), "{err}");
        assert!(p.pins.join("x.txt").exists());
    }

    #[test]
    fn unpin_refuses_blank_content() {
        let (_dir, p) = paths();
        for content in ["", " \n\t "] {
            fs::write(p.pins.join("x.txt"), content).unwrap();
            let fake = Fake::new(history(true));
            let err = fake.with(|t| pin(&p, "x.txt", true, t)).unwrap_err();
            assert!(err.contains("en blanco"), "{err}");
            assert!(p.pins.join("x.txt").exists());
            assert!(fake.calls.borrow().is_empty());
        }
    }

    #[test]
    fn unpin_keeps_the_pin_if_store_fails() {
        let (_dir, p) = paths();
        fs::write(p.pins.join("x.txt"), "hola").unwrap();
        let fake = Fake::new(|_, _, _| Err(io::Error::from(ErrorKind::NotFound)));
        let err = fake.with(|t| pin(&p, "x.txt", true, t)).unwrap_err();
        assert_eq!(err, "no está instalado cliphist");
        assert!(p.pins.join("x.txt").exists());
    }

    #[test]
    fn copy_pinned_image_uses_mime() {
        let (_dir, p) = paths();
        fs::write(p.pins.join("x.png"), PNG).unwrap();
        let fake = Fake::new(listing(""));
        fake.with(|t| copy(&p, "x.png", true, t)).unwrap();
        assert_eq!(
            *fake.calls.borrow(),
            [(
                "wl-copy".to_string(),
                vec!["-t".to_string(), "image/png".to_string()],
                PNG.to_vec()
            )]
        );
    }

    #[test]
    fn copy_history_entry_goes_through_decode() {
        let (_dir, p) = paths();
        let fake = Fake::new(|_, args, _| {
            Ok(match args.first() {
                Some(&"decode") => b"hola".to_vec(),
                _ => Vec::new(),
            })
        });
        fake.with(|t| copy(&p, "2", false, t)).unwrap();
        let calls = fake.calls.borrow();
        assert_eq!(calls[0].2, b"2\t\n");
        assert_eq!(calls[1].0, "wl-copy");
        assert!(calls[1].1.is_empty());
        assert_eq!(calls[1].2, b"hola");
    }

    #[test]
    fn copy_pinned_keeps_pin() {
        let (_dir, p) = paths();
        fs::write(p.pins.join("x.txt"), "hola").unwrap();
        let fake = Fake::new(listing(""));
        fake.with(|t| copy(&p, "x.txt", true, t)).unwrap();
        assert_eq!(fs::read(p.pins.join("x.txt")).unwrap(), b"hola");
        assert_eq!(fs::read_dir(&p.pins).unwrap().count(), 1);
    }

    #[test]
    fn copy_missing_id_reports_error() {
        let (_dir, p) = paths();
        let fake = Fake::new(listing(""));
        let err = fake.with(|t| copy(&p, "99", false, t)).unwrap_err();
        assert!(err.contains("no encontré la entrada"), "{err}");
        let err = fake.with(|t| copy(&p, "no.txt", true, t)).unwrap_err();
        assert!(err.contains("no encontré la entrada"), "{err}");
    }

    #[test]
    fn copy_without_wl_copy_says_so() {
        let (_dir, p) = paths();
        fs::write(p.pins.join("x.txt"), "hola").unwrap();
        let fake = Fake::new(|_, _, _| Err(io::Error::from(ErrorKind::NotFound)));
        let err = fake.with(|t| copy(&p, "x.txt", true, t)).unwrap_err();
        assert_eq!(err, "no está instalado wl-copy");
    }

    #[test]
    fn delete_history_and_pins() {
        let (_dir, p) = paths();
        fs::write(p.pins.join("x.txt"), "hola").unwrap();
        let fake = Fake::new(listing(""));
        fake.with(|t| delete(&p, "7", false, t)).unwrap();
        assert_eq!(fake.calls.borrow()[0].1, ["delete"]);
        assert_eq!(fake.calls.borrow()[0].2, b"7\t\n");
        fake.with(|t| delete(&p, "x.txt", true, t)).unwrap();
        assert!(!p.pins.join("x.txt").exists());
    }

    #[test]
    fn pinned_ids_cannot_leave_the_folder() {
        let (dir, p) = paths();
        let outside = dir.path().join("ajeno");
        fs::write(&outside, "no tocar").unwrap();
        let fake = Fake::new(listing(""));
        for id in ["../ajeno", outside.to_str().unwrap(), "..", ""] {
            assert!(fake.with(|t| delete(&p, id, true, t)).is_err(), "{id}");
            assert!(fake.with(|t| copy(&p, id, true, t)).is_err(), "{id}");
            assert!(fake.with(|t| pin(&p, id, true, t)).is_err(), "{id}");
        }
        assert!(outside.exists());
        assert!(fake.calls.borrow().is_empty());
    }

    #[test]
    fn full_text_of_a_long_entry_with_newlines() {
        let (_dir, p) = paths();
        let long = format!("primera línea\n{}\núltima", "x".repeat(300));
        let full = long.clone();
        let fake = Fake::new(move |_, args, _| {
            Ok(match args.first() {
                Some(&"decode") => full.clone().into_bytes(),
                _ => Vec::new(),
            })
        });
        let events = RefCell::new(Vec::new());
        let emit = |event| events.borrow_mut().push(event);
        let msg = ClipMsg::Text {
            id: "9".into(),
            pinned: false,
        };
        fake.with(|t| handle(msg, &mut View::default(), Some(&p), t, &emit));
        assert_eq!(fake.calls.borrow()[0].2, b"9\t\n");
        assert_eq!(
            *events.borrow(),
            [Event::ClipText {
                id: "9".into(),
                pinned: false,
                text: long,
                error: String::new(),
            }]
        );
    }

    #[test]
    fn full_text_is_capped_and_pins_are_read_from_their_file() {
        let (_dir, p) = paths();
        let big = "ñ".repeat(TEXT_MAX + 50);
        fs::write(p.pins.join("x.txt"), &big).unwrap();
        let fake = Fake::new(listing(""));
        let got = fake.with(|t| text(&p, "x.txt", true, t)).unwrap();
        assert_eq!(got.chars().count(), TEXT_MAX);
        assert!(fake.calls.borrow().is_empty());
    }

    #[test]
    fn full_text_of_an_image_or_a_missing_entry_is_an_error() {
        let (_dir, p) = paths();
        let png = b"\x89PNG\r\n\x1a\nresto".to_vec();
        let fake = Fake::new(move |_, _, _| Ok(png.clone()));
        assert!(fake.with(|t| text(&p, "3", false, t)).is_err());
        let events = RefCell::new(Vec::new());
        let emit = |event| events.borrow_mut().push(event);
        let msg = ClipMsg::Text {
            id: "nada.txt".into(),
            pinned: true,
        };
        fake.with(|t| handle(msg, &mut View::default(), Some(&p), t, &emit));
        let events = events.borrow();
        assert!(
            matches!(&events[..], [Event::ClipText { text, error, .. }] if text.is_empty() && !error.is_empty())
        );
    }

    #[test]
    fn a_panic_is_reported_and_does_not_escape() {
        let (_dir, p) = paths();
        let fake = Fake::new(|_, _, _| panic!("se rompió"));
        let events = RefCell::new(Vec::new());
        let emit = |event| events.borrow_mut().push(event);
        fake.with(|t| {
            guarded(&emit, || {
                let msg = ClipMsg::Watch(true);
                handle(msg, &mut View::default(), Some(&p), t, &emit);
            })
        });
        assert_eq!(
            *events.borrow(),
            [Event::error_from(
                "clip",
                "falló el portapapeles: se rompió"
            )]
        );
    }

    #[test]
    fn without_home_the_history_is_unavailable() {
        let fake = Fake::new(listing(""));
        let events = RefCell::new(Vec::new());
        let emit = |event| events.borrow_mut().push(event);
        fake.with(|t| handle(ClipMsg::Watch(true), &mut View::default(), None, t, &emit));
        assert_eq!(
            *events.borrow(),
            [Event::Clip {
                available: false,
                pins: Vec::new(),
                items: Vec::new()
            }]
        );
        assert!(fake.calls.borrow().is_empty());
    }

    #[test]
    fn long_texts_are_hidden_only_when_they_are_the_pinned_one() {
        let (_dir, p) = paths();
        let start = "a".repeat(100);
        let (pinned, other) = (format!("{start} uno"), format!("{start} dos"));
        fs::write(
            p.pins.join(format!("{}.txt", hash(pinned.as_bytes()))),
            &pinned,
        )
        .unwrap();
        let list = format!("2\t{}\n1\t{}\n", preview(&other), preview(&pinned));
        let fake = Fake::new(move |_, args, input| {
            Ok(match args.first() {
                Some(&"list") => list.clone().into_bytes(),
                _ if input == b"1\t\n" => pinned.clone().into_bytes(),
                _ => other.clone().into_bytes(),
            })
        });
        let (_, _, items) = parts(fake.with(|t| snapshot(&p, t)));
        let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["2"]);
    }

    /// Un `cliphist list` que falla con `message`.
    fn broken(message: &'static str) -> impl Fn(&str, &[&str], &[u8]) -> io::Result<Vec<u8>> {
        move |_, _, _| Err(io::Error::other(message))
    }

    #[test]
    fn a_failing_list_is_reported_and_keeps_the_thumbnails() {
        let (_dir, p) = paths();
        fs::write(p.cache.join("2.png"), PNG).unwrap();
        let fake = Fake::new(broken("timeout"));
        let events = RefCell::new(Vec::new());
        let emit = |event| events.borrow_mut().push(event);
        let mut view = View::default();
        fake.with(|t| handle(ClipMsg::Watch(true), &mut view, Some(&p), t, &emit));
        let got = events.borrow().clone();
        assert_eq!(
            got[0],
            Event::error_from("clip", "no se pudo leer el historial: timeout")
        );
        // Sin nada mostrado todavía, igual se manda algo para el panel.
        assert!(matches!(
            &got[1],
            Event::Clip {
                available: true,
                ..
            }
        ));
        assert_eq!(got.len(), 2);
        assert!(p.cache.join("2.png").exists());
        // Un cambio que no arregla nada no repite el aviso.
        fake.with(|t| refresh(&mut view, &p, t, false, &emit));
        assert_eq!(events.borrow().len(), 2);
    }

    #[test]
    fn a_failing_list_does_not_blank_what_is_shown() {
        let (_dir, p) = paths();
        let failing = std::cell::Cell::new(false);
        let fake = Fake::new(|_, _, _| {
            if failing.get() {
                Err(io::Error::other("base trabada"))
            } else {
                Ok(b"1\thola\n".to_vec())
            }
        });
        let events = RefCell::new(Vec::new());
        let emit = |event| events.borrow_mut().push(event);
        let mut view = View::default();
        fake.with(|t| handle(ClipMsg::Watch(true), &mut view, Some(&p), t, &emit));
        failing.set(true);
        fake.with(|t| refresh(&mut view, &p, t, false, &emit));
        let got = events.borrow();
        assert_eq!(got.len(), 2);
        assert!(matches!(&got[1], Event::Error { .. }));
    }

    #[test]
    fn a_failing_list_still_sends_new_pins() {
        let (_dir, p) = paths();
        let failing = std::cell::Cell::new(false);
        let fake = Fake::new(|_, _, _| {
            if failing.get() {
                Err(io::Error::other("base trabada"))
            } else {
                Ok(b"1\thola\n".to_vec())
            }
        });
        let events = RefCell::new(Vec::new());
        let emit = |event| events.borrow_mut().push(event);
        let mut view = View::default();
        fake.with(|t| handle(ClipMsg::Watch(true), &mut view, Some(&p), t, &emit));
        failing.set(true);
        fs::write(p.pins.join("x.txt"), "fijo").unwrap();
        fake.with(|t| refresh(&mut view, &p, t, false, &emit));
        let got = events.borrow();
        assert_eq!(got.len(), 3, "{got:?}");
        let (available, pins, items) = parts(got[2].clone());
        assert!(available);
        assert_eq!(pins[0].text, "fijo");
        assert_eq!(items[0].text, "hola");
    }

    #[test]
    fn a_just_pinned_entry_is_not_shown_twice_while_list_fails() {
        let (_dir, p) = paths();
        let long = "x".repeat(150);
        let other = format!("{}y", "x".repeat(120));
        let listed = format!("3\thola\n2\t{}\n1\tchau\n", preview(&long));
        let failing = std::cell::Cell::new(false);
        // La 2 se fija (y se borra); la 4 empieza igual que ella, pero es otra.
        let fake = Fake::new(|_, args, input| match args.first() {
            Some(&"list") if failing.get() => Err(io::Error::other("base trabada")),
            Some(&"list") => Ok(format!("{listed}4\t{}\n", preview(&other)).into_bytes()),
            Some(&"decode") if input == b"4\t\n" => Ok(other.clone().into_bytes()),
            _ => Err(io::Error::other("no está")),
        });
        let events = RefCell::new(Vec::new());
        let emit = |event| events.borrow_mut().push(event);
        let mut view = View::default();
        fake.with(|t| handle(ClipMsg::Watch(true), &mut view, Some(&p), t, &emit));
        failing.set(true);
        fs::write(p.pins.join(format!("{}.txt", hash(b"hola"))), "hola").unwrap();
        fs::write(p.pins.join(format!("{}.txt", hash(long.as_bytes()))), &long).unwrap();
        fake.with(|t| refresh(&mut view, &p, t, false, &emit));
        let last = events.borrow().last().unwrap().clone();
        let (_, pins, items) = parts(last);
        assert_eq!(pins.len(), 2);
        let ids: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, ["1", "4"]);
    }

    #[test]
    fn a_list_failing_after_the_thumbs_blanks_nothing() {
        let (_dir, p) = paths();
        let lists = std::cell::Cell::new(0);
        let fake = Fake::new(|_, args, _| match args.first() {
            Some(&"list") => {
                lists.set(lists.get() + 1);
                if lists.get() == 1 {
                    Ok(b"1\t[[ binary data 1 KiB png 2x2 ]]\n".to_vec())
                } else {
                    Err(io::Error::other("base trabada"))
                }
            }
            _ => Ok(PNG.to_vec()),
        });
        let events = RefCell::new(Vec::new());
        let emit = |event| events.borrow_mut().push(event);
        fake.with(|t| {
            handle(
                ClipMsg::Watch(true),
                &mut View::default(),
                Some(&p),
                t,
                &emit,
            );
        });
        assert_eq!(lists.get(), 2);
        let got = events.borrow();
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(parts(got[0].clone()).2.len(), 1);
    }

    #[test]
    fn a_history_that_does_not_exist_yet_is_just_empty() {
        let (_dir, p) = paths();
        let fake = Fake::new(broken("opening db: please store something first"));
        let events = RefCell::new(Vec::new());
        let emit = |event| events.borrow_mut().push(event);
        fake.with(|t| {
            handle(
                ClipMsg::Watch(true),
                &mut View::default(),
                Some(&p),
                t,
                &emit,
            );
        });
        assert!(matches!(events.borrow()[..], [Event::Clip { .. }]));
    }
}
