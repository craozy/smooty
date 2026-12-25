//! Fondos creados con IA: solo en la nube y solo con un proveedor que crea imágenes
//! (OpenAI o Google Gemini). Se guardan en la carpeta de fondos como
//! `ia-<fecha>-<n>.png`, del tamaño pedido.

use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ::image::imageops::FilterType;

use crate::ai::curl::{self, Http, Net};
use crate::ai::{Ai, Config, Fail, Motor, Provider, error_message, gemini, openai, scrub};
use crate::proto::Event;
use crate::sys::{cmd, date};

/// Cuántas como mucho, y los lados posibles.
const MAX_N: u32 = 4;
const SIDES: std::ops::RangeInclusive<u32> = 256..=7680;

/// Un pedido de fondos.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageReq {
    pub id: u64,
    pub prompt: String,
    pub w: u32,
    pub h: u32,
    pub n: u32,
}

/// La fecha y hora local para el nombre (`20261225-101500`); si `date` no anda, en UTC.
fn stamp() -> String {
    cmd::run("date", &["+%Y%m%d-%H%M%S"], Duration::from_secs(1))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| s.len() == 15 && s.chars().all(|c| c.is_ascii_digit() || c == '-'))
        .unwrap_or_else(|| {
            let secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let (y, m, d) = date::civil((secs / 86_400) as i64);
            let t = secs % 86_400;
            format!(
                "{y:04}{m:02}{d:02}-{:02}{:02}{:02}",
                t / 3600,
                t / 60 % 60,
                t % 60
            )
        })
}

/// Guarda cada imagen en `dir` con el tamaño `w × h` (recortando lo que sobre) como
/// `ia-<stamp>-<n>.png`, sin pisar ninguna. Primero a un temporal oculto, después se
/// renombra.
pub fn save_all(
    images: &[Vec<u8>],
    dir: &Path,
    stamp: &str,
    w: u32,
    h: u32,
) -> Result<Vec<String>, String> {
    fs::create_dir_all(dir).map_err(|e| format!("No se pudo crear la carpeta de fondos: {e}"))?;
    let mut paths = Vec::new();
    let mut n = 1;
    for bytes in images {
        let img = ::image::load_from_memory(bytes)
            .map_err(|e| format!("Lo que llegó no es una imagen: {e}"))?;
        let img = if (img.width(), img.height()) == (w, h) {
            img
        } else {
            img.resize_to_fill(w, h, FilterType::Lanczos3)
        };
        let dest = loop {
            let dest = dir.join(format!("ia-{stamp}-{n}.png"));
            n += 1;
            if !dest.exists() {
                break dest;
            }
        };
        let part = dir.join(format!(".smooty-ia-{}-{n}.part", std::process::id()));
        let saved = img
            .save_with_format(&part, ::image::ImageFormat::Png)
            .map_err(|e| e.to_string())
            .and_then(|()| fs::rename(&part, &dest).map_err(|e| e.to_string()));
        if let Err(e) = saved {
            let _ = fs::remove_file(&part);
            return Err(format!("No se pudo guardar el fondo: {e}"));
        }
        paths.push(dest.to_string_lossy().into_owned());
    }
    Ok(paths)
}

/// Por qué no llegaron las imágenes.
fn net(provider: Provider, net: Net) -> String {
    match net {
        Net::Cancelled => crate::ai::CANCELLED.into(),
        other => crate::ai::cloud_net(provider, other).msg().to_string(),
    }
}

/// El error de una respuesta que no fue 200.
fn status(provider: Provider, code: u16, body: &str, key: &str) -> String {
    let who = provider.label();
    match code {
        401 | 403 => {
            format!("La clave de {who} no es válida o no tiene permiso para crear imágenes.")
        }
        429 => format!("{who} pidió esperar (límite de uso). Probá en un rato."),
        _ => match error_message(body) {
            Some(msg) => format!("{who} no pudo crear la imagen: {}", scrub(&msg, Some(key))),
            None => format!("{who} contestó con un error ({code})."),
        },
    }
}

fn request(
    curl: &Path,
    http: &Http,
    cancel: &AtomicBool,
    provider: Provider,
    key: &str,
) -> Result<String, String> {
    match curl::fetch(curl, http, cancel) {
        Ok((200, body)) => Ok(body),
        Ok((code, body)) => Err(status(provider, code, &body, key)),
        Err(e) => Err(net(provider, e)),
    }
}

