//! Fondos de la web: busca en Wallhaven (su API pública) y en Wallhalla (sus páginas,
//! que no tienen API) y baja el elegido a la carpeta de fondos, todo con `curl`.
//!
//! Wallhalla no busca por texto: `/search` la manda a `/recent`. Sin texto se leen sus
//! populares (`/best`); con texto, la página de su tema (`/sunset`, `/night-sky`), que
//! sale de una tabla de palabras en castellano y en inglés. Cada página trae sus fondos en un JSON (`<script id="wh-bootstrap">`),
//! con tamaño, miniaturas y formato del original, que se baja de
//! `/api/wallpapers/uuid/<uuid>/download?w=<ancho>&h=<alto>`.

use std::fs;
use std::io::{self, ErrorKind, Read};
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, SystemTime};

use serde_json::Value;

use crate::compositor::Env;
use crate::proto::{Event, WebItem};
use crate::sys::weather::encode;
use crate::sys::{Emit, cmd, panic_text, wallpapers};

pub const WALLHAVEN: &str = "wallhaven";
pub const WALLHALLA: &str = "wallhalla";

/// De dónde son las páginas y las imágenes de Wallhalla.
const WALLHALLA_SITE: &str = "https://wallhalla.com";

/// `--max-time` de curl al buscar y al bajar, en segundos.
const SEARCH_SECS: u64 = 15;
const DOWNLOAD_SECS: u64 = 120;

/// Margen sobre el `--max-time` antes de matar a curl.
const MARGIN: Duration = Duration::from_secs(5);

/// Un temporal más viejo que esto ya no es de ninguna bajada (duran 2 min como mucho).
const STALE: Duration = Duration::from_secs(10 * 60);

/// Ancho de las miniaturas de Wallhalla, si lo tiene; si no, la más chica.
const THUMB_WIDTH: u64 = 480;

const OFFLINE: &str = "Sin conexión. Revisá el Wi-Fi y probá de nuevo.";
const SLOW: &str = "El sitio no respondió.";
const INSECURE: &str = "No se pudo hacer una conexión segura con el sitio.";
const CUT: &str = "Se cortó la conexión con el sitio.";
const NO_CURL: &str = "Falta curl para buscar y bajar fondos.";
const UNREADABLE: &str = "No se entendió la respuesta del sitio.";
const CHANGED: &str = "La página de Wallhalla cambió y no se entiende.";
const BUSY: &str = "Wallhaven pidió esperar: probá de nuevo en un minuto.";
const UNKNOWN: &str = "Fuente desconocida.";

/// Una búsqueda, como la pide la shell.
#[derive(Clone, Debug, PartialEq)]
pub struct Search {
    pub id: u64,
    pub query: String,
    pub sources: Vec<String>,
    pub min_w: u32,
    pub min_h: u32,
    pub page: u32,
}

/// Una bajada, como la pide la shell.
#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub source: String,
    pub id: String,
    pub full: String,
    pub ext: String,
}

/// Pedidos para el trabajador de los fondos de la web.
#[derive(Clone, Debug, PartialEq)]
pub enum WebMsg {
    Search(Search),
    Download(Download),
    /// La carpeta de fondos elegida (`""` es la de fábrica).
    Dir(String),
}

/// Pide una dirección: el código HTTP y el cuerpo, o el error ya explicado.
pub type Get = Arc<dyn Fn(&str) -> Result<(u16, String), String> + Send + Sync>;

/// Baja una dirección a un archivo; un error explicado si no llegó entera.
pub type Save = Arc<dyn Fn(&str, &Path) -> Result<(), String> + Send + Sync>;

/// Los hosts de los que se aceptan direcciones de `source`.
fn hosts(source: &str) -> &'static [&'static str] {
    match source {
        WALLHAVEN => &["wallhaven.cc", "w.wallhaven.cc", "th.wallhaven.cc"],
        WALLHALLA => &["wallhalla.com"],
        _ => &[],
    }
}

/// Si `url` es https y va a uno de los hosts de `source` (sin usuario ni puerto).
pub fn allowed(source: &str, url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    hosts(source).contains(&host)
}

/// `id` si sirve para un nombre de archivo: letras, números y guiones.
fn safe_id(id: &str) -> Option<&str> {
    let ok =
        (1..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    ok.then_some(id)
}

/// La extensión que se guarda para `ext`, si es de una imagen que se usa de fondo.
fn ext_of(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => Some("jpg"),
        "png" => Some("png"),
        "webp" => Some("webp"),
        _ => None,
    }
}

/// El número `key` de `v`, si entra en un `u32`.
fn dim(v: &Value, key: &str) -> Option<u32> {
    u32::try_from(v.get(key)?.as_u64()?).ok()
}

fn fits(item: &WebItem, min_w: u32, min_h: u32) -> bool {
    item.w >= min_w && item.h >= min_h
}

/// La búsqueda de Wallhaven: solo lo apto para todo público, de cualquier categoría,
/// de al menos `min_w × min_h`; sin texto, los más guardados.
pub fn wallhaven_url(query: &str, min_w: u32, min_h: u32, page: u32) -> String {
    let query = query.trim();
    let sorting = if query.is_empty() {
        "toplist"
    } else {
        "relevance"
    };
    format!(
        "https://wallhaven.cc/api/v1/search?q={}&purity=100&categories=111&atleast={min_w}x{min_h}&sorting={sorting}&page={}",
        encode(query),
        page.max(1)
    )
}

/// Un fondo de la API de Wallhaven, si es apto para todo público (aunque se pidió
/// `purity=100`, se mira de nuevo) y sus direcciones son de Wallhaven.
fn wallhaven_item(v: &Value) -> Option<WebItem> {
    if v.get("purity")?.as_str()? != "sfw" {
        return None;
    }
    let id = safe_id(v.get("id")?.as_str()?)?;
    let full = v.get("path")?.as_str()?;
    let thumb = v.get("thumbs")?.get("large")?.as_str()?;
    if !allowed(WALLHAVEN, full) || !allowed(WALLHAVEN, thumb) {
        return None;
    }
    Some(WebItem {
        source: WALLHAVEN.into(),
        id: id.into(),
        title: String::new(),
        thumb: thumb.into(),
        full: full.into(),
        w: dim(v, "dimension_x")?,
        h: dim(v, "dimension_y")?,
        ext: ext_of(full.rsplit_once('.')?.1)?.into(),
    })
}

/// Los fondos de una respuesta de la API de Wallhaven que llegan a `min_w × min_h`, y si
/// hay otra página.
pub fn parse_wallhaven(body: &str, min_w: u32, min_h: u32) -> Result<(Vec<WebItem>, bool), String> {
    let v: Value = serde_json::from_str(body).map_err(|_| UNREADABLE)?;
    let data = v.get("data").and_then(Value::as_array).ok_or(UNREADABLE)?;
    let items = data
        .iter()
        .filter_map(wallhaven_item)
        .filter(|item| fits(item, min_w, min_h))
        .collect();
    let meta = |key: &str| v.get("meta")?.get(key)?.as_u64();
    let more =
        matches!((meta("current_page"), meta("last_page")), (Some(at), Some(last)) if at < last);
    Ok((items, more))
}

