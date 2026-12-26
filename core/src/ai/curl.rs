//! Pedidos HTTP con `curl`, leyendo la respuesta línea por línea a medida que llega.
//!
//! Los encabezados (con la clave) y el cuerpo van por la entrada de curl (`-K -`), nunca
//! en sus argumentos: ahí los vería cualquiera con `ps`. Solo se habla por https con los
//! hosts de los proveedores, y por http solo con Ollama en `127.0.0.1:11434`.

use std::fmt;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use crate::ai::Provider;
use crate::sys::cmd;

/// Dónde escucha Ollama: lo único que se pide por http.
pub const OLLAMA: &str = "http://127.0.0.1:11434/";

/// Lo que curl escribe al final con el código HTTP (`-w`); ningún pedazo de respuesta
/// empieza así (las respuestas son JSON).
const MARK: &str = "smooty-http:";

/// Cada cuánto se mira si se canceló.
const TICK: Duration = Duration::from_millis(50);

/// Margen sobre `--max-time` antes de matar a curl.
const MARGIN: Duration = Duration::from_secs(5);

/// Un pedido. En `Debug` no se ven los encabezados (pueden tener la clave) ni el cuerpo.
#[derive(Clone, PartialEq, Default)]
pub struct Http {
    pub url: String,
    /// `Nombre: valor`; pueden llevar la clave.
    pub headers: Vec<String>,
    /// El cuerpo JSON; sin cuerpo es un GET.
    pub body: Option<String>,
    /// `--max-time`.
    pub secs: u64,
}

impl fmt::Debug for Http {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Http")
            .field("url", &self.url)
            .field("headers", &format_args!("{} ocultos", self.headers.len()))
            .field(
                "body",
                &format_args!("{} bytes", self.body.as_ref().map_or(0, String::len)),
            )
            .field("secs", &self.secs)
            .finish()
    }
}

impl Http {
    /// Pone en cero los encabezados (pueden tener la clave).
    pub fn wipe(&mut self) {
        for header in &mut self.headers {
            cmd::wipe_string(header);
        }
    }
}

/// Por qué no llegó la respuesta.
#[derive(Clone, Debug, PartialEq)]
pub enum Net {
    Cancelled,
    NoCurl,
    /// Se pasó del tiempo y se lo mató.
    TimedOut,
    /// curl salió con este código (y su mensaje).
    Curl(u32, String),
    Bad(String),
}

