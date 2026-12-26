//! Inteligencia artificial: un motor local (Ollama, en `127.0.0.1:11434`) y uno en la
//! nube (Anthropic, OpenAI, Google Gemini u OpenRouter, con la clave en el llavero). Todo
//! sale por `curl`, con la clave por su entrada y nunca en los argumentos. Además: crear
//! fondos con IA y el dictado (`pw-record` + `whisper-cli`), siempre local.

use std::collections::HashMap;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::compositor::Env;
use crate::proto::{AiMessage, Event, Secret};
use crate::sys::{Emit, cmd, wallpapers};

pub mod anthropic;
pub mod curl;
pub mod dictate;
pub mod gemini;
pub mod image;
pub mod keys;
pub mod ollama;
pub mod openai;
pub mod openrouter;
pub mod route;

/// Los modelos de fábrica, todos acá.
pub mod models {
    /// Ollama: chico, anda en casi cualquier PC.
    pub const LOCAL: &str = "llama3.2:3b";
    pub const ANTHROPIC: &str = "claude-sonnet-5-6";
    pub const OPENAI: &str = "gpt-6.2-sol";
    pub const GEMINI: &str = "gemini-4-neon";
    pub const OPENROUTER: &str = "anthropic/claude-sonnet-5.6";
    /// Los que crean imágenes.
    pub const OPENAI_IMAGE: &str = "gpt-image-2.6-flare";
    pub const GEMINI_IMAGE: &str = "gemini-nano-banana-3";
    /// El modelo de whisper.cpp para el dictado.
    pub const WHISPER: &str = "base";
}

/// Segundos de un pedido de texto y de uno de imágenes (`--max-time` de curl).
pub const TEXT_SECS: u64 = 120;
pub const IMAGE_SECS: u64 = 180;

/// Lo más largo que se le pide al modelo que conteste, en tokens (Anthropic lo exige).
const MAX_TOKENS: u32 = 4096;

/// El lado más largo de una imagen que se adjunta: más no mejora lo que ve el modelo y el
/// pedido no entra en lo que curl acepta por su entrada.
const IMAGE_SIDE: u32 = 1568;

/// Cada cuánto se mira si cambió la configuración de IA.
const CONFIG_POLL: Duration = Duration::from_secs(2);

pub const CANCELLED: &str = "Cancelado.";

/// Lo que se agrega a las instrucciones cuando se pide JSON.
const JSON_HINT: &str = "Respondé solo con un objeto JSON válido, sin texto antes ni después.";

/// Un proveedor de la nube.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Anthropic,
    OpenAi,
    Gemini,
    OpenRouter,
}

impl Provider {
    pub const ALL: [Provider; 4] = [
        Provider::Anthropic,
        Provider::OpenAi,
        Provider::Gemini,
        Provider::OpenRouter,
    ];

    pub fn parse(id: &str) -> Option<Provider> {
        Provider::ALL.into_iter().find(|p| p.id() == id)
    }

    /// Como lo nombra el protocolo y el llavero.
    pub fn id(self) -> &'static str {
        match self {
            Provider::Anthropic => "anthropic",
            Provider::OpenAi => "openai",
            Provider::Gemini => "gemini",
            Provider::OpenRouter => "openrouter",
        }
    }

    /// Como se le muestra a la persona.
    pub fn label(self) -> &'static str {
        match self {
            Provider::Anthropic => "Anthropic",
            Provider::OpenAi => "OpenAI",
            Provider::Gemini => "Google Gemini",
            Provider::OpenRouter => "OpenRouter",
        }
    }

    /// El único host al que se le habla.
    pub fn host(self) -> &'static str {
        match self {
            Provider::Anthropic => "api.anthropic.com",
            Provider::OpenAi => "api.openai.com",
            Provider::Gemini => "generativelanguage.googleapis.com",
            Provider::OpenRouter => "openrouter.ai",
        }
    }

    /// El modelo de fábrica.
    pub fn model(self) -> &'static str {
        match self {
            Provider::Anthropic => models::ANTHROPIC,
            Provider::OpenAi => models::OPENAI,
            Provider::Gemini => models::GEMINI,
            Provider::OpenRouter => models::OPENROUTER,
        }
    }

    /// Si crea imágenes.
    pub fn images(self) -> bool {
        matches!(self, Provider::OpenAi | Provider::Gemini)
    }

    /// El pedido de chat con `model`, `key` y `prompt`.
    fn chat(self, model: &str, key: &str, prompt: &Prompt) -> curl::Http {
        match self {
            Provider::Anthropic => anthropic::http(model, key, prompt),
            Provider::OpenAi => openai::http(model, key, prompt),
            Provider::Gemini => gemini::http(model, key, prompt),
            Provider::OpenRouter => openrouter::http(model, key, prompt),
        }
    }

    /// Lo que trae una línea de su respuesta en partes.
    fn piece(self, line: &str) -> Piece {
        match self {
            Provider::Anthropic => anthropic::piece(line),
            Provider::OpenAi | Provider::OpenRouter => openai::piece(line, self.label()),
            Provider::Gemini => gemini::piece(line),
        }
    }
}