/// Palabras (sin tildes, en minúsculas) que llevan a un tema de Wallhalla. Van también
/// los nombres de los temas, para que sirvan en inglés.
const TOPICS: [(&str, &str); 39] = [
    ("atardecer", "sunset"),
    ("puesta de sol", "sunset"),
    ("ocaso", "sunset"),
    ("sunset", "sunset"),
    ("naturaleza", "nature"),
    ("paisaje", "nature"),
    ("bosque", "nature"),
    ("nature", "nature"),
    ("noche", "night-sky"),
    ("cielo nocturno", "night-sky"),
    ("estrellas", "night-sky"),
    ("night sky", "night-sky"),
    ("oscuro", "dark"),
    ("negro", "dark"),
    ("dark", "dark"),
    ("espacio", "space"),
    ("galaxia", "space"),
    ("planetas", "space"),
    ("space", "space"),
    ("violeta", "purple"),
    ("morado", "purple"),
    ("lila", "purple"),
    ("purple", "purple"),
    ("neon", "neon"),
    ("minimalista", "minimalist"),
    ("minimalismo", "minimalist"),
    ("minimalist", "minimalist"),
    ("fantasia", "fantasy"),
    ("fantasy", "fantasy"),
    ("surrealista", "surreal"),
    ("surreal", "surreal"),
    ("abstracto", "abstract"),
    ("abstract", "abstract"),
    ("gato", "cats"),
    ("gatos", "cats"),
    ("cats", "cats"),
    ("blanco y negro", "black-and-white"),
    ("black and white", "black-and-white"),
    ("anime", "anime"),
];

/// `text` en minúsculas y sin tildes.
fn plain(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// El tema de Wallhalla para `query`: el de la primera palabra (o frase) de la tabla que
/// aparezca; si no hay ninguna, el texto mismo como nombre de tema, si puede serlo.
fn topic(query: &str) -> Option<String> {
    let query = plain(query);
    let words: Vec<&str> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    for at in 0..words.len() {
        let found = TOPICS
            .iter()
            .filter(|(key, _)| {
                let key: Vec<&str> = key.split(' ').collect();
                words[at..].starts_with(&key)
            })
            .max_by_key(|(key, _)| key.split(' ').count());
        if let Some((_, slug)) = found {
            return Some((*slug).to_string());
        }
    }
    let ok = query
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c.is_whitespace());
    (ok && !words.is_empty()).then(|| words.join("-"))
}

/// La página de Wallhalla para `query`: sin texto, sus populares; con texto, la del tema
/// que le corresponda (ver `topic`). `None` si no hay nada que pedir: un texto que no
/// puede ser un tema, o una página después de la primera (sus páginas traen todo de una
/// vez).
pub fn wallhalla_url(query: &str, page: u32) -> Option<String> {
    if page > 1 {
        return None;
    }
    if query.trim().is_empty() {
        return Some(format!("{WALLHALLA_SITE}/best"));
    }
    topic(query).map(|slug| format!("{WALLHALLA_SITE}/{slug}"))
}

/// El JSON que la página de Wallhalla trae para arrancar.
fn bootstrap(html: &str) -> Option<Value> {
    let rest = &html[html.find(r#"id="wh-bootstrap""#)?..];
    let rest = &rest[rest.find('>')? + 1..];
    serde_json::from_str(&rest[..rest.find("</script>")?]).ok()
}

fn wallhalla_item(v: &Value) -> Option<WebItem> {
    let id = safe_id(v.get("uuid")?.as_str()?)?;
    let (w, h) = (dim(v, "width")?, dim(v, "height")?);
    let images = v.get("images")?;
    let base = images.get("base")?.as_str()?;
    if !base.starts_with('/') || !base.ends_with('/') {
        return None;
    }
    let formats = images.get("formats")?.as_array()?;
    if !formats.iter().any(|f| f.as_str() == Some("webp")) {
        return None;
    }
    let widths: Vec<u64> = images
        .get("widths")?
        .as_array()?
        .iter()
        .filter_map(Value::as_u64)
        .collect();
    let thumb_width = widths
        .iter()
        .copied()
        .filter(|&width| width >= THUMB_WIDTH)
        .min()
        .or_else(|| widths.iter().copied().max())?;
    let thumb = format!("{WALLHALLA_SITE}{base}{thumb_width}.webp");
    if !allowed(WALLHALLA, &thumb) {
        return None;
    }
    Some(WebItem {
        source: WALLHALLA.into(),
        id: id.into(),
        title: v
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .into(),
        thumb,
        full: format!("{WALLHALLA_SITE}/api/wallpapers/uuid/{id}/download?w={w}&h={h}"),
        w,
        h,
        ext: ext_of(v.get("original")?.get("ext")?.as_str()?)?.into(),
    })
}

/// Las páginas de Wallhalla que no son de fondos y pueden salir al pedir un tema.
const NOT_LISTS: [&str; 4] = ["notFound", "about", "terms", "privacy"];

/// Los fondos de una página de Wallhalla (`popular`: la de populares; si no, la de un
/// tema) que llegan a `min_w × min_h`. Un tema que es una página conocida pero no de
/// fondos (no existe, "about"…) no trae ninguno. Cualquier otra cosa es que la página
/// cambió: la de populares que no es una lista, una que no se entiende, o con fondos de
/// los que no se entiende ninguno.
pub fn parse_wallhalla(
    html: &str,
    popular: bool,
    min_w: u32,
    min_h: u32,
) -> Result<Vec<WebItem>, String> {
    let v = bootstrap(html).ok_or(CHANGED)?;
    let route = v
        .get("route")
        .and_then(|r| r.get("name"))
        .and_then(Value::as_str)
        .ok_or(CHANGED)?;
    if route != "section" {
        return if !popular && NOT_LISTS.contains(&route) {
            Ok(Vec::new())
        } else {
            Err(CHANGED.into())
        };
    }
    let raw = v
        .get("data")
        .and_then(|d| d.get("items"))
        .and_then(Value::as_array)
        .ok_or(CHANGED)?;
    let items: Vec<WebItem> = raw.iter().filter_map(wallhalla_item).collect();
    if items.is_empty() && !raw.is_empty() {
        return Err(CHANGED.into());
    }
    Ok(items
        .into_iter()
        .filter(|i| fits(i, min_w, min_h))
        .collect())
}

fn status(code: u16) -> String {
    format!("El sitio contestó con un error ({code}).")
}

/// Los fondos de `source` para `s`, y si hay otra página.
fn search_source(source: &str, s: &Search, get: &Get) -> Result<(Vec<WebItem>, bool), String> {
    match source {
        WALLHAVEN => match get(&wallhaven_url(&s.query, s.min_w, s.min_h, s.page))? {
            (200, body) => parse_wallhaven(&body, s.min_w, s.min_h),
            (429, _) => Err(BUSY.into()),
            (code, _) => Err(status(code)),
        },
        WALLHALLA => {
            let Some(url) = wallhalla_url(&s.query, s.page) else {
                return Ok((Vec::new(), false));
            };
            // Populares tiene que estar siempre; un tema puede no existir (404) o
            // mandar a otro lado (3xx, que no se sigue).
            let popular = s.query.trim().is_empty();
            match get(&url)? {
                (200, body) => Ok((parse_wallhalla(&body, popular, s.min_w, s.min_h)?, false)),
                (300..=399 | 404, _) if popular => Err(CHANGED.into()),
                (300..=399 | 404, _) => Ok((Vec::new(), false)),
                (code, _) => Err(status(code)),
            }
        }
        _ => Err(UNKNOWN.into()),
    }
}

/// Busca `s` en cada fuente a la vez y emite un `web_results` por fuente apenas
/// contesta. Una fuente que falla (o entra en pánico) emite su error; las otras siguen.
pub fn search(s: &Search, get: &Get, emit: &(dyn Fn(Event) + Sync)) {
    thread::scope(|scope| {
        for source in &s.sources {
            scope.spawn(move || {
                let result =
                    panic::catch_unwind(AssertUnwindSafe(|| search_source(source, s, get)))
                        .unwrap_or_else(|payload| {
                            Err(format!("Falló la búsqueda: {}", panic_text(&*payload)))
                        });
                let (items, more, error) = match result {
                    Ok((items, more)) => (items, more, String::new()),
                    Err(error) => (Vec::new(), false, error),
                };
                emit(Event::WebResults {
                    id: s.id,
                    source: source.clone(),
                    page: s.page,
                    items,
                    more,
                    error,
                });
            });
        }
    });
}

/// La extensión de lo que hay en `file` según cómo empieza: PNG, JPEG o WebP; `None` si
/// no es ninguna.
fn image_ext(file: &Path) -> io::Result<Option<&'static str>> {
    let mut head = Vec::with_capacity(12);
    fs::File::open(file)?.take(12).read_to_end(&mut head)?;
    Ok(if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if head.starts_with(b"\xff\xd8\xff") {
        Some("jpg")
    } else if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else {
        None
    })
}

/// Baja `full` a `part` con `save`, se asegura de que sea una imagen y la guarda como
/// `<stem>.<extensión según su contenido>`, que devuelve.
fn fetch_into(full: &str, part: &Path, stem: &Path, save: &Save) -> Result<PathBuf, String> {
    save(full, part)?;
    let ext = image_ext(part)
        .map_err(|e| format!("No se pudo leer lo que se bajó: {e}"))?
        .ok_or("Lo que se bajó no es una imagen.")?;
    let dest = stem.with_extension(ext);
    fs::rename(part, &dest).map_err(|e| format!("No se pudo guardar el fondo: {e}"))?;
    Ok(dest)
}

/// Borra de `dir` los temporales que dejaron bajadas cortadas: los
/// `.smooty-<pid>.part` cuyo núcleo ya no está (`alive`) o de hace más de 10 minutos.
pub fn sweep(dir: &Path, now: SystemTime, alive: &dyn Fn(u32) -> bool) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name
            .to_str()
            .and_then(|n| n.strip_prefix(".smooty-"))
            .and_then(|n| n.strip_suffix(".part"))
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > STALE));
        if old || !alive(pid) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Si el proceso `pid` sigue corriendo.