/// Pide las imágenes (PNG o lo que mande el proveedor) a `provider`.
fn fetch(
    curl: &Path,
    provider: Provider,
    key: &str,
    req: &ImageReq,
    n: u32,
    cancel: &AtomicBool,
) -> Result<Vec<Vec<u8>>, String> {
    match provider {
        Provider::OpenAi => {
            let mut http = openai::image_http(key, &req.prompt, req.w, req.h, n);
            let body = request(curl, &http, cancel, provider, key);
            http.wipe();
            openai::parse_images(&body?)
        }
        // Gemini devuelve una por pedido: van todos a la vez.
        _ => thread::scope(|s| {
            let jobs: Vec<_> = (0..n)
                .map(|_| {
                    s.spawn(|| {
                        let mut http = gemini::image_http(key, &req.prompt, req.w, req.h);
                        let body = request(curl, &http, cancel, provider, key);
                        http.wipe();
                        gemini::parse_image(&body?)
                    })
                })
                .collect();
            let mut images = Vec::new();
            let mut error = None;
            for job in jobs {
                match job.join() {
                    Ok(Ok(image)) => images.push(image),
                    Ok(Err(e)) => error = Some(e),
                    Err(_) => error = Some("Falló la creación de una imagen.".into()),
                }
            }
            match (images.is_empty(), error) {
                (true, Some(e)) => Err(e),
                (true, None) => Err("Google Gemini no devolvió ninguna imagen.".into()),
                _ => Ok(images),
            }
        }),
    }
}

/// Crea los fondos de `req` y cuenta cómo va con `ai_image`.
pub fn generate(ai: &Ai, cfg: &Config, req: &ImageReq, cancel: &AtomicBool, emit: &dyn Fn(Event)) {
    let send = |state: &str, paths: Vec<String>, error: String| {
        emit(Event::AiImage {
            id: req.id,
            state: state.into(),
            paths,
            error,
        })
    };
    match make(ai, cfg, req, cancel, &|| {
        send("generando", Vec::new(), String::new())
    }) {
        Ok(paths) => send("listo", paths, String::new()),
        Err(error) => send("error", Vec::new(), error),
    }
}