/// Si `url` es de Ollama en esta PC o https a uno de los hosts de los proveedores (sin
/// usuario, puerto ni nada raro).
pub fn allowed(url: &str) -> bool {
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    if let Some(path) = url.strip_prefix(OLLAMA) {
        return !path.contains('@');
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    Provider::ALL.iter().any(|p| p.host() == host)
}

/// Un valor entre comillas para el archivo de configuración de curl.
fn quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Lo que se le pasa a curl por su entrada: encabezados y cuerpo.
pub fn config(http: &Http) -> String {
    let mut out = String::new();
    for header in &http.headers {
        out.push_str("header = ");
        out.push_str(&quote(header));
        out.push('\n');
    }
    if let Some(body) = &http.body {
        out.push_str("data-binary = ");
        out.push_str(&quote(body));
        out.push('\n');
    }
    out
}

/// Los argumentos de curl: sin leer `~/.curlrc` (`-q` va primero), sin seguir
/// redirecciones, sin interpretar corchetes, sin guardar lo que llega (`-N`), solo con el
/// protocolo que corresponde, con tiempo máximo y el resto por la entrada (`-K -`).
pub fn args(http: &Http) -> Vec<String> {
    let local = http.url.starts_with(OLLAMA);
    let mut args: Vec<String> = ["-q", "-sS", "-g", "-N", "--proto"]
        .map(String::from)
        .to_vec();
    args.push(if local { "=http" } else { "=https" }.into());
    args.push("--connect-timeout".into());
    args.push(if local { "2" } else { "10" }.into());
    args.push("--max-time".into());
    args.push(http.secs.max(1).to_string());
    if local {
        // Un proxy del sistema no tiene que ver lo que va a Ollama.
        args.extend(["--noproxy".into(), "*".into()]);
    }
    args.extend([
        "-w".into(),
        format!("\n{MARK}%{{http_code}}\n"),
        "-K".into(),
        "-".into(),
        http.url.clone(),
    ]);
    args
}

/// El código con el que salió curl, de su mensaje (`curl: (7) …`).
fn curl_code(stderr: &str) -> Option<u32> {
    let rest = stderr.split("curl: (").nth(1)?;
    rest.split(')').next()?.parse().ok()
}

fn kill(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Corre `http` con el curl `prog` y le pasa cada línea de la respuesta a `on_line` a
/// medida que llega. Devuelve el código HTTP. Si se levanta `cancel` o se pasa del tiempo,
/// mata a curl sin esperar el resto.
pub fn stream(
    prog: &Path,
    http: &Http,
    cancel: &AtomicBool,
    on_line: &mut dyn FnMut(&str),
) -> Result<u16, Net> {
    if !allowed(&http.url) {
        return Err(Net::Bad("La dirección no es de un motor conocido.".into()));
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(Net::Cancelled);
    }
    let mut child = Command::new(prog)
        .args(args(http))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => Net::NoCurl,
            _ => Net::Bad(e.to_string()),
        })?;
    // La configuración (con la clave) se escribe desde otro hilo y se pone en cero.
    if let Some(mut stdin) = child.stdin.take() {
        let mut input = config(http).into_bytes();
        thread::spawn(move || {
            let _ = stdin.write_all(&input);
            cmd::wipe(&mut input);
        });
    }
    let (lines_tx, lines) = mpsc::channel::<String>();
    if let Some(stdout) = child.stdout.take() {
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut buf = Vec::new();
            while matches!(reader.read_until(b'\n', &mut buf), Ok(1..)) {
                let line = String::from_utf8_lossy(&buf);
                let line = line.trim_end_matches(['\n', '\r']);
                if lines_tx.send(line.to_string()).is_err() {
                    return;
                }
                buf.clear();
            }
        });
    }
    let (err_tx, err_rx) = mpsc::channel::<Vec<u8>>();
    if let Some(stderr) = child.stderr.take() {
        thread::spawn(move || {
            let _ = err_tx.send(cmd::tail(stderr, 4096));
        });
    }
    let deadline = Instant::now() + Duration::from_secs(http.secs.max(1)) + MARGIN;
    let mut code = None;
    loop {
        if cancel.load(Ordering::Relaxed) {
            kill(&mut child);
            return Err(Net::Cancelled);
        }
        if Instant::now() > deadline {
            kill(&mut child);
            return Err(Net::TimedOut);
        }
        match lines.recv_timeout(TICK) {
            Ok(line) => match line.strip_prefix(MARK) {
                Some(found) => code = found.trim().parse::<u16>().ok(),
                None => on_line(&line),
            },
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    // Ya cerró su salida: termina enseguida.
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline && !cancel.load(Ordering::Relaxed) => {
                thread::sleep(TICK)
            }
            _ => {
                kill(&mut child);
                return Err(if cancel.load(Ordering::Relaxed) {
                    Net::Cancelled
                } else {
                    Net::TimedOut
                });
            }
        }
    };
    if status.success()
        && let Some(code) = code
    {
        return Ok(code);
    }
    let stderr = err_rx
        .recv_timeout(Duration::from_secs(1))
        .unwrap_or_default();
    let stderr = String::from_utf8_lossy(&stderr).trim().to_string();
    match curl_code(&stderr).or_else(|| status.code().map(|c| c as u32)) {
        Some(code) if !status.success() => Err(Net::Curl(code, stderr)),
        _ => Err(Net::Bad(if stderr.is_empty() {
            "curl no dio el código de la respuesta.".into()
        } else {
            stderr
        })),
    }
}