fn alive(pid: u32) -> bool {
    Path::new("/proc").join(pid.to_string()).exists()
}

/// Baja el fondo `d` a `dir` como `<fuente>-<id>.<ext>` (la extensión sale de lo que
/// llegó): primero a un temporal oculto (`.smooty-<pid>.part`, que la lista de fondos no
/// ve) y al final lo renombra. Si ya está, avisa que está listo sin bajarlo. Un error no
/// deja nada en la carpeta.
pub fn download(d: &Download, dir: &Path, save: &Save, emit: &dyn Fn(Event)) {
    let send = |state: &str, progress: f64, path: &str, msg: &str| {
        emit(Event::WebDownload {
            source: d.source.clone(),
            id: d.id.clone(),
            state: state.into(),
            progress,
            path: path.into(),
            msg: msg.into(),
        });
    };
    let fail = |msg: &str| send("error", 0.0, "", msg);
    if hosts(&d.source).is_empty() {
        return fail(UNKNOWN);
    }
    let Some(id) = safe_id(&d.id) else {
        return fail("El fondo no tiene un nombre válido.");
    };
    let Some(ext) = ext_of(&d.ext) else {
        return fail("El fondo no es una imagen que se pueda usar.");
    };
    if !allowed(&d.source, &d.full) {
        return fail("La dirección del fondo no es de su sitio.");
    }
    // Se guarda con la extensión de lo que llegó, que puede no ser la anunciada: ya
    // está si existe con cualquiera, empezando por la anunciada.
    let stem = dir.join(format!("{}-{id}", d.source));
    let have = [ext, "jpg", "png", "webp"]
        .iter()
        .map(|ext| stem.with_extension(ext))
        .find(|path| path.is_file());
    if let Some(path) = have {
        return send("listo", 1.0, &path.to_string_lossy(), "");
    }
    if let Err(e) = fs::create_dir_all(dir) {
        return fail(&format!("No se pudo crear la carpeta de fondos: {e}"));
    }
    sweep(dir, SystemTime::now(), &alive);
    send("bajando", 0.0, "", "");
    let part = dir.join(format!(".smooty-{}.part", std::process::id()));
    let result = panic::catch_unwind(AssertUnwindSafe(|| fetch_into(&d.full, &part, &stem, save)))
        .unwrap_or_else(|payload| Err(format!("Falló la bajada: {}", panic_text(&*payload))));
    match result {
        Ok(dest) => send("listo", 1.0, &dest.to_string_lossy(), ""),
        Err(msg) => {
            let _ = fs::remove_file(&part);
            fail(&msg);
        }
    }
}

/// Un hilo que busca en una sola fuente: de las búsquedas que se juntan mientras
/// contesta una, solo atiende la última.
fn lane(get: Get, emit: Emit) -> mpsc::Sender<Search> {
    let (tx, pending) = mpsc::channel::<Search>();
    thread::spawn(move || {
        while let Ok(mut s) = pending.recv() {
            while let Ok(newer) = pending.try_recv() {
                s = newer;
            }
            search(&s, &get, &*emit);
        }
    });
    tx
}

