//! Fondos de la web: busca en Wallhaven (su API pública) y baja el elegido a la carpeta
//! de fondos, todo con `curl`. Por ahora es la única fuente: las demás que pida la shell
//! se ignoran.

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

/// `--max-time` de curl al buscar y al bajar, en segundos. Una bajada puede tardar: lo que
/// la corta antes es que se trabe (`DOWNLOAD_LIMITS`).
const SEARCH_SECS: u64 = 15;
const DOWNLOAD_SECS: u64 = 600;

/// Al bajar: como mucho 64 MB, y se corta si va a menos de 10 kB/s durante 30 s.
const DOWNLOAD_LIMITS: [&str; 6] = [
    "--max-filesize",
    "67108864",
    "--speed-limit",
    "10000",
    "--speed-time",
    "30",
];

/// Margen sobre el `--max-time` antes de matar a curl.
const MARGIN: Duration = Duration::from_secs(5);

/// Un temporal más viejo que esto ya no es de ninguna bajada (duran 10 min como mucho).
const STALE: Duration = Duration::from_secs(15 * 60);

const OFFLINE: &str = "Sin conexión. Revisá el Wi-Fi y probá de nuevo.";
const SLOW: &str = "El sitio no respondió.";
const INSECURE: &str = "No se pudo hacer una conexión segura con el sitio.";
const CUT: &str = "Se cortó la conexión con el sitio.";
const NO_CURL: &str = "Falta curl para buscar y bajar fondos.";
const UNREADABLE: &str = "No se entendió la respuesta del sitio.";
const BUSY: &str = "Wallhaven pidió esperar: probá de nuevo en un minuto.";
const UNKNOWN: &str = "Fuente desconocida.";
const TOO_BIG: &str = "El fondo pesa más de 64 MB.";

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
        have: String::new(),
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

fn status(code: u16) -> String {
    format!("El sitio contestó con un error ({code}).")
}

/// Los fondos de Wallhaven para `s`, y si hay otra página.
fn search_wallhaven(s: &Search, get: &Get) -> Result<(Vec<WebItem>, bool), String> {
    match get(&wallhaven_url(&s.query, s.min_w, s.min_h, s.page))? {
        (200, body) => parse_wallhaven(&body, s.min_w, s.min_h),
        (429, _) => Err(BUSY.into()),
        (code, _) => Err(status(code)),
    }
}

/// El fondo `<source>-<id>` si ya está en `dir`, con la extensión `ext` o con cualquiera de
/// las que se guardan.
fn existing(dir: &Path, source: &str, id: &str, ext: &str) -> Option<PathBuf> {
    let stem = dir.join(format!("{source}-{id}"));
    [ext, "jpg", "png", "webp"]
        .iter()
        .map(|ext| stem.with_extension(ext))
        .find(|path| path.is_file())
}