/// Como `stream`, juntando todo el cuerpo.
pub fn fetch(prog: &Path, http: &Http, cancel: &AtomicBool) -> Result<(u16, String), Net> {
    let mut body = String::new();
    let code = stream(prog, http, cancel, &mut |line| {
        body.push_str(line);
        body.push('\n');
    })?;
    Ok((code, body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::testing::FakeBin;

    #[test]
    fn only_provider_hosts_and_local_ollama() {
        assert!(allowed("https://api.anthropic.com/v1/messages"));
        assert!(allowed("https://openrouter.ai/api/v1/chat/completions"));
        assert!(allowed("http://127.0.0.1:11434/api/chat"));
        for url in [
            "http://api.anthropic.com/v1/messages",
            "https://api.anthropic.com.evil.com/v1",
            "https://evil.com/?h=api.openai.com",
            "https://user@api.openai.com/v1",
            "https://api.openai.com:8443/v1",
            "http://127.0.0.1:11435/api/chat",
            "http://localhost:11434/api/chat",
            "https://api.openai.com/v1 -o x",
        ] {
            assert!(!allowed(url), "{url}");
        }
    }

    #[test]
    fn debug_hides_headers_and_body() {
        let http = Http {
            url: "https://api.anthropic.com/v1/messages".into(),
            headers: vec!["x-api-key: sk-ant-secreto".into()],
            body: Some("{\"texto\":\"privado\"}".into()),
            secs: 120,
        };
        let debug = format!("{http:?}");
        assert!(
            debug.contains("https://api.anthropic.com/v1/messages"),
            "{debug}"
        );
        assert!(
            !debug.contains("secreto") && !debug.contains("privado"),
            "{debug}"
        );
    }

    #[test]
    fn config_quotes_headers_and_body() {
        let http = Http {
            url: "https://api.openai.com/v1/chat/completions".into(),
            headers: vec!["Authorization: Bearer sk-\"raro\"".into()],
            body: Some("{\"a\":\"b\\\"c\\nd\"}".into()),
            secs: 120,
        };
        assert_eq!(
            config(&http),
            "header = \"Authorization: Bearer sk-\\\"raro\\\"\"\ndata-binary = \"{\\\"a\\\":\\\"b\\\\\\\"c\\\\nd\\\"}\"\n"
        );
    }

    #[test]
    fn args_are_hardened_and_never_carry_secrets() {
        let http = Http {
            url: "https://api.anthropic.com/v1/messages".into(),
            headers: vec!["x-api-key: sk-ant-secreto".into()],
            body: Some("{\"texto\":\"privado\"}".into()),
            secs: 120,
        };
        let args = args(&http);
        assert_eq!(args[0], "-q", "-q tiene que ir primero");
        let joined = args.join(" ");
        for needed in [
            "-g",
            "--proto =https",
            "--connect-timeout 10",
            "--max-time 120",
            "-K -",
        ] {
            assert!(joined.contains(needed), "falta {needed}: {joined}");
        }
        assert!(!joined.contains("secreto") && !joined.contains("privado"));
        assert!(!joined.contains("-L"), "{joined}");
        assert_eq!(args.last().unwrap(), &http.url);

        let local = super::args(&Http {
            url: format!("{OLLAMA}api/tags"),
            secs: 5,
            ..Http::default()
        })
        .join(" ");
        for needed in ["--proto =http", "--connect-timeout 2", "--noproxy *"] {
            assert!(local.contains(needed), "falta {needed}: {local}");
        }
    }

    #[test]
    fn streams_lines_and_reads_the_status() {
        let bin = FakeBin::new();
        bin.reply("anthropic", "data: uno\n\ndata: dos\n", 200);
        let mut got = Vec::new();
        let code = stream(
            &bin.curl(),
            &Http {
                url: "https://api.anthropic.com/v1/messages".into(),
                headers: vec!["x-api-key: k".into()],
                body: Some("{}".into()),
                secs: 5,
            },
            &AtomicBool::new(false),
            &mut |line| got.push(line.to_string()),
        )
        .unwrap();
        assert_eq!(code, 200);
        assert_eq!(got, ["data: uno", "", "data: dos", ""]);
        // Lo que llevaba la clave llegó por la entrada.
        assert_eq!(
            bin.stdin(),
            ["header = \"x-api-key: k\"\ndata-binary = \"{}\"\n"]
        );
    }

    #[test]
    fn curl_errors_keep_their_code() {
        let bin = FakeBin::new();
        bin.down("ollama-tags");
        let err = fetch(
            &bin.curl(),
            &Http {
                url: format!("{OLLAMA}api/tags"),
                secs: 5,
                ..Http::default()
            },
            &AtomicBool::new(false),
        )
        .unwrap_err();
        assert!(matches!(err, Net::Curl(7, _)), "{err:?}");
        assert_eq!(bin.calls().len(), 1);
        let missing = fetch(
            Path::new("/no/existe/curl"),
            &Http {
                url: format!("{OLLAMA}api/tags"),
                secs: 5,
                ..Http::default()
            },
            &AtomicBool::new(false),
        );
        assert_eq!(missing, Err(Net::NoCurl));
        let refused = fetch(
            &bin.curl(),
            &Http {
                url: "https://example.com/".into(),
                secs: 5,
                ..Http::default()
            },
            &AtomicBool::new(false),
        );
        assert!(matches!(refused, Err(Net::Bad(_))), "{refused:?}");
        assert_eq!(bin.calls().len(), 1, "no se llamó a curl");
    }

    #[test]
    fn cancel_kills_curl_right_away() {
        let bin = FakeBin::new();
        bin.reply("anthropic", "data: uno\n", 200);
        bin.slow("anthropic");
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let start = Instant::now();
        let flag = cancel.clone();
        let mut lines = 0;
        let result = stream(
            &bin.curl(),
            &Http {
                url: "https://api.anthropic.com/v1/messages".into(),
                secs: 60,
                ..Http::default()
            },
            &cancel,
            &mut |_| {
                lines += 1;
                flag.store(true, Ordering::Relaxed);
            },
        );
        assert_eq!(result, Err(Net::Cancelled));
        assert_eq!(lines, 1);
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "{:?}",
            start.elapsed()
        );
    }
}