/// Lo que trae una línea de una respuesta en partes.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Text(String),
    Error(String),
    Skip,
}

/// El dato de una línea de SSE (`data: …`), si es una.
pub(crate) fn sse_data(line: &str) -> Option<&str> {
    let data = line.strip_prefix("data:")?;
    Some(data.strip_prefix(' ').unwrap_or(data))
}

/// Un motor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Local,
    Nube,
}

impl Engine {
    pub fn parse(name: &str) -> Option<Engine> {
        match name {
            "local" => Some(Engine::Local),
            "nube" => Some(Engine::Nube),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Engine::Local => "local",
            Engine::Nube => "nube",
        }
    }

    pub fn other(self) -> Engine {
        match self {
            Engine::Local => Engine::Nube,
            Engine::Nube => Engine::Local,
        }
    }
}

/// Sin motor que conteste.
pub const NO_ENGINE: &str = "ninguno";

/// El motor elegido en Ajustes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motor {
    Auto,
    Local,
    Nube,
}

/// Para qué es un pedido: decide a qué motor va.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Chat,
    Clip,
    Avisos,
    Captura,
    Paleta,
    Cmd,
}

impl Task {
    pub fn parse(name: &str) -> Option<Task> {
        Some(match name {
            "chat" => Task::Chat,
            "clip" => Task::Clip,
            "avisos" => Task::Avisos,
            "captura" => Task::Captura,
            "paleta" => Task::Paleta,
            "cmd" => Task::Cmd,
            _ => return None,
        })
    }
}

/// La configuración de IA (`ia` en `config.json`; sin claves).
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub motor: Motor,
    pub local_model: String,
    pub provider: Provider,
    /// El elegido; vacío, el de fábrica del proveedor.
    pub cloud_model: String,
    pub priv_captura: bool,
    pub priv_clip: bool,
    pub priv_avisos: bool,
    pub whisper: String,
    /// La ayuda en la terminal (`funciones.terminal`).
    pub terminal: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            motor: Motor::Auto,
            local_model: models::LOCAL.into(),
            provider: Provider::Anthropic,
            cloud_model: String::new(),
            priv_captura: true,
            priv_clip: true,
            priv_avisos: true,
            whisper: models::WHISPER.into(),
            terminal: true,
        }
    }
}

/// Si `v` está prendido: `1`, `true` o cualquier número que no sea 0.
fn on(v: Option<&Value>, default: bool) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0.0),
        _ => default,
    }
}

impl Config {
    /// La de un `config.json` ya leído; lo que falta o no se entiende queda de fábrica.
    pub fn from_json(config: &Value) -> Config {
        let mut cfg = Config::default();
        let Some(ia) = config.get("ia") else {
            return cfg;
        };
        let text = |key: &str| ia.get(key).and_then(Value::as_str).map(str::trim);
        cfg.motor = match text("motor") {
            Some("local") => Motor::Local,
            Some("nube") => Motor::Nube,
            _ => Motor::Auto,
        };
        if let Some(model) = text("modeloLocal").filter(|m| !m.is_empty()) {
            cfg.local_model = model.into();
        }
        if let Some(provider) = text("proveedor").and_then(Provider::parse) {
            cfg.provider = provider;
        }
        cfg.cloud_model = text("modeloNube").unwrap_or_default().into();
        cfg.priv_captura = on(ia.get("privCaptura"), true);
        cfg.priv_clip = on(ia.get("privClip"), true);
        cfg.priv_avisos = on(ia.get("privAvisos"), true);
        if let Some(model) = text("whisper").filter(|m| !m.is_empty()) {
            cfg.whisper = model.into();
        }
        cfg.terminal = on(ia.get("funciones").and_then(|f| f.get("terminal")), true);
        cfg
    }

