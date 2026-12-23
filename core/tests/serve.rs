//! Pruebas del bucle `serve` contra un Niri de mentira.

use std::io::{BufRead, BufReader, PipeWriter, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
use smooty_core::compositor::Env;
use smooty_core::serve::serve;

const EVENTS: &str = include_str!("fixtures/niri/events.jsonl");
const WAIT: Duration = Duration::from_secs(5);

/// Salida de `serve` que manda cada línea completa por un canal.
struct Lines {
    buf: Vec<u8>,
    tx: Sender<String>,
}

impl Write for Lines {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(data);
        while let Some(end) = self.buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=end).collect();
            let _ = self
                .tx
                .send(String::from_utf8(line).unwrap().trim_end().to_string());
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// `serve` corriendo en un hilo, con su entrada y su salida a mano.
struct Serve {
    input: Option<PipeWriter>,
    lines: Receiver<String>,
    done: Receiver<()>,
}

impl Serve {
    fn start(env: Env) -> Serve {
        let (reader, writer) = std::io::pipe().unwrap();
        let (tx, lines) = mpsc::channel();
        let (done_tx, done) = mpsc::channel();
        thread::spawn(move || {
            serve(
                env,
                BufReader::new(reader),
                Lines {
                    buf: Vec::new(),
                    tx,
                },
            );
            let _ = done_tx.send(());
        });
        Serve {
            input: Some(writer),
            lines,
            done,
        }
    }

    fn send(&mut self, line: &str) {
        let input = self.input.as_mut().unwrap();
        writeln!(input, "{line}").unwrap();
    }

    fn next(&self) -> Value {
        let line = self
            .lines
            .recv_timeout(WAIT)
            .expect("serve no emitió nada a tiempo");
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("línea inválida {line:?}: {e}"))
    }

    /// Lee hasta el primer evento `ev`; devuelve también todo lo leído antes.
    fn until(&self, ev: &str) -> (Value, Vec<Value>) {
        let mut before = Vec::new();
        loop {
            let event = self.next();
            if event["ev"] == ev {
                return (event, before);
            }
            before.push(event);
        }
    }

    /// Cierra la entrada y espera a que `serve` termine.
    fn close(mut self) -> Vec<String> {
        drop(self.input.take());
        self.done
            .recv_timeout(WAIT)
            .expect("serve no terminó al cerrarse la entrada");
        self.lines.try_iter().collect()
    }
}

/// Niri de mentira: contesta `Ok` a cada pedido y, a `EventStream`, le manda los
/// eventos de la fixture y entrega la conexión por el canal.
fn fake_niri() -> (tempfile::TempDir, Env, Receiver<UnixStream>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("niri.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = String::new();
            BufReader::new(&stream).read_line(&mut request).unwrap();
            stream.write_all(b"{\"Ok\":\"Handled\"}\n").unwrap();
            if request.trim() == "\"EventStream\"" {
                stream.write_all(EVENTS.as_bytes()).unwrap();
                if tx.send(stream).is_err() {
                    return;
                }
            }
        }
    });
    let env = Env::from([(
        "NIRI_SOCKET".to_string(),
        path.to_string_lossy().into_owned(),
    )]);
    (dir, env, rx)
}

fn outputs(event: &Value) -> Vec<&str> {
    event["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["output"].as_str().unwrap())
        .collect()
}

fn salar() -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../shell/assets/fondos/salar.jpg")
        .to_string_lossy()
        .into_owned()
}

fn assert_palette(event: &Value) {
    assert_eq!(event["ev"], "palette", "{event}");
    let seeds = event["seeds"].as_array().unwrap().len();
    assert!((1..=4).contains(&seeds), "{event}");
    let colors = event["colors"].as_object().unwrap();
    assert_eq!(colors.len(), 12, "{event}");
    for color in colors.values() {
        let color = color.as_str().unwrap();
        let hex = color.strip_prefix('#').unwrap_or("");
        assert!(
            hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()),
            "{color}"
        );
    }
}

#[test]
fn serve_emits_compositor_and_workspaces() {
    let (_dir, env, _conns) = fake_niri();
    let serve = Serve::start(env);
    assert_eq!(
        serve.next(),
        serde_json::json!({"ev":"compositor","name":"niri"})
    );
    let (workspaces, _) = serve.until("workspaces");
    assert!(outputs(&workspaces).contains(&"DP-1"), "{workspaces}");
    serve.close();
}