fn make(
    ai: &Ai,
    cfg: &Config,
    req: &ImageReq,
    cancel: &AtomicBool,
    started: &dyn Fn(),
) -> Result<Vec<String>, String> {
    let provider = cfg.provider;
    if cfg.motor == Motor::Local {
        return Err(
            "Elegiste el motor Local y crear fondos usa la nube: cambiá el motor a Automático o Nube en Ajustes → Inteligencia artificial."
                .into(),
        );
    }
    if !provider.images() {
        return Err(format!(
            "{} no crea imágenes: para crear fondos elegí OpenAI o Google Gemini en Ajustes → Inteligencia artificial.",
            provider.label()
        ));
    }
    if req.prompt.trim().is_empty() {
        return Err("Describí el fondo que querés.".into());
    }
    if !SIDES.contains(&req.w) || !SIDES.contains(&req.h) {
        return Err("La resolución pedida no es válida.".into());
    }
    let key = match ai.key(provider) {
        Ok(Some(key)) => key,
        Ok(None) => {
            return Err(format!(
                "Falta la clave de {}: guardala en Ajustes → Inteligencia artificial.",
                provider.label()
            ));
        }
        Err(e) => return Err(e),
    };
    let curl = ai.curl().map_err(|f: Fail| f.msg().to_string())?;
    started();
    let images = fetch(&curl, provider, &key.0, req, req.n.clamp(1, MAX_N), cancel)?;
    save_all(&images, &ai.wallpapers(), &stamp(), req.w, req.h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::testing::FakeBin;
    use std::sync::Mutex;

    fn run(bin: &FakeBin, req: &ImageReq) -> Vec<Event> {
        let events = Mutex::new(Vec::new());
        let ai = bin.ai();
        ai.set_wallpapers("~/Fondos".into());
        generate(&ai, &ai.config(), req, &AtomicBool::new(false), &|e| {
            events.lock().unwrap().push(e)
        });
        events.into_inner().unwrap()
    }

    fn req(n: u32) -> ImageReq {
        ImageReq {
            id: 9,
            prompt: "un faro al atardecer".into(),
            w: 640,
            h: 360,
            n,
        }
    }

    fn state(e: &Event) -> (String, usize, String) {
        match e {
            Event::AiImage {
                state,
                paths,
                error,
                ..
            } => (state.clone(), paths.len(), error.clone()),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn only_providers_that_make_images() {
        let bin = FakeBin::new();
        for provider in ["anthropic", "openrouter"] {
            bin.config(&format!(r#"{{"proveedor":"{provider}"}}"#));
            bin.key(provider, "sk-una-clave-larga");
            let events = run(&bin, &req(4));
            assert_eq!(events.len(), 1);
            let (state, _, error) = state(&events[0]);
            assert_eq!(state, "error");
            assert!(error.contains("OpenAI o Google Gemini"), "{error}");
        }
        assert!(bin.calls().is_empty(), "no se pidió nada");
        bin.config(r#"{"proveedor":"openai"}"#);
        let (got, _, error) = state(&run(&bin, &req(4))[0]);
        assert_eq!(got, "error");
        assert!(error.contains("Falta la clave de OpenAI"), "{error}");
        // Con el motor Local elegido no sale nada a la nube.
        bin.key("openai", "sk-una-clave-larga");
        bin.config(r#"{"motor":"local","proveedor":"openai"}"#);
        let events = run(&bin, &req(4));
        assert_eq!(events.len(), 1);
        let (got, _, error) = state(&events[0]);
        assert_eq!(got, "error");
        assert!(error.contains("motor Local"), "{error}");
        assert!(bin.calls().is_empty(), "no se pidió nada");
    }

    #[test]
    fn openai_images_are_saved_at_the_asked_size() {
        let bin = FakeBin::new();
        bin.config(r#"{"proveedor":"openai"}"#);
        bin.key("openai", "sk-proj-clave-de-prueba");
        bin.fixture("openai-image", "openai-image.json", 200);
        let events = run(&bin, &req(2));
        assert_eq!(state(&events[0]).0, "generando");
        let Event::AiImage { state, paths, .. } = &events[1] else {
            panic!("{events:?}")
        };
        assert_eq!(state, "listo");
        assert_eq!(paths.len(), 2);
        let dir = bin.home().join("Fondos");
        for (i, path) in paths.iter().enumerate() {
            let path = Path::new(path);
            assert_eq!(path.parent().unwrap(), dir);
            let name = path.file_name().unwrap().to_str().unwrap();
            assert!(
                name.starts_with("ia-") && name.ends_with(&format!("-{}.png", i + 1)),
                "{name}"
            );
            let img = ::image::open(path).unwrap();
            assert_eq!((img.width(), img.height()), (640, 360));
        }
        // Nada temporal quedó en la carpeta; la clave fue por la entrada.
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        assert!(
            bin.calls()[0]
                .iter()
                .all(|a| !a.contains("clave-de-prueba"))
        );
        assert!(bin.stdin()[0].contains("Authorization: Bearer sk-proj-clave-de-prueba"));
    }

    #[test]
    fn gemini_asks_once_per_image() {
        let bin = FakeBin::new();
        bin.config(r#"{"proveedor":"gemini"}"#);
        bin.key("gemini", "AIza-clave-de-prueba");
        bin.fixture("gemini-image", "gemini-image.json", 200);
        let events = run(&bin, &req(3));
        assert_eq!(state(&events[1]), ("listo".into(), 3, String::new()));
        assert_eq!(bin.names(), ["gemini-image"; 3]);
        // Si falla, el error es del proveedor (sin la clave).
        bin.reply(
            "gemini-image",
            r#"{"error":{"code":400,"message":"Bad AIza-clave-de-prueba"}}"#,
            400,
        );
        let (state, _, error) = state(&run(&bin, &req(1))[1]);
        assert_eq!(state, "error");
        assert!(!error.contains("AIza-clave"), "{error}");
        assert!(
            error.contains("Google Gemini no pudo crear la imagen"),
            "{error}"
        );
    }

    #[test]
    fn saving_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let png = crate::ai::b64::decode(
            serde_json::from_str::<serde_json::Value>(&crate::ai::testing::fixture_text(
                "openai-image.json",
            ))
            .unwrap()["data"][0]["b64_json"]
                .as_str()
                .unwrap(),
        )
        .unwrap();
        fs::write(dir.path().join("ia-20261225-101500-1.png"), "mía").unwrap();
        let paths = save_all(&[png], dir.path(), "20261225-101500", 64, 64).unwrap();
        assert_eq!(
            paths,
            [dir.path()
                .join("ia-20261225-101500-2.png")
                .to_str()
                .unwrap()]
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("ia-20261225-101500-1.png")).unwrap(),
            "mía"
        );
        assert!(save_all(&[b"no".to_vec()], dir.path(), "x", 64, 64).is_err());
    }

    #[test]
    fn stamp_is_a_date() {
        let s = stamp();
        assert_eq!(s.len(), 15, "{s}");
        assert_eq!(&s[8..9], "-");
    }
}