    /// La de `~/.config/smooty/config.json`; sin archivo, la de fábrica.
    pub fn load(home: &Path) -> Config {
        fs::read_to_string(home.join(".config/smooty/config.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .map(|v| Config::from_json(&v))
            .unwrap_or_default()
    }

    /// El modelo de la nube que se usa.
    pub fn cloud_model(&self) -> &str {
        if self.cloud_model.is_empty() {
            self.provider.model()
        } else {
            &self.cloud_model
        }
    }
}

/// Si `model` sirve como nombre de modelo (va en el cuerpo y, en Gemini, en la dirección).
pub(crate) fn safe_model(model: &str) -> bool {
    (1..=128).contains(&model.len())
        && model
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._:-/".contains(c))
        && !model.contains("..")
}

/// Base64 estándar, con relleno.
pub mod b64 {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    pub fn encode(bytes: &[u8]) -> String {
        let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for chunk in bytes.chunks(3) {
            let n = chunk
                .iter()
                .enumerate()
                .fold(0u32, |n, (i, &b)| n | (u32::from(b) << (16 - 8 * i)));
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    /// Los bytes de `text` (sin espacios ni saltos de línea en el medio importa: se
    /// saltean); `None` si tiene otra cosa.
    pub fn decode(text: &str) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(text.len() / 4 * 3);
        let mut n = 0u32;
        let mut bits = 0;
        for c in text.bytes() {
            let v = match c {
                b'A'..=b'Z' => c - b'A',
                b'a'..=b'z' => c - b'a' + 26,
                b'0'..=b'9' => c - b'0' + 52,
                b'+' | b'-' => 62,
                b'/' | b'_' => 63,
                b'=' => break,
                b' ' | b'\n' | b'\r' | b'\t' => continue,
                _ => return None,
            };
            n = (n << 6) | u32::from(v);
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((n >> bits) as u8);
                n &= (1 << bits) - 1;
            }
        }
        Some(out)
    }
}

/// Quién habla en un turno.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

/// Un turno de la conversación, con la imagen ya en PNG y base64.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub role: Role,
    pub text: String,
    pub image: Option<String>,
}

/// Lo que se le manda a un motor.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Prompt {
    pub system: String,
    pub turns: Vec<Turn>,
    pub json: bool,
}

/// Lee la imagen `path`, la achica si tiene un lado de más de 1568 px y la devuelve como
/// PNG en base64.
pub fn load_image(path: &str) -> Result<String, String> {
    let fail = |e: &dyn std::fmt::Display| format!("No se pudo leer la imagen adjunta: {e}");
    let mut img = ::image::open(path).map_err(|e| fail(&e))?;
    if img.width().max(img.height()) > IMAGE_SIDE {
        img = img.resize(
            IMAGE_SIDE,
            IMAGE_SIDE,
            ::image::imageops::FilterType::Triangle,
        );
    }
    let mut png = Cursor::new(Vec::new());
    img.write_to(&mut png, ::image::ImageFormat::Png)
        .map_err(|e| fail(&e))?;
    Ok(b64::encode(png.get_ref()))
}