#[test]
fn serve_reconnects_when_socket_closes() {
    let (_dir, env, conns) = fake_niri();
    let serve = Serve::start(env);
    let first = conns.recv_timeout(WAIT).unwrap();
    serve.until("workspaces");

    drop(first);
    let (error, _) = serve.until("error");
    assert!(
        error["msg"].as_str().is_some_and(|m| !m.is_empty()),
        "{error}"
    );
    let start = Instant::now();
    let _second = conns
        .recv_timeout(Duration::from_secs(3))
        .expect("serve no volvió a conectarse en 3 s");
    assert!(start.elapsed() < Duration::from_secs(3));
    let (workspaces, _) = serve.until("workspaces");
    assert!(outputs(&workspaces).contains(&"DP-1"), "{workspaces}");
    serve.close();
}

#[test]
fn serve_reconnects_when_workspace_count_changes() {
    let (_dir, env, conns) = fake_niri();
    let mut serve = Serve::start(env);
    let mut old = conns.recv_timeout(WAIT).unwrap();
    serve.until("workspaces");

    // El mismo número que ya tenía (5) no abre otra conexión.
    serve.send(r#"{"cmd":"workspace_count","n":5}"#);
    assert!(conns.recv_timeout(Duration::from_millis(500)).is_err());

    serve.send(r#"{"cmd":"workspace_count","n":7}"#);
    let mut new = conns.recv_timeout(WAIT).expect("no abrió otra conexión");

    // Lo que llegue por la conexión vieja ya no se emite.
    let only = |output: &str| {
        format!(
            r#"{{"WorkspacesChanged":{{"workspaces":[{{"id":1,"idx":1,"name":null,"output":"{output}","is_active":true,"is_focused":true}}]}}}}"#
        ) + "\n"
    };
    old.write_all(only("VIEJA-1").as_bytes()).unwrap();
    thread::sleep(Duration::from_millis(300));
    new.write_all(only("NUEVA-1").as_bytes()).unwrap();

    loop {
        let (workspaces, _) = serve.until("workspaces");
        let names = outputs(&workspaces);
        assert!(!names.contains(&"VIEJA-1"), "se emitió la conexión vieja");
        if names.contains(&"NUEVA-1") {
            break;
        }
    }
    serve.close();
}

#[test]
fn serve_unknown_compositor() {
    let serve = Serve::start(Env::new());
    assert_eq!(
        serve.next(),
        serde_json::json!({"ev":"compositor","name":"unknown"})
    );
    assert!(serve.close().is_empty());
}

#[test]
fn focus_error_is_reported() {
    let (_dir, env, _conns) = fake_niri();
    let mut serve = Serve::start(env);
    serve.until("workspaces");
    serve.send(r#"{"cmd":"focus_workspace","id":"no-es-un-número"}"#);
    let (error, _) = serve.until("error");
    assert!(
        error["msg"].as_str().is_some_and(|m| !m.is_empty()),
        "{error}"
    );
    serve.close();
}

#[test]
fn invalid_command_is_reported_and_ignored() {
    let mut serve = Serve::start(Env::new());
    serve.next();
    serve.send("esto no es json");
    assert_eq!(serve.next()["ev"], "error");
    serve.send(r#"{"cmd":"palette","path":null,"hue":302,"chroma":0.14,"seed":0,"style":"vibrante","dark":true}"#);
    assert_palette(&serve.next());
    serve.close();
}

#[test]
fn palette_command() {
    let mut serve = Serve::start(Env::new());
    serve.next();
    let cmd = serde_json::json!({
        "cmd": "palette", "path": salar(), "hue": 0, "chroma": 0,
        "seed": 0, "style": "vibrante", "dark": true,
    });
    serve.send(&cmd.to_string());
    assert_palette(&serve.next());
    serve.close();
}

#[test]
fn palette_unreadable_image() {
    let mut serve = Serve::start(Env::new());
    serve.next();
    serve.send(r#"{"cmd":"palette","path":"/no/existe/fondo.jpg","hue":0,"chroma":0,"seed":0,"style":"vibrante","dark":true}"#);
    let error = serve.next();
    assert_eq!(error["ev"], "error", "{error}");
    assert!(
        error["msg"]
            .as_str()
            .unwrap()
            .contains("/no/existe/fondo.jpg"),
        "{error}"
    );
    serve.send(r#"{"cmd":"palette","path":null,"hue":302,"chroma":0.14,"seed":0,"style":"vibrante","dark":true}"#);
    assert_palette(&serve.next());
    serve.close();
}