/// Atiende los pedidos hasta que se suelta el `Sender`. Cada fuente busca en su hilo y
/// las bajadas van en otro: una fuente lenta no demora a la otra, ni una bajada larga a
/// una búsqueda.
pub fn run(home: &Path, rx: Receiver<WebMsg>, emit: Emit, get: Get, save: Save) {
    let lanes = [WALLHAVEN, WALLHALLA].map(|source| (source, lane(get.clone(), emit.clone())));
    let (downloads, queued) = mpsc::channel::<(Download, PathBuf)>();
    {
        let emit = emit.clone();
        thread::spawn(move || {
            for (d, dir) in queued {
                download(&d, &dir, &save, &*emit);
            }
        });
    }
    let mut dir = wallpapers::resolve(home, "");
    // Si un hilo ya no está, el pedido se pierde: no hay a quién dárselo.
    for msg in rx {
        match msg {
            WebMsg::Dir(chosen) => dir = wallpapers::resolve(home, &chosen),
            WebMsg::Search(s) => {
                for source in &s.sources {
                    let one = Search {
                        sources: vec![source.clone()],
                        ..s.clone()
                    };
                    match lanes.iter().find(|(name, _)| name == source) {
                        Some((_, tx)) => {
                            let _ = tx.send(one);
                        }
                        // Una fuente desconocida contesta su error enseguida.
                        None => search(&one, &get, &*emit),
                    }
                }
            }
            WebMsg::Download(d) => {
                let _ = downloads.send((d, dir.clone()));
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
    } else if says(&["18", "52", "56"]) {
        CUT.into()
    } else {
        format!("No se pudo conectar: {text}")
    }
}

/// curl sin leer `~/.curlrc` (`-q` tiene que ir primero: ahí podría haber un `location`
/// que siga redirecciones a otro host, o algo que cambie la salida), solo por https, sin
/// seguir redirecciones, sin interpretar corchetes en la dirección y con tiempo máximo.
fn curl(prog: &Path, secs: u64, args: &[&str]) -> Result<String, String> {
    let max = secs.to_string();
    let mut all = vec![
        "-q",
        "-sS",
        "-g",
        "--proto",
        "=https",
        "--connect-timeout",
        "5",
        "--max-time",
        &max,
    ];
    all.extend_from_slice(args);
    cmd::run(prog, &all, Duration::from_secs(secs) + MARGIN).map_err(explain)
}

fn curl_get(prog: &Path, url: &str) -> Result<(u16, String), String> {
    let out = curl(prog, SEARCH_SECS, &["-w", "\n%{http_code}", url])?;
    let (body, code) = out.rsplit_once('\n').ok_or(UNREADABLE)?;
    let code = code.trim().parse().map_err(|_| UNREADABLE)?;
    Ok((code, body.to_string()))
}

fn curl_save(prog: &Path, url: &str, file: &Path) -> Result<(), String> {
    let file = file
        .to_str()
        .ok_or("La carpeta de fondos tiene un nombre que curl no acepta.")?;
    match curl(
        prog,
        DOWNLOAD_SECS,
        &["-o", file, "-w", "%{http_code}", url],
    )?
    .trim()
    {
        "200" => Ok(()),
        code => Err(format!("El sitio contestó con un error ({code}).")),
    }
}

/// El trabajador de verdad: busca y baja con el curl del `PATH` de `env`.
pub fn worker(env: Env, rx: Receiver<WebMsg>, emit: Emit) {
    let home = PathBuf::from(env.get("HOME").map_or("", String::as_str));
    let path = env.get("PATH").cloned();
    let find = move || cmd::which("curl", path.as_deref()).ok_or_else(|| NO_CURL.to_string());
    let get: Get = {
        let find = find.clone();
        Arc::new(move |url| curl_get(&find()?, url))
    };
    let save: Save = Arc::new(move |url, file| curl_save(&find()?, url, file));
    run(&home, rx, emit, get, save);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::Mutex;
    use std::sync::mpsc::{self, Sender};
    use std::thread;
    use std::time::{Duration, SystemTime};

    const WALLHAVEN_JSON: &str = include_str!("../../tests/fixtures/webwall/wallhaven-sunset.json");
    const WALLHALLA_BEST: &str = include_str!("../../tests/fixtures/webwall/wallhalla-best.html");
    const WALLHALLA_SUNSET: &str =
        include_str!("../../tests/fixtures/webwall/wallhalla-sunset.html");
    const WALLHALLA_404: &str = include_str!("../../tests/fixtures/webwall/wallhalla-404.html");

    /// El comienzo de un PNG y de un JPEG: lo que se baja tiene que ser una imagen.
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
    const JPG: &[u8] = b"\xff\xd8\xff\xe0\0\x10JFIF\0";

    #[test]
    fn curl_errors_in_words() {
        let say = |text: &str| explain(io::Error::other(text.to_string()));
        assert_eq!(
            say("curl: (6) Could not resolve host: wallhalla.com"),
            OFFLINE
        );
        assert_eq!(say("curl: (28) Operation timed out"), SLOW);
        assert_eq!(explain(io::Error::new(ErrorKind::TimedOut, "tardó")), SLOW);
        assert_eq!(explain(io::Error::new(ErrorKind::NotFound, "no")), NO_CURL);
        for code in ["35", "60"] {
            assert_eq!(say(&format!("curl: ({code}) SSL")), INSECURE, "{code}");
        }
        for code in ["18", "52", "56"] {
            assert_eq!(say(&format!("curl: ({code}) cortado")), CUT, "{code}");
        }
        // "(5)" no es "(56)".
        assert_ne!(say("curl: (56) Recv failure"), OFFLINE);
    }

    #[test]
    fn wallhaven_url_is_exact() {
        assert_eq!(
            wallhaven_url("", 3840, 2160, 1),
            "https://wallhaven.cc/api/v1/search?q=&purity=100&categories=111&atleast=3840x2160&sorting=toplist&page=1"
        );
        assert_eq!(
            wallhaven_url("  cielo rojo ", 2560, 1440, 3),
            "https://wallhaven.cc/api/v1/search?q=cielo%20rojo&purity=100&categories=111&atleast=2560x1440&sorting=relevance&page=3"
        );
        assert!(wallhaven_url("a&purity=111", 1, 1, 1).contains("q=a%26purity%3D111&purity=100"));
    }

    #[test]
    fn wallhaven_parses_the_api() {
        let (items, more) = parse_wallhaven(WALLHAVEN_JSON, 3840, 2160).unwrap();
        assert!(more);
        assert_eq!(items.len(), 24);
        assert_eq!(
            items[0],
            WebItem {
                source: "wallhaven".into(),
                id: "3ll3wd".into(),
                title: String::new(),
                thumb: "https://th.wallhaven.cc/lg/3l/3ll3wd.jpg".into(),
                full: "https://w.wallhaven.cc/full/3l/wallhaven-3ll3wd.jpg".into(),
                w: 3840,
                h: 2160,
                ext: "jpg".into(),
            }
        );
        assert!(items.iter().any(|i| i.ext == "png"), "{items:?}");
        // Lo que no llega a la resolución pedida queda afuera.
        let (big, _) = parse_wallhaven(WALLHAVEN_JSON, 5000, 3000).unwrap();
        assert_eq!(
            big.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
            ["zym9ej", "3lwre3", "5gd6e7", "2y7ee6"]
        );
        // En la última página no hay más.
        let last = r#"{"data":[],"meta":{"current_page":4,"last_page":4}}"#;
        assert_eq!(parse_wallhaven(last, 1, 1).unwrap(), (vec![], false));
        for bad in ["", "<html>", r#"{"error":"x"}"#] {
            assert!(parse_wallhaven(bad, 1, 1).is_err(), "{bad}");
        }
    }

    #[test]
    fn wallhaven_drops_items_from_other_hosts_or_not_for_everyone() {
        let body = r#"{"data":[
            {"purity":"sfw","id":"a1","path":"http://w.wallhaven.cc/full/a1.jpg","thumbs":{"large":"https://th.wallhaven.cc/a1.jpg"},"dimension_x":3840,"dimension_y":2160},
            {"purity":"sfw","id":"b2","path":"https://malo.example/b2.jpg","thumbs":{"large":"https://th.wallhaven.cc/b2.jpg"},"dimension_x":3840,"dimension_y":2160},
            {"purity":"sfw","id":"c3","path":"https://w.wallhaven.cc/full/c3.jpg","thumbs":{"large":"https://th.wallhaven.cc.malo.example/c3.jpg"},"dimension_x":3840,"dimension_y":2160},
            {"purity":"sfw","id":"../d4","path":"https://w.wallhaven.cc/full/d4.jpg","thumbs":{"large":"https://th.wallhaven.cc/d4.jpg"},"dimension_x":3840,"dimension_y":2160},
            {"purity":"sfw","id":"e5","path":"https://w.wallhaven.cc/full/e5.gif","thumbs":{"large":"https://th.wallhaven.cc/e5.jpg"},"dimension_x":3840,"dimension_y":2160},
            {"purity":"sketchy","id":"g7","path":"https://w.wallhaven.cc/full/g7.jpg","thumbs":{"large":"https://th.wallhaven.cc/g7.jpg"},"dimension_x":3840,"dimension_y":2160},
            {"id":"h8","path":"https://w.wallhaven.cc/full/h8.jpg","thumbs":{"large":"https://th.wallhaven.cc/h8.jpg"},"dimension_x":3840,"dimension_y":2160},
            {"purity":"sfw","id":"f6","path":"https://w.wallhaven.cc/full/f6.jpeg","thumbs":{"large":"https://th.wallhaven.cc/f6.jpg"},"dimension_x":3840,"dimension_y":2160}
        ],"meta":{"current_page":1,"last_page":1}}"#;
        let (items, _) = parse_wallhaven(body, 1, 1).unwrap();
        assert_eq!(items.len(), 1, "{items:?}");
        assert_eq!((items[0].id.as_str(), items[0].ext.as_str()), ("f6", "jpg"));
    }

    #[test]
    fn wallhalla_url_goes_to_best_or_a_topic() {
        let at = |query: &str| wallhalla_url(query, 1);
        assert_eq!(at("").as_deref(), Some("https://wallhalla.com/best"));
        assert_eq!(
            at(" Sunset ").as_deref(),
            Some("https://wallhalla.com/sunset")
        );
        assert_eq!(
            at("night  sky").as_deref(),
            Some("https://wallhalla.com/night-sky")
        );
        // Un tema que no está en la tabla igual se prueba: si no existe, da 404.
        assert_eq!(
            at("flowers").as_deref(),
            Some("https://wallhalla.com/flowers")
        );
        // Lo que no puede ser un tema de Wallhalla no se pide; tampoco una segunda página.
        for query in ["a/b", "../x", "a?b", "日本"] {
            assert_eq!(at(query), None, "{query}");
        }
        assert_eq!(wallhalla_url("", 2), None);
        assert_eq!(wallhalla_url("atardecer", 2), None);
    }

    #[test]
    fn spanish_words_go_to_their_topic() {
        let cases = [
            ("Atardecer en la montaña", "sunset"),
            ("puesta de sol", "sunset"),
            ("ocaso", "sunset"),
            ("naturaleza", "nature"),
            ("Paisaje nevado", "nature"),
            ("bosque", "nature"),
            ("noche", "night-sky"),
            ("cielo nocturno", "night-sky"),
            ("estrellas fugaces", "night-sky"),
            ("oscuro", "dark"),
            ("negro", "dark"),
            ("espacio", "space"),
            ("galaxia", "space"),
            ("planetas", "space"),
            ("violeta", "purple"),
            ("morado", "purple"),
            ("lila", "purple"),
            ("neón", "neon"),
            ("minimalista", "minimalist"),
            ("minimalismo", "minimalist"),
            ("fantasía", "fantasy"),
            ("surrealista", "surreal"),
            ("abstracto", "abstract"),
            ("gato", "cats"),
            ("gatos negros", "cats"),
            ("blanco y negro", "black-and-white"),
            ("ANIME", "anime"),
            // La primera palabra que coincide manda; las frases antes que sus palabras.
            ("un bosque de noche", "nature"),
            ("foto en blanco y negro de noche", "black-and-white"),
            // Los nombres en inglés también, aunque vengan con otras palabras.
            ("red sunset beach", "sunset"),
            ("black and white", "black-and-white"),
        ];
        for (query, slug) in cases {
            assert_eq!(
                wallhalla_url(query, 1),
                Some(format!("https://wallhalla.com/{slug}")),
                "{query}"
            );
        }
    }

    #[test]
    fn wallhalla_parses_its_pages() {
        let best = parse_wallhalla(WALLHALLA_BEST, true, 2560, 1440).unwrap();
        assert_eq!(best.len(), 20);
        assert_eq!(
            best[0],
            WebItem {
                source: "wallhalla".into(),
                id: "e14f54fc-b992-412c-8642-37c4f7c78719".into(),
                title: "Newsprint Peek".into(),
                thumb: "https://wallhalla.com/storage/wallpapers/variants/e14f54fc-b992-412c-8642-37c4f7c78719/1/480.webp".into(),
                full: "https://wallhalla.com/api/wallpapers/uuid/e14f54fc-b992-412c-8642-37c4f7c78719/download?w=5120&h=2880".into(),
                w: 5120,
                h: 2880,
                ext: "png".into(),
            }
        );
        // En 4K quedan las que llegan.
        let best_4k = parse_wallhalla(WALLHALLA_BEST, true, 3840, 2160).unwrap();
        assert_eq!(best_4k.len(), 17);
        assert!(best_4k.iter().all(|i| i.w >= 3840 && i.h >= 2160));
        let sunset = parse_wallhalla(WALLHALLA_SUNSET, false, 3840, 2160).unwrap();
        assert_eq!(sunset.len(), 7);
        assert_eq!(sunset[0].id, "d4cae39c-47b7-4e55-96af-a7a847883262");
        assert_eq!(sunset[0].title, "Ember Ascension");
        // Un tema que no existe: nada, sin error. En populares, la página cambió.
        assert_eq!(parse_wallhalla(WALLHALLA_404, false, 1, 1).unwrap(), vec![]);
        assert_eq!(
            parse_wallhalla(WALLHALLA_404, true, 1, 1),
            Err(CHANGED.into())
        );
    }

    #[test]
    fn wallhalla_that_changed_is_an_error() {
        let page = |json: &str| {
            format!(
                "<html><script id=\"wh-bootstrap\" type=\"application/json\">{json}</script></html>"
            )
        };
        for html in [
            String::new(),
            "<html><body>Mantenimiento</body></html>".to_string(),
            page("{no es json"),
            page(r#"{"route":{"name":"section"},"data":{}}"#),
            // Hay fondos pero ninguno se entiende: cambió la forma.
            page(r#"{"route":{"name":"section"},"data":{"items":[{"id":1,"w":3840}]}}"#),
        ] {
            for popular in [true, false] {
                assert!(parse_wallhalla(&html, popular, 1, 1).is_err(), "{html}");
            }
        }
        // Una sección vacía no es un error.
        let empty = page(r#"{"route":{"name":"section"},"data":{"items":[]}}"#);
        assert_eq!(parse_wallhalla(&empty, true, 1, 1).unwrap(), vec![]);
        // Un tema puede ser una página conocida que no es de fondos: nada, sin error.
        for route in ["notFound", "about", "terms", "privacy"] {
            let html = page(&format!(r#"{{"route":{{"name":"{route}"}}}}"#));
            assert_eq!(
                parse_wallhalla(&html, false, 1, 1).unwrap(),
                vec![],
                "{route}"
            );
            assert!(parse_wallhalla(&html, true, 1, 1).is_err(), "{route}");
        }
        // Cualquier otra página es que algo cambió.
        for route in ["home", "wallpaper", "sectionPage", "maintenance"] {
            let html = page(&format!(
                r#"{{"route":{{"name":"{route}"}},"data":{{"items":[]}}}}"#
            ));
            for popular in [true, false] {
                assert_eq!(
                    parse_wallhalla(&html, popular, 1, 1),
                    Err(CHANGED.into()),
                    "{route} {popular}"
                );
            }
        }
    }

    #[test]
    fn wallhalla_answers_by_status() {
        let topic = Search {
            query: "atardecer".into(),
            sources: vec![WALLHALLA.into()],
            ..popular(1)
        };
        let best = Search {
            sources: vec![WALLHALLA.into()],
            ..popular(1)
        };
        let answer = |s: &Search, code: u16| {
            let get: Get = Arc::new(move |_| Ok((code, String::new())));
            search_source(WALLHALLA, s, &get)
        };
        for code in [301, 302, 404] {
            assert_eq!(answer(&topic, code), Ok((vec![], false)), "{code}");
            assert_eq!(answer(&best, code), Err(CHANGED.into()), "{code}");
        }
        for s in [&topic, &best] {
            assert_eq!(answer(s, 503), Err(status(503)));
        }
    }

    #[test]
    fn wallhalla_drops_items_from_other_hosts() {
        let item = |base: &str| {
            format!(
                r#"{{"uuid":"a-1","title":"x","width":3840,"height":2160,"images":{{"base":"{base}","widths":[480],"formats":["webp"]}},"original":{{"ext":"png"}}}}"#
            )
        };
        let html = format!(
            "<script id=\"wh-bootstrap\" type=\"application/json\">{{\"route\":{{\"name\":\"section\"}},\"data\":{{\"items\":[{},{}]}}}}</script>",
            item("@malo.example/"),
            item("/storage/a/")
        );
        let items = parse_wallhalla(&html, false, 1, 1).unwrap();
        assert_eq!(items.len(), 1, "{items:?}");
        assert_eq!(items[0].thumb, "https://wallhalla.com/storage/a/480.webp");
    }

    #[test]
    fn only_https_to_the_hosts_of_the_source() {
        let yes = [
            (
                WALLHAVEN,
                "https://w.wallhaven.cc/full/k8/wallhaven-k8rgd6.jpg",
            ),
            (WALLHAVEN, "https://th.wallhaven.cc/lg/k8/k8rgd6.jpg"),
            (
                WALLHALLA,
                "https://wallhalla.com/api/wallpapers/uuid/a/download?w=1&h=1",
            ),
        ];
        for (source, url) in yes {
            assert!(allowed(source, url), "{url}");
        }
        let no = [
            (WALLHAVEN, "http://w.wallhaven.cc/full/a.jpg"),
            (WALLHAVEN, "https://wallhalla.com/a.png"),
            (WALLHALLA, "https://w.wallhaven.cc/a.jpg"),
            (WALLHALLA, "https://wallhalla.com.malo.example/a.png"),
            (WALLHALLA, "https://wallhalla.com@malo.example/a.png"),
            (WALLHALLA, "https://wallhalla.com:8443/a.png"),
            (WALLHALLA, "https://wallhalla.com/a b.png"),
            (WALLHALLA, "file:///etc/passwd"),
            ("otra", "https://wallhalla.com/a.png"),
        ];
        for (source, url) in no {
            assert!(!allowed(source, url), "{source} {url}");
        }
    }

    /// Lo que se emitió, en orden.
    type Seen = Arc<Mutex<Vec<Event>>>;

    fn recorder() -> (Seen, impl Fn(Event) + Sync) {
        let seen = Seen::default();
        let sink = seen.clone();
        (seen, move |e| sink.lock().unwrap().push(e))
    }

    fn wanted(source: &str, id: &str, full: &str, ext: &str) -> Download {
        Download {
            source: source.into(),
            id: id.into(),
            full: full.into(),
            ext: ext.into(),
        }
    }

    const FULL: &str = "https://w.wallhaven.cc/full/3l/wallhaven-3ll3wd.jpg";

    /// Las bajadas que se le pidieron.
    type Calls = Arc<Mutex<Vec<String>>>;

    /// Un `Save` que anota el pedido y escribe `data` en el archivo; con `fail`, lo deja
    /// a medias y falla.
    fn saver(data: &'static [u8], fail: bool) -> (Calls, Save) {
        let calls = Calls::default();
        let log = calls.clone();
        let save: Save = Arc::new(move |url, file| {
            log.lock().unwrap().push(url.to_string());
            fs::write(file, data).unwrap();
            if fail {
                Err("se cortó".into())
            } else {
                Ok(())
            }
        });
        (calls, save)
    }

    fn states(seen: &Seen) -> Vec<(String, f64, String, String)> {
        seen.lock()
            .unwrap()
            .iter()
            .map(|e| match e {
                Event::WebDownload {
                    state,
                    progress,
                    path,
                    msg,
                    source,
                    id,
                } => {
                    assert_eq!((source.as_str(), id.as_str()), ("wallhaven", "3ll3wd"));
                    (state.clone(), *progress, path.clone(), msg.clone())
                }
                other => panic!("esperaba una bajada, llegó {other:?}"),
            })
            .collect()
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn download_writes_a_temp_and_renames_it() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("fondos");
        let (calls, save) = saver(JPG, false);
        let (seen, emit) = recorder();
        download(
            &wanted(WALLHAVEN, "3ll3wd", FULL, "jpg"),
            &dir,
            &save,
            &emit,
        );
        let path = dir.join("wallhaven-3ll3wd.jpg");
        assert_eq!(
            states(&seen),
            [
                ("bajando".into(), 0.0, String::new(), String::new()),
                (
                    "listo".into(),
                    1.0,
                    path.to_str().unwrap().into(),
                    String::new()
                )
            ]
        );
        assert_eq!(*calls.lock().unwrap(), [FULL]);
        assert_eq!(fs::read(&path).unwrap(), JPG);
        assert_eq!(names(&dir), ["wallhaven-3ll3wd.jpg"]);

        // Ya está: listo enseguida, sin bajar de nuevo.
        seen.lock().unwrap().clear();
        download(
            &wanted(WALLHAVEN, "3ll3wd", FULL, "jpg"),
            &dir,
            &save,
            &emit,
        );
        assert_eq!(
            states(&seen),
            [(
                "listo".into(),
                1.0,
                path.to_str().unwrap().into(),
                String::new()
            )]
        );
        assert_eq!(calls.lock().unwrap().len(), 1);
    }

    #[test]
    fn download_names_the_file_by_what_it_is() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        // Wallhaven dijo jpg, pero llegó un PNG: se guarda como PNG.
        let (calls, save) = saver(PNG, false);
        let (seen, emit) = recorder();
        download(&wanted(WALLHAVEN, "3ll3wd", FULL, "jpg"), dir, &save, &emit);
        let path = dir.join("wallhaven-3ll3wd.png");
        assert_eq!(states(&seen)[1].2, path.to_str().unwrap());
        assert_eq!(names(dir), ["wallhaven-3ll3wd.png"]);
        // Y se lo encuentra aunque se lo vuelva a pedir como jpg.
        seen.lock().unwrap().clear();
        download(&wanted(WALLHAVEN, "3ll3wd", FULL, "jpg"), dir, &save, &emit);
        assert_eq!(
            states(&seen),
            [(
                "listo".into(),
                1.0,
                path.to_str().unwrap().into(),
                String::new()
            )]
        );
        assert_eq!(calls.lock().unwrap().len(), 1);
        // Un WebP también se reconoce.
        let (_, save) = saver(b"RIFF\x10\0\0\0WEBPVP8 ", false);
        let (_, emit) = recorder();
        download(&wanted(WALLHAVEN, "4ab", FULL, "jpg"), dir, &save, &emit);
        assert!(dir.join("wallhaven-4ab.webp").is_file());
    }

    #[test]
    fn download_that_fails_leaves_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        for (data, fail) in [(PNG, true), (&b"<html>no</html>"[..], false)] {
            let (_, save) = saver(data, fail);
            let (seen, emit) = recorder();
            download(&wanted(WALLHAVEN, "3ll3wd", FULL, "jpg"), dir, &save, &emit);
            let got = states(&seen);
            assert_eq!(got.len(), 2, "{got:?}");
            assert_eq!(got[1].0, "error");
            assert!(!got[1].3.is_empty(), "{got:?}");
            assert_eq!(names(dir), Vec::<String>::new());
        }
        // Un pánico al bajar tampoco deja nada.
        let save: Save = Arc::new(|_, file| {
            fs::write(file, PNG).unwrap();
            panic!("se rompió")
        });
        let (seen, emit) = recorder();
        download(&wanted(WALLHAVEN, "3ll3wd", FULL, "jpg"), dir, &save, &emit);
        assert_eq!(states(&seen)[1].0, "error");
        assert_eq!(names(dir), Vec::<String>::new());
    }

    #[test]
    fn download_rejects_what_is_not_from_the_source() {
        let tmp = tempfile::tempdir().unwrap();
        let (calls, save) = saver(PNG, false);
        let bad = [
            wanted(
                WALLHAVEN,
                "3ll3wd",
                "http://w.wallhaven.cc/full/3l/a.jpg",
                "jpg",
            ),
            wanted(WALLHAVEN, "3ll3wd", "https://malo.example/a.jpg", "jpg"),
            wanted(WALLHALLA, "3ll3wd", FULL, "jpg"),
            wanted(WALLHAVEN, "../3ll3wd", FULL, "jpg"),
            wanted(WALLHAVEN, "3ll3wd", FULL, "exe"),
            wanted("otra", "3ll3wd", FULL, "jpg"),
        ];
        for d in bad {
            let (seen, emit) = recorder();
            download(&d, tmp.path(), &save, &emit);
            let seen = seen.lock().unwrap();
            assert!(
                matches!(&seen[..], [Event::WebDownload { state, msg, .. }] if state == "error" && !msg.is_empty()),
                "{d:?} {seen:?}"
            );
        }
        assert!(calls.lock().unwrap().is_empty());
        assert_eq!(names(tmp.path()), Vec::<String>::new());
    }

    #[test]
    fn sweep_removes_orphan_temps() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let now = SystemTime::now();
        let put = |name: &str, age: u64| {
            let file = fs::File::create(dir.join(name)).unwrap();
            file.set_modified(now - Duration::from_secs(age)).unwrap();
        };
        put(".smooty-11.part", 0); // su núcleo ya no está
        put(".smooty-22.part", 0); // vivo y reciente: se está bajando
        put(".smooty-33.part", 11 * 60); // vivo pero viejo
        put(".smooty-x.part", 3600); // no es de Smooty
        put("wallhaven-a.jpg", 3600);
        put(".smooty-11.jpg", 3600);
        sweep(dir, now, &|pid| pid != 11);
        assert_eq!(
            names(dir),
            [
                ".smooty-11.jpg",
                ".smooty-22.part",
                ".smooty-x.part",
                "wallhaven-a.jpg"
            ]
        );
    }

    #[test]
    fn download_sweeps_orphans_of_dead_cores() {
        let tmp = tempfile::tempdir().unwrap();
        // Un pid que no puede existir.
        fs::write(tmp.path().join(".smooty-4294967295.part"), PNG).unwrap();
        let (_, save) = saver(JPG, false);
        let (_, emit) = recorder();
        download(
            &wanted(WALLHAVEN, "3ll3wd", FULL, "jpg"),
            tmp.path(),
            &save,
            &emit,
        );
        assert_eq!(names(tmp.path()), ["wallhaven-3ll3wd.jpg"]);
    }

    #[test]
    fn the_wallpaper_list_ignores_temps() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join(".smooty-123.part"), PNG).unwrap();
        fs::write(tmp.path().join("a.png"), PNG).unwrap();
        assert_eq!(
            crate::sys::wallpapers::list(tmp.path()),
            [tmp.path().join("a.png").to_str().unwrap()]
        );
    }

    /// Un `Get` que contesta Wallhaven con la fixture y Wallhalla con `wallhalla`.
    fn getter(wallhalla: fn() -> Result<(u16, String), String>) -> Get {
        Arc::new(move |url| {
            if url.starts_with("https://wallhaven.cc/api/v1/search?") {
                Ok((200, WALLHAVEN_JSON.to_string()))
            } else if url == "https://wallhalla.com/best" {
                wallhalla()
            } else {
                panic!("no esperaba {url}")
            }
        })
    }

    fn popular(id: u64) -> Search {
        Search {
            id,
            query: String::new(),
            sources: vec![WALLHAVEN.into(), WALLHALLA.into()],
            min_w: 3840,
            min_h: 2160,
            page: 1,
        }
    }

    /// `(fuente, id, cantidad, más, error)` de cada resultado, por fuente.
    fn results(seen: &Seen) -> Vec<(String, u64, usize, bool, String)> {
        let mut out: Vec<_> = seen
            .lock()
            .unwrap()
            .iter()
            .map(|e| match e {
                Event::WebResults {
                    id,
                    source,
                    page,
                    items,
                    more,
                    error,
                } => {
                    assert_eq!(*page, 1);
                    (source.clone(), *id, items.len(), *more, error.clone())
                }
                other => panic!("esperaba resultados, llegó {other:?}"),
            })
            .collect();
        out.sort();
        out
    }

    #[test]
    fn search_emits_one_result_per_source_even_if_one_fails() {
        let (seen, emit) = recorder();
        let get = getter(|| Err("Sin conexión. Revisá el Wi-Fi y probá de nuevo.".into()));
        search(&popular(7), &get, &emit);
        assert_eq!(
            results(&seen),
            [
                (
                    "wallhalla".into(),
                    7,
                    0,
                    false,
                    "Sin conexión. Revisá el Wi-Fi y probá de nuevo.".into()
                ),
                ("wallhaven".into(), 7, 24, true, String::new()),
            ]
        );

        // Una página que no se entiende y un código de error también son errores de la fuente.
        for answer in [
            || Ok((200, "<html>otra cosa</html>".to_string())),
            || Ok((503, String::new())),
        ] {
            let (seen, emit) = recorder();
            search(&popular(8), &getter(answer), &emit);
            let got = results(&seen);
            assert!(!got[0].4.is_empty(), "{got:?}");
            assert_eq!(got[1].2, 24);
        }

        let (seen, emit) = recorder();
        search(
            &popular(9),
            &getter(|| Ok((200, WALLHALLA_BEST.to_string()))),
            &emit,
        );
        assert_eq!(
            results(&seen)[0],
            ("wallhalla".into(), 9, 17, false, String::new())
        );
    }

    #[test]
    fn search_survives_a_panic_in_a_source() {
        let (seen, emit) = recorder();
        let get = getter(|| panic!("se rompió"));
        search(&popular(1), &get, &emit);
        let got = results(&seen);
        assert!(got[0].4.contains("se rompió"), "{got:?}");
        assert_eq!(got[1], ("wallhaven".into(), 1, 24, true, String::new()));
    }

    #[test]
    fn search_reports_unknown_sources_and_skips_what_wallhalla_cannot_answer() {
        let (seen, emit) = recorder();
        let get: Get = Arc::new(|url| panic!("no esperaba {url}"));
        let s = Search {
            id: 2,
            query: "日本の夕日".into(),
            sources: vec!["otra".into(), WALLHALLA.into()],
            min_w: 1,
            min_h: 1,
            page: 1,
        };
        search(&s, &get, &emit);
        let got = results(&seen);
        assert!(got[0].0 == "otra" && !got[0].4.is_empty(), "{got:?}");
        assert_eq!(got[1], ("wallhalla".into(), 2, 0, false, String::new()));
    }

    /// El trabajador en su hilo, con `home` como HOME, y los eventos que emite.
    fn start(home: &Path, get: Get, save: Save) -> (Sender<WebMsg>, mpsc::Receiver<Event>) {
        let (tx, rx) = mpsc::channel();
        let (events, got) = mpsc::channel();
        let events = Mutex::new(events);
        let emit: Emit = Arc::new(move |e| {
            let _ = events.lock().unwrap().send(e);
        });
        let home = home.to_path_buf();
        thread::spawn(move || run(&home, rx, emit, get, save));
        (tx, got)
    }

    fn next(got: &mpsc::Receiver<Event>) -> Event {
        got.recv_timeout(Duration::from_secs(5))
            .expect("el trabajador no emitió nada")
    }

    #[test]
    fn a_slow_source_does_not_hold_back_the_other() {
        let tmp = tempfile::tempdir().unwrap();
        let (_, save) = saver(PNG, false);
        let (open, gate) = mpsc::channel::<()>();
        let gate = Mutex::new(gate);
        // Wallhalla espera a que se la deje contestar.
        let get: Get = Arc::new(move |url| {
            if url.starts_with("https://wallhalla.com/") {
                gate.lock().unwrap().recv().unwrap();
                return Ok((200, WALLHALLA_BEST.to_string()));
            }
            Ok((200, WALLHAVEN_JSON.to_string()))
        });
        let (tx, got) = start(tmp.path(), get, save);
        let who = |e: Event| match e {
            Event::WebResults { id, source, .. } => (source, id),
            other => panic!("{other:?}"),
        };
        tx.send(WebMsg::Search(popular(1))).unwrap();
        assert_eq!(who(next(&got)), ("wallhaven".into(), 1));
        tx.send(WebMsg::Search(popular(2))).unwrap();
        // La segunda búsqueda de Wallhaven no espera a la primera de Wallhalla.
        assert_eq!(who(next(&got)), ("wallhaven".into(), 2));
        open.send(()).unwrap();
        assert_eq!(who(next(&got)), ("wallhalla".into(), 1));
        open.send(()).unwrap();
        assert_eq!(who(next(&got)), ("wallhalla".into(), 2));
    }

    #[test]
    fn worker_searches_and_downloads_into_the_chosen_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let (_, save) = saver(JPG, false);
        let calls = Arc::new(Mutex::new(0));
        let count = calls.clone();
        // La primera vez Wallhalla entra en pánico; después contesta.
        let get: Get = Arc::new(move |url| {
            if url.starts_with("https://wallhalla.com/") {
                let first = {
                    let mut n = count.lock().unwrap();
                    *n += 1;
                    *n == 1
                };
                assert!(!first, "se rompió");
                return Ok((200, WALLHALLA_BEST.to_string()));
            }
            Ok((200, WALLHAVEN_JSON.to_string()))
        });
        let (tx, got) = start(tmp.path(), get, save);
        for id in [1, 2] {
            tx.send(WebMsg::Search(popular(id))).unwrap();
            let mut seen: Vec<(String, usize, bool)> = (0..2)
                .map(|_| match next(&got) {
                    Event::WebResults {
                        id: got_id,
                        source,
                        items,
                        error,
                        ..
                    } => {
                        assert_eq!(got_id, id);
                        (source, items.len(), error.is_empty())
                    }
                    other => panic!("{other:?}"),
                })
                .collect();
            seen.sort();
            let wallhalla = if id == 1 { (0, false) } else { (17, true) };
            assert_eq!(
                seen,
                [
                    ("wallhalla".into(), wallhalla.0, wallhalla.1),
                    ("wallhaven".into(), 24, true)
                ]
            );
        }

        tx.send(WebMsg::Dir("~/mios".into())).unwrap();
        tx.send(WebMsg::Download(wanted(WALLHAVEN, "3ll3wd", FULL, "jpg")))
            .unwrap();
        assert!(matches!(next(&got), Event::WebDownload { state, .. } if state == "bajando"));
        let path = tmp.path().join("mios/wallhaven-3ll3wd.jpg");
        assert!(
            matches!(next(&got), Event::WebDownload { state, path: p, .. } if state == "listo" && p == path.to_str().unwrap())
        );
        assert!(path.is_file());
    }
}