/// Si `s` pide Wallhaven, lo busca y emite su `web_results`: con los fondos (los que ya
/// están en `dir`, con su ruta en `have`), o con el error (también si entra en pánico). Las
/// otras fuentes no se contestan.
pub fn search(s: &Search, dir: &Path, get: &Get, emit: &dyn Fn(Event)) {
    if !s.sources.iter().any(|source| source == WALLHAVEN) {
        return;
    }
    let result = panic::catch_unwind(AssertUnwindSafe(|| search_wallhaven(s, get)))
        .unwrap_or_else(|payload| Err(format!("Falló la búsqueda: {}", panic_text(&*payload))));
    let (items, more, error) = match result {
        Ok((mut items, more)) => {
            for item in &mut items {
                if let Some(path) = existing(dir, &item.source, &item.id, &item.ext) {
                    item.have = path.to_string_lossy().into_owned();
                }
            }
            (items, more, String::new())
        }
        Err(error) => (Vec::new(), false, error),
    };
    emit(Event::WebResults {
        id: s.id,
        source: WALLHAVEN.into(),
        page: s.page,
        items,
        more,
        error,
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
    if let Some(path) = existing(dir, &d.source, id, ext) {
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

/// Atiende los pedidos hasta que se suelta el `Sender`. Las búsquedas y las bajadas van
/// en hilos propios: una bajada larga no frena una búsqueda. De las búsquedas que se
/// juntan mientras se contesta una, solo importa la última.
pub fn run(home: &Path, rx: Receiver<WebMsg>, emit: Emit, get: Get, save: Save) {
    let (searches, pending) = mpsc::channel::<(Search, PathBuf)>();
    {
        let emit = emit.clone();
        thread::spawn(move || {
            while let Ok(mut next) = pending.recv() {
                while let Ok(newer) = pending.try_recv() {
                    next = newer;
                }
                let (s, dir) = next;
                search(&s, &dir, &get, &*emit);
            }
        });
    }
    let (downloads, queued) = mpsc::channel::<(Download, PathBuf)>();
    thread::spawn(move || {
        for (d, dir) in queued {
            download(&d, &dir, &save, &*emit);
        }
    });
    let mut dir = wallpapers::resolve(home, "");
    // Si un hilo ya no está, el pedido se pierde: no hay a quién dárselo.
    for msg in rx {
        match msg {
            WebMsg::Dir(chosen) => dir = wallpapers::resolve(home, &chosen),
            WebMsg::Search(s) => {
                let _ = searches.send((s, dir.clone()));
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
    } else if says(&["63"]) {
        TOO_BIG.into()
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
    let mut args = DOWNLOAD_LIMITS.to_vec();
    args.extend_from_slice(&["-o", file, "-w", "%{http_code}", url]);
    match curl(prog, DOWNLOAD_SECS, &args)?.trim() {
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
        assert_eq!(say("curl: (63) Maximum file size exceeded"), TOO_BIG);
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
                have: String::new(),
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
    fn only_https_to_the_hosts_of_the_source() {
        let yes = [
            (
                WALLHAVEN,
                "https://w.wallhaven.cc/full/k8/wallhaven-k8rgd6.jpg",
            ),
            (WALLHAVEN, "https://th.wallhaven.cc/lg/k8/k8rgd6.jpg"),
            (WALLHAVEN, "https://wallhaven.cc/api/v1/search?q="),
        ];
        for (source, url) in yes {
            assert!(allowed(source, url), "{url}");
        }
        let no = [
            (WALLHAVEN, "http://w.wallhaven.cc/full/a.jpg"),
            (WALLHAVEN, "https://wallhalla.com/a.png"),
            (WALLHAVEN, "https://w.wallhaven.cc.malo.example/a.jpg"),
            (WALLHAVEN, "https://w.wallhaven.cc@malo.example/a.jpg"),
            (WALLHAVEN, "https://w.wallhaven.cc:8443/a.jpg"),
            (WALLHAVEN, "https://w.wallhaven.cc/a b.jpg"),
            (WALLHAVEN, "file:///etc/passwd"),
            // Wallhalla ya no es una fuente.
            ("wallhalla", "https://wallhalla.com/a.png"),
            ("otra", "https://w.wallhaven.cc/a.jpg"),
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
            wanted("wallhalla", "3ll3wd", FULL, "jpg"),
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
        put(".smooty-33.part", 16 * 60); // vivo pero viejo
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

    /// Lo que contesta un `Get` de prueba.
    type Answer = fn() -> Result<(u16, String), String>;

    /// Un `Get` que contesta la búsqueda de Wallhaven con `answer`; cualquier otra
    /// dirección es un error de la prueba.
    fn getter(answer: Answer) -> Get {
        Arc::new(move |url| {
            assert!(
                url.starts_with("https://wallhaven.cc/api/v1/search?"),
                "no esperaba {url}"
            );
            answer()
        })
    }

    fn fixture() -> Result<(u16, String), String> {
        Ok((200, WALLHAVEN_JSON.to_string()))
    }

    /// Populares en las dos fuentes de antes y en una inventada: solo cuenta Wallhaven.
    fn popular(id: u64) -> Search {
        Search {
            id,
            query: String::new(),
            sources: vec!["wallhalla".into(), WALLHAVEN.into(), "otra".into()],
            min_w: 3840,
            min_h: 2160,
            page: 1,
        }
    }

    /// `(fuente, id, cantidad, más, error)` de cada resultado.
    fn results(seen: &Seen) -> Vec<(String, u64, usize, bool, String)> {
        seen.lock()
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
            .collect()
    }

    #[test]
    fn search_answers_only_for_wallhaven() {
        let (seen, emit) = recorder();
        search(&popular(7), Path::new("/nada"), &getter(fixture), &emit);
        assert_eq!(
            results(&seen),
            [("wallhaven".into(), 7, 24, true, String::new())]
        );
        // Sin Wallhaven entre las fuentes no se busca ni se contesta nada.
        let (seen, emit) = recorder();
        let none = Search {
            sources: vec!["wallhalla".into()],
            ..popular(8)
        };
        search(
            &none,
            Path::new("/nada"),
            &getter(|| panic!("no tenía que buscar")),
            &emit,
        );
        assert!(seen.lock().unwrap().is_empty());
    }

    #[test]
    fn search_marks_what_is_already_in_the_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let have = tmp.path().join("wallhaven-3ll3wd.webp");
        fs::write(&have, b"RIFF").unwrap();
        let (seen, emit) = recorder();
        search(&popular(7), tmp.path(), &getter(fixture), &emit);
        let Event::WebResults { items, .. } = &seen.lock().unwrap()[0] else {
            panic!("esperaba resultados");
        };
        assert_eq!(items[0].id, "3ll3wd");
        assert_eq!(items[0].have, have.to_str().unwrap());
        assert!(items[1..].iter().all(|i| i.have.is_empty()));
    }

    #[test]
    fn search_reports_what_went_wrong() {
        let cases: [(Answer, String); 4] = [
            (|| Err(OFFLINE.into()), OFFLINE.into()),
            (
                || Ok((200, "<html>otra cosa</html>".into())),
                UNREADABLE.into(),
            ),
            (|| Ok((503, String::new())), status(503)),
            (|| Ok((429, String::new())), BUSY.into()),
        ];
        for (answer, error) in cases {
            let (seen, emit) = recorder();
            search(&popular(1), Path::new("/nada"), &getter(answer), &emit);
            assert_eq!(results(&seen), [("wallhaven".into(), 1, 0, false, error)]);
        }
    }

    #[test]
    fn search_survives_a_panic() {
        let (seen, emit) = recorder();
        search(
            &popular(1),
            Path::new("/nada"),
            &getter(|| panic!("se rompió")),
            &emit,
        );
        let got = results(&seen);
        assert_eq!(got.len(), 1);
        assert!(got[0].4.contains("se rompió"), "{got:?}");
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
    fn worker_searches_and_downloads_into_the_chosen_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let (_, save) = saver(JPG, false);
        let calls = Arc::new(Mutex::new(0));
        let count = calls.clone();
        // La primera búsqueda entra en pánico; después contesta.
        let get: Get = Arc::new(move |_| {
            let first = {
                let mut n = count.lock().unwrap();
                *n += 1;
                *n == 1
            };
            assert!(!first, "se rompió");
            fixture()
        });
        let (tx, got) = start(tmp.path(), get, save);
        let answer = |e: Event| match e {
            Event::WebResults {
                id, items, error, ..
            } => (id, items.len(), error.is_empty()),
            other => panic!("{other:?}"),
        };
        tx.send(WebMsg::Search(popular(1))).unwrap();
        assert_eq!(answer(next(&got)), (1, 0, false));
        // Una búsqueda solo en Wallhalla no contesta nada: lo próximo es la 3.
        let only_wallhalla = Search {
            sources: vec!["wallhalla".into()],
            ..popular(2)
        };
        tx.send(WebMsg::Search(only_wallhalla)).unwrap();
        tx.send(WebMsg::Search(popular(3))).unwrap();
        assert_eq!(answer(next(&got)), (3, 24, true));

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