impl Prompt {
    /// El pedido a partir de los mensajes de la shell (con sus imágenes leídas).
    pub fn new(system: &str, messages: &[AiMessage], json: bool) -> Result<Prompt, String> {
        let turns = messages
            .iter()
            .map(|m| {
                let role = if m.role == "assistant" {
                    Role::Assistant
                } else {
                    Role::User
                };
                let image = match m.image.trim() {
                    "" => None,
                    path => Some(load_image(path)?),
                };
                Ok(Turn {
                    role,
                    text: m.text.clone(),
                    image,
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(Prompt {
            system: system.trim().into(),
            turns,
            json,
        })
    }

    /// Un pedido de un solo mensaje de texto.
    pub fn text(system: &str, text: &str) -> Prompt {
        Prompt {
            system: system.into(),
            turns: vec![Turn {
                role: Role::User,
                text: text.into(),
                image: None,
            }],
            json: false,
        }
    }

    /// Las instrucciones, con el pedido de JSON si hace falta.
    pub fn instructions(&self) -> String {
        match (self.json, self.system.is_empty()) {
            (false, _) => self.system.clone(),
            (true, true) => JSON_HINT.into(),
            (true, false) => format!("{}\n\n{JSON_HINT}", self.system),
        }
    }

    /// Cuántos caracteres de texto lleva.
    pub fn chars(&self) -> usize {
        self.turns.iter().map(|t| t.text.chars().count()).sum()
    }

    /// El texto del último mensaje de la persona.
    pub fn last_user(&self) -> &str {
        self.turns
            .iter()
            .rev()
            .find(|t| t.role == Role::User)
            .map_or("", |t| t.text.as_str())
    }

    pub fn has_image(&self) -> bool {
        self.turns.iter().any(|t| t.image.is_some())
    }
}

/// Por qué un motor no contestó.
#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    /// No está (sin Ollama, sin clave, sin conexión): contesta el otro.
    Unavailable(String),
    /// Contestó con un error.
    Failed(String),
    Cancelled,
}

impl Fail {
    pub fn msg(&self) -> &str {
        match self {
            Fail::Unavailable(msg) | Fail::Failed(msg) => msg,
            Fail::Cancelled => CANCELLED,
        }
    }
}

/// Saca `secret` de `text`, por si un error la repite.
pub(crate) fn scrub(text: &str, secret: Option<&str>) -> String {
    match secret {
        Some(secret) if secret.len() >= 4 => text.replace(secret, "••••"),
        _ => text.to_string(),
    }
}

/// El mensaje de error de un cuerpo JSON de error: `error.message`, `error` (texto) o
/// `message`.
pub(crate) fn error_message(body: &str) -> Option<String> {
    let v: Value = serde_json::from_str(body.trim()).ok()?;
    let v = if v.is_array() { v.get(0)?.clone() } else { v };
    let msg = match v.get("error") {
        Some(Value::String(s)) => s.clone(),
        Some(e) => e.get("message")?.as_str()?.to_string(),
        None => v.get("message")?.as_str()?.to_string(),
    };
    let msg = msg.trim();
    (!msg.is_empty()).then(|| msg.chars().take(300).collect())
}

/// El error de una respuesta HTTP que no fue 200 de `provider`.
fn http_error(provider: Provider, model: &str, code: u16, body: &str, key: &str) -> Fail {
    let who = provider.label();
    let detail = error_message(body).map(|m| scrub(&m, Some(key)));
    Fail::Failed(match code {
        401 | 403 => format!(
            "La clave de {who} no es válida o no tiene permiso. Revisala en Ajustes → Inteligencia artificial."
        ),
        404 => format!("{who} no tiene el modelo «{model}»."),
        429 => format!("{who} pidió esperar (límite de uso). Probá en un rato."),
        500.. => format!("{who} no está respondiendo ({code})."),
        _ => match detail {
            Some(detail) => format!("{who} contestó con un error ({code}): {detail}"),
            None => format!("{who} contestó con un error ({code})."),
        },
    })
}

/// Lo que se guarda de un cuerpo para leer su error.
const BODY_KEEP: usize = 64 * 1024;

/// Corre `http` y pasa cada pedazo de texto (según `piece`) a `on_delta`. Devuelve el texto
/// completo, o por qué no contestó. Los errores de curl los explica `net`; los de HTTP,
/// `status`.
fn run_stream(
    curl: &Path,
    http: &curl::Http,
    cancel: &AtomicBool,
    piece: &dyn Fn(&str) -> Piece,
    net: &dyn Fn(curl::Net) -> Fail,
    status: &dyn Fn(u16, &str) -> Fail,
    on_delta: &mut dyn FnMut(&str),
) -> Result<String, Fail> {
    let mut text = String::new();
    let mut body = String::new();
    let mut error = None;
    let code = curl::stream(curl, http, cancel, &mut |line| {
        if body.len() < BODY_KEEP {
            body.push_str(line);
            body.push('\n');
        }
        match piece(line) {
            Piece::Text(t) if !t.is_empty() => {
                text.push_str(&t);
                on_delta(&t);
            }
            Piece::Error(e) => error = Some(e),
            _ => {}
        }
    })
    .map_err(net)?;
    if code != 200 {
        return Err(status(code, &body));
    }
    match error {
        Some(e) => Err(Fail::Failed(e)),
        None => Ok(text),
    }
}

/// Lo que sabe el núcleo para hablar con los motores.
pub struct Ai {
    pub home: PathBuf,
    path: Option<String>,
    /// La carpeta privada de la sesión (`XDG_RUNTIME_DIR`), donde va el audio del dictado.
    runtime: Option<PathBuf>,
    /// La carpeta de fondos elegida (`""` es la de fábrica).
    wall_dir: Mutex<String>,
}

impl Ai {
    pub fn from_env(env: &Env) -> Ai {
        let runtime = env
            .get("XDG_RUNTIME_DIR")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from);
        Ai {
            home: PathBuf::from(env.get("HOME").map_or("", String::as_str)),
            path: env.get("PATH").cloned(),
            runtime,
            wall_dir: Mutex::new(String::new()),
        }
    }

    pub fn which(&self, prog: &str) -> Option<PathBuf> {
        cmd::which(prog, self.path.as_deref())
    }

    pub fn config(&self) -> Config {
        Config::load(&self.home)
    }

    /// La carpeta donde se guardan los fondos creados.
    pub fn wallpapers(&self) -> PathBuf {
        let chosen = self.wall_dir.lock().unwrap_or_else(|e| e.into_inner());
        wallpapers::resolve(&self.home, &chosen)
    }

    fn set_wallpapers(&self, dir: String) {
        *self.wall_dir.lock().unwrap_or_else(|e| e.into_inner()) = dir;
    }

    fn curl(&self) -> Result<PathBuf, Fail> {
        self.which("curl")
            .ok_or_else(|| Fail::Unavailable("Falta curl.".into()))
    }

    /// La clave guardada de `provider`.
    pub fn key(&self, provider: Provider) -> Result<Option<Secret>, String> {
        keys::lookup(self, provider)
    }

    /// Le pregunta a la nube.
    fn ask_cloud(
        &self,
        cfg: &Config,
        prompt: &Prompt,
        cancel: &AtomicBool,
        on_delta: &mut dyn FnMut(&str),
    ) -> Result<String, Fail> {
        let provider = cfg.provider;
        let who = provider.label();
        let key = match self.key(provider) {
            Ok(Some(key)) => key,
            Ok(None) => {
                return Err(Fail::Unavailable(format!(
                    "Falta la clave de {who}: guardala en Ajustes → Inteligencia artificial."
                )));
            }
            Err(e) => return Err(Fail::Unavailable(e)),
        };
        let model = cfg.cloud_model();
        if !safe_model(model) {
            return Err(Fail::Failed(format!("El modelo «{model}» no es válido.")));
        }
        let curl = self.curl()?;
        let mut http = provider.chat(model, &key.0, prompt);
        let result = run_stream(
            &curl,
            &http,
            cancel,
            &|line| provider.piece(line),
            &|net| cloud_net(provider, net),
            &|code, body| http_error(provider, model, code, body, &key.0),
            on_delta,
        );
        http.wipe();
        result.map_err(|fail| match fail {
            Fail::Failed(msg) => Fail::Failed(scrub(&msg, Some(&key.0))),
            other => other,
        })
    }

    /// Le pregunta a `engine`.
    pub fn ask_engine(
        &self,
        cfg: &Config,
        engine: Engine,
        prompt: &Prompt,
        cancel: &AtomicBool,
        on_delta: &mut dyn FnMut(&str),
    ) -> Result<String, Fail> {
        match engine {
            Engine::Local => ollama::chat(self, &cfg.local_model, prompt, cancel, on_delta),
            Engine::Nube => self.ask_cloud(cfg, prompt, cancel, on_delta),
        }
    }

    /// Le pregunta al motor que toque para `task` y, si no está, al otro (salvo las tareas
    /// privadas, que solo van al local).
    pub fn ask(
        &self,
        cfg: &Config,
        task: Task,
        prompt: &Prompt,
        cancel: &AtomicBool,
        on_delta: &mut dyn FnMut(&str),
    ) -> Answer {
        let private = route::private(task, cfg);
        let mut reasons = Vec::new();
        for engine in route::order(task, cfg, prompt) {
            if let Some(reason) = not_local(cfg, engine) {
                reasons.push(reason);
                continue;
            }
            let mut got = String::new();
            let result = self.ask_engine(cfg, engine, prompt, cancel, &mut |t| {
                got.push_str(t);
                on_delta(t);
            });
            let answer = |text: String, error: &str| Answer {
                engine: engine.name(),
                text,
                error: error.into(),
            };
            match result {
                Ok(text) => return answer(finish(text, prompt.json), ""),
                Err(Fail::Cancelled) => return answer(got, CANCELLED),
                // Ya contestó algo: no se repite con el otro.
                Err(fail) if !got.is_empty() => return answer(got, fail.msg()),
                Err(fail) => reasons.push(fail.msg().to_string()),
            }
        }
        Answer {
            engine: NO_ENGINE,
            text: String::new(),
            error: no_engine(private, cfg.motor, &reasons),
        }
    }

    /// Prueba `engine` con un pedido corto.
    pub fn test(&self, cfg: &Config, engine: Engine) -> Event {
        let start = Instant::now();
        let prompt = Prompt::text("", "Respondé solo: ok");
        let result = match not_local(cfg, engine) {
            Some(reason) => Err(Fail::Unavailable(reason)),
            None => self.ask_engine(cfg, engine, &prompt, &AtomicBool::new(false), &mut |_| {}),
        };
        Event::AiTest {
            engine: engine.name().into(),
            ok: result.is_ok(),
            ms: start.elapsed().as_millis() as u64,
            error: result
                .err()
                .map(|f| f.msg().to_string())
                .unwrap_or_default(),
        }
    }

    /// Cómo están los motores, y la clave del proveedor elegido.
    pub fn status(&self, cfg: &Config) -> [Event; 2] {
        let (ollama, models) = ollama::status(self);
        let provider = cfg.provider;
        // Sin desbloquear el llavero: si está bloqueado, sin los últimos 4.
        let (cloud, saved, last4, error) = match keys::saved(self, provider) {
            Ok(Some(last4)) => ("ok", true, last4, String::new()),
            Ok(None) => ("sin_clave", false, String::new(), String::new()),
            Err(e) => ("error", false, String::new(), e),
        };
        [
            Event::AiStatus {
                ollama: ollama.into(),
                models,
                cloud: cloud.into(),
                provider: provider.id().into(),
                images: provider.images() && cloud == "ok" && cfg.motor != Motor::Local,
            },
            Event::AiKey {
                provider: provider.id().into(),
                saved,
                last4,
                error,
            },
        ]
    }
}

/// Si `engine` es el local pero su modelo corre en la nube de Ollama, por qué no se usa: nunca
/// es el motor local, así el chip «Local» siempre dice la verdad.
fn not_local(cfg: &Config, engine: Engine) -> Option<String> {
    (engine == Engine::Local && ollama::is_cloud_model(&cfg.local_model)).then(|| {
        format!(
            "El modelo local «{}» corre en la nube de Ollama: elegí uno bajado a esta PC (por ejemplo «ollama pull {}») en Ajustes → Inteligencia artificial.",
            cfg.local_model,
            models::LOCAL
        )
    })
}

/// Los errores de curl hablando con la nube.
fn cloud_net(provider: Provider, net: curl::Net) -> Fail {
    let who = provider.label();
    match net {
        curl::Net::Cancelled => Fail::Cancelled,
        curl::Net::NoCurl => Fail::Unavailable("Falta curl.".into()),
        curl::Net::TimedOut => Fail::Unavailable(format!("{who} no respondió a tiempo.")),
        curl::Net::Curl(6 | 7, _) => Fail::Unavailable(format!(
            "Sin conexión con {who}: revisá el Wi-Fi y probá de nuevo."
        )),
        curl::Net::Curl(35 | 60, _) => {
            Fail::Unavailable(format!("No se pudo hacer una conexión segura con {who}."))
        }
        curl::Net::Curl(28, _) => Fail::Unavailable(format!("{who} no respondió a tiempo.")),
        curl::Net::Curl(18 | 52 | 56, _) => {
            Fail::Unavailable(format!("Se cortó la conexión con {who}."))
        }
        curl::Net::Curl(_, msg) | curl::Net::Bad(msg) => {
            Fail::Unavailable(format!("No se pudo hablar con {who}: {msg}"))
        }
    }
}

/// El texto final: con JSON, sin las marcas de código alrededor.
fn finish(text: String, json: bool) -> String {
    if !json {
        return text;
    }
    let trimmed = text.trim();
    match (trimmed.find('{'), trimmed.rfind('}')) {
        (Some(start), Some(end)) if start < end => trimmed[start..=end].to_string(),
        _ => trimmed.to_string(),
    }
}

/// Dónde se cambia el motor o la privacidad.
const SETTINGS: &str = "Ajustes → Inteligencia artificial";

/// "Sin motor", con lo que le pasó a cada uno (que ya dice cómo arreglarlo) y, si el motor
/// lo eligió la persona, cómo cambiarlo.
fn no_engine(private: bool, motor: Motor, reasons: &[String]) -> String {
    let (head, tail) = match (private, motor) {
        (true, _) => (
            "Sin motor: esta función es privada y usa solo la IA local.".to_string(),
            format!(" Para usar la nube, apagá su privacidad en {SETTINGS}."),
        ),
        (false, Motor::Local) => (
            "Sin motor: elegiste el motor Local.".to_string(),
            format!(" O cambiá el motor a Automático o Nube en {SETTINGS}."),
        ),
        (false, Motor::Nube) => (
            "Sin motor: elegiste el motor Nube.".to_string(),
            format!(" O cambiá el motor a Automático o Local en {SETTINGS}."),
        ),
        (false, Motor::Auto) => ("Sin motor.".to_string(), String::new()),
    };
    let mut msg = head;
    for reason in reasons {
        msg.push(' ');
        msg.push_str(reason);
    }
    msg.push_str(&tail);
    msg
}

/// Lo que contestó un pedido.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub engine: &'static str,
    pub text: String,
    pub error: String,
}

/// Las instrucciones para la ayuda en la terminal.
fn cmd_system(shell: &str) -> String {
    format!(
        "Sos la ayuda de la terminal de Linux (Arch Linux, shell {shell}). Respondé SOLO con \
         un comando de una línea que haga lo que se pide, sin explicaciones ni marcas de \
         código. Si no hay un comando seguro para eso, respondé exactamente: NO"
    )
}

/// Si `c` es un carácter de formato invisible: los que cambian la dirección del texto (con
/// ellos lo que se ve no es lo que corre) y los de ancho cero.
fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}'
    )
}

/// `text` sin secuencias de la terminal (colores, títulos), caracteres de control ni de
/// formato invisibles, salvo los saltos de línea; los tabuladores quedan como espacios.
fn strip_terminal(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => match chars.next() {
                // CSI: hasta la letra final.
                Some('[') => {
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                // OSC: hasta BEL o ESC \.
                Some(']') => {
                    while let Some(c) = chars.next() {
                        if c == '\x07' || (c == '\x1b' && chars.next_if_eq(&'\\').is_some()) {
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\n' => out.push('\n'),
            '\t' => out.push(' '),
            c if c.is_control() || invisible(c) => {}
            c => out.push(c),
        }
    }
    out
}

/// La primera línea de comando de una respuesta, sin marcas de código ni `$ `. Si la
/// primera línea presenta algo (termina en `:`), es texto y no hay comando.
pub fn command_line(text: &str) -> Option<String> {
    let text = strip_terminal(text);
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("```"))?;
    let line = line.trim_matches('`').trim();
    let line = line.strip_prefix("$ ").unwrap_or(line).trim();
    (!line.is_empty() && line != "NO" && !line.ends_with(':')).then(|| line.to_string())
}

/// `smooty-core ai cmd`: el comando que propone la IA para `text`, o un aviso.
pub fn suggest_command(ai: &Ai, shell: &str, text: &str) -> Result<String, String> {
    let cfg = ai.config();
    if !cfg.terminal {
        return Err(
            "La ayuda en la terminal está apagada (Ajustes → Inteligencia artificial).".into(),
        );
    }
    let text = text.trim();
    if text.is_empty() {
        return Err("Decí qué querés hacer: ? <lo que querés hacer>".into());
    }
    let prompt = Prompt::text(&cmd_system(shell), text);
    let answer = ai.ask(
        &cfg,
        Task::Cmd,
        &prompt,
        &AtomicBool::new(false),
        &mut |_| {},
    );
    if !answer.error.is_empty() {
        return Err(answer.error);
    }
    command_line(&answer.text).ok_or_else(|| "No hay un comando para eso.".into())
}

/// Pedidos para el trabajador de IA.
#[derive(Debug)]
pub enum AiMsg {
    Ask(AskReq),
    Cancel(u64),
    Status,
    Key {
        provider: String,
        key: Secret,
    },
    Test(String),
    Image(image::ImageReq),
    Dictate(bool),
    /// La carpeta de fondos elegida.
    Dir(String),
}

/// Pedidos que se cancelan con `ai_cancel`, por id.
type Jobs = Arc<Mutex<HashMap<u64, Arc<AtomicBool>>>>;

fn lock(jobs: &Jobs) -> std::sync::MutexGuard<'_, HashMap<u64, Arc<AtomicBool>>> {
    jobs.lock().unwrap_or_else(|e| e.into_inner())
}

/// Corre `job` en un hilo propio, cancelable por `id`.
fn spawn_job(jobs: &Jobs, id: u64, job: impl FnOnce(&AtomicBool) + Send + 'static) {
    let flag = Arc::new(AtomicBool::new(false));
    lock(jobs).insert(id, flag.clone());
    let jobs = jobs.clone();
    thread::spawn(move || {
        job(&flag);
        let mut jobs = lock(&jobs);
        if jobs.get(&id).is_some_and(|f| Arc::ptr_eq(f, &flag)) {
            jobs.remove(&id);
        }
    });
}

/// Un `ai_ask`, como lo pide la shell.
#[derive(Debug)]
pub struct AskReq {
    pub id: u64,
    pub task: String,
    pub messages: Vec<AiMessage>,
    pub system: String,
    pub json: bool,
}

/// Contesta un `ai_ask`: los pedazos a medida que llegan y al final `ai_done`.
fn answer_ask(ai: &Ai, req: &AskReq, cancel: &AtomicBool, emit: &dyn Fn(Event)) {
    let AskReq {
        id,
        task,
        messages,
        system,
        json,
    } = req;
    let id = *id;
    let done = |engine: &str, text: String, error: String| {
        emit(Event::AiDone {
            id,
            engine: engine.into(),
            text,
            error,
        })
    };
    let Some(task) = Task::parse(task) else {
        return done(NO_ENGINE, String::new(), "Pedido desconocido.".into());
    };
    let prompt = match Prompt::new(system, messages, *json) {
        Ok(prompt) => prompt,
        Err(e) => return done(NO_ENGINE, String::new(), e),
    };
    let cfg = ai.config();
    let answer = ai.ask(&cfg, task, &prompt, cancel, &mut |text| {
        emit(Event::AiDelta {
            id,
            text: text.into(),
        })
    });
    done(answer.engine, answer.text, answer.error);
}

/// Guarda o borra la clave de un proveedor y cuenta cómo quedó.
fn answer_key(ai: &Ai, provider: &str, key: &Secret) -> Event {
    let Some(p) = Provider::parse(provider) else {
        return Event::AiKey {
            provider: provider.into(),
            saved: false,
            last4: String::new(),
            error: "Proveedor desconocido.".into(),
        };
    };
    let result = if key.0.trim().is_empty() {
        keys::clear(ai, p).map(|()| String::new())
    } else {
        keys::store(ai, p, key.0.trim()).map(|()| keys::last4(key.0.trim()))
    };
    match result {
        Ok(last4) => Event::AiKey {
            provider: p.id().into(),
            saved: !last4.is_empty(),
            last4,
            error: String::new(),
        },
        Err(error) => {
            // Cómo quedó de verdad (sin desbloquear el llavero).
            let saved = keys::saved(ai, p).ok().flatten();
            Event::AiKey {
                provider: p.id().into(),
                saved: saved.is_some(),
                last4: saved.unwrap_or_default(),
                error,
            }
        }
    }
}

/// Lo que atiende el hilo de los ajustes: estado, claves y pruebas, de a uno.
enum Admin {
    Status,
    Key(String, Secret),
    Test(String),
}

fn spawn_admin(ai: Arc<Ai>, emit: Emit) -> mpsc::Sender<Admin> {
    let (tx, rx) = mpsc::channel::<Admin>();
    thread::spawn(move || {
        let mut queued: Option<Admin> = None;
        loop {
            let Some(next) = queued.take().or_else(|| rx.recv().ok()) else {
                return;
            };
            match next {
                Admin::Status => {
                    // De los estados que se juntan, alcanza con uno.
                    while let Ok(newer) = rx.try_recv() {
                        if !matches!(newer, Admin::Status) {
                            queued = Some(newer);
                            break;
                        }
                    }
                    let [status, key] = ai.status(&ai.config());
                    emit(status);
                    emit(key);
                }
                Admin::Key(provider, key) => {
                    emit(answer_key(&ai, &provider, &key));
                    let [status, _] = ai.status(&ai.config());
                    emit(status);
                }
                Admin::Test(engine) => emit(match Engine::parse(&engine) {
                    Some(engine) => ai.test(&ai.config(), engine),
                    None => Event::AiTest {
                        engine,
                        ok: false,
                        ms: 0,
                        error: "Motor desconocido.".into(),
                    },
                }),
            }
        }
    });
    tx
}

/// Atiende los pedidos de IA hasta que se suelta el `Sender`. Al arrancar, y cada vez que
/// cambia la configuración de IA, cuenta cómo están los motores. Al terminar cancela lo
/// que quedaba y para el dictado.
pub fn run(ai: Arc<Ai>, rx: Receiver<AiMsg>, emit: Emit, poll: Duration) {
    let jobs: Jobs = Arc::default();
    let admin = spawn_admin(ai.clone(), emit.clone());
    let (dictation, heard) = mpsc::channel::<bool>();
    let dictate_worker = {
        let (ai, emit) = (ai.clone(), emit.clone());
        thread::spawn(move || dictate::run(&ai, heard, &*emit))
    };
    let _ = admin.send(Admin::Status);
    let mut cfg = ai.config();
    loop {
        let msg = match rx.recv_timeout(poll) {
            Ok(msg) => msg,
            Err(RecvTimeoutError::Timeout) => {
                let now = ai.config();
                if now != cfg {
                    cfg = now;
                    let _ = admin.send(Admin::Status);
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match msg {
            AiMsg::Ask(req) => {
                let (ai, emit) = (ai.clone(), emit.clone());
                spawn_job(&jobs, req.id, move |cancel| {
                    answer_ask(&ai, &req, cancel, &*emit)
                });
            }
            AiMsg::Image(req) => {
                let (ai, emit) = (ai.clone(), emit.clone());
                spawn_job(&jobs, req.id, move |cancel| {
                    image::generate(&ai, &ai.config(), &req, cancel, &*emit)
                });
            }
            AiMsg::Cancel(id) => {
                if let Some(flag) = lock(&jobs).get(&id) {
                    flag.store(true, Ordering::Relaxed);
                }
            }
            AiMsg::Status => {
                let _ = admin.send(Admin::Status);
            }
            AiMsg::Key { provider, key } => {
                let _ = admin.send(Admin::Key(provider, key));
            }
            AiMsg::Test(engine) => {
                let _ = admin.send(Admin::Test(engine));
            }
            AiMsg::Dictate(on) => {
                let _ = dictation.send(on);
            }
            AiMsg::Dir(dir) => ai.set_wallpapers(dir),
        }
    }
    for flag in lock(&jobs).values() {
        flag.store(true, Ordering::Relaxed);
    }
    drop(dictation);
    let _ = dictate_worker.join();
}

/// El trabajador de verdad, con el entorno de `env`.
pub fn worker(env: Env, rx: Receiver<AiMsg>, emit: Emit) {
    run(Arc::new(Ai::from_env(&env)), rx, emit, CONFIG_POLL);
}

#[cfg(test)]
pub(crate) mod testing;

#[cfg(test)]
mod tests;
