//! Pruebas del bucle `serve` contra un Niri de mentira.

use std::io::{BufRead, BufReader, PipeWriter, Read, Write};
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
        self.next_within(WAIT)
    }

    /// Como `next`, con otro límite (solo para no colgar la suite si algo falla).
    fn next_within(&self, limit: Duration) -> Value {
        let line = self
            .lines
            .recv_timeout(limit)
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

/// Hyprland de mentira en `<runtime>/hypr/prueba/`: `.socket.sock` contesta las consultas
/// con las fixtures y cada conexión a `.socket2.sock` se entrega por el canal.
fn fake_hyprland() -> (tempfile::TempDir, Env, Receiver<UnixStream>) {
    let dir = tempfile::tempdir().unwrap();
    let sockets = dir.path().join("hypr/prueba");
    std::fs::create_dir_all(&sockets).unwrap();

    let queries = UnixListener::bind(sockets.join(".socket.sock")).unwrap();
    thread::spawn(move || {
        for stream in queries.incoming() {
            let mut stream = stream.unwrap();
            let mut buf = [0; 256];
            let n = stream.read(&mut buf).unwrap();
            let reply = match &buf[..n] {
                b"j/monitors" => include_str!("fixtures/hyprland/monitors.json"),
                b"j/workspaces" => include_str!("fixtures/hyprland/workspaces.json"),
                b"j/activewindow" => include_str!("fixtures/hyprland/activewindow.json"),
                _ => "unknown request",
            };
            let _ = stream.write_all(reply.as_bytes());
        }
    });

    let events = UnixListener::bind(sockets.join(".socket2.sock")).unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for stream in events.incoming() {
            if tx.send(stream.unwrap()).is_err() {
                return;
            }
        }
    });

    let env = Env::from([
        (
            "HYPRLAND_INSTANCE_SIGNATURE".to_string(),
            "prueba".to_string(),
        ),
        (
            "XDG_RUNTIME_DIR".to_string(),
            dir.path().to_string_lossy().into_owned(),
        ),
    ]);
    (dir, env, rx)
}

/// Cuántos espacios muestra el monitor `name`.
fn count_on(event: &Value, name: &str) -> usize {
    event["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["output"] == name)
        .map_or(0, |o| o["workspaces"].as_array().unwrap().len())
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
        error["msg"]
            .as_str()
            .is_some_and(|m| m.starts_with("se perdió la conexión con niri")),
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
fn serve_reports_missing_socket_once() {
    let dir = tempfile::tempdir().unwrap();
    let env = Env::from([(
        "NIRI_SOCKET".to_string(),
        dir.path()
            .join("no-existe.sock")
            .to_string_lossy()
            .into_owned(),
    )]);
    let serve = Serve::start(env);
    let (error, _) = serve.until("error");
    let msg = error["msg"].as_str().unwrap();
    assert!(msg.starts_with("no se pudo conectar con niri"), "{error}");
    // Sigue reintentando cada segundo, pero sin repetir el aviso.
    let more = serve.lines.recv_timeout(Duration::from_millis(2500));
    assert!(more.is_err(), "llegó otra línea: {more:?}");
    serve.close();
}

#[test]
fn niri_ignores_workspace_count() {
    let (_dir, env, conns) = fake_niri();
    let mut serve = Serve::start(env);
    let _first = conns.recv_timeout(WAIT).unwrap();
    serve.until("workspaces");
    serve.send(r#"{"cmd":"workspace_count","n":7}"#);
    assert!(
        conns.recv_timeout(Duration::from_millis(500)).is_err(),
        "con Niri no tiene que abrir otra conexión"
    );
    serve.close();
}

#[test]
fn workspace_count_reconnects_and_reemits() {
    let (_dir, env, conns) = fake_hyprland();
    let mut serve = Serve::start(env);
    assert_eq!(serve.next()["name"], "hyprland");
    let _first = conns.recv_timeout(WAIT).unwrap();
    let (workspaces, _) = serve.until("workspaces");
    // 1 a 5 más los ocupados 6 y 7.
    assert_eq!(count_on(&workspaces, "DP-1"), 7, "{workspaces}");

    // El mismo número que ya tenía (5) no abre otra conexión.
    serve.send(r#"{"cmd":"workspace_count","n":5}"#);
    assert!(conns.recv_timeout(Duration::from_millis(500)).is_err());

    serve.send(r#"{"cmd":"workspace_count","n":9}"#);
    let _second = conns.recv_timeout(WAIT).expect("no abrió otra conexión");
    let (workspaces, _) = serve.until("workspaces");
    assert_eq!(count_on(&workspaces, "DP-1"), 9, "{workspaces}");
    serve.close();
}

#[test]
fn stale_watch_ends_on_its_next_event() {
    let (_dir, env, conns) = fake_hyprland();
    let mut serve = Serve::start(env);
    let mut first = conns.recv_timeout(WAIT).unwrap();
    serve.until("workspaces");
    serve.send(r#"{"cmd":"workspace_count","n":9}"#);
    let _second = conns.recv_timeout(WAIT).expect("no abrió otra conexión");
    // La conexión nueva manda los espacios y después la ventana.
    serve.until("workspaces");
    serve.until("window");

    // Con el próximo evento, la conexión vieja se cierra sola y sin avisar nada.
    first.write_all(b"workspacev2>>1,1\n").unwrap();
    first.set_read_timeout(Some(WAIT)).unwrap();
    let mut buf = [0; 1];
    let read = first.read(&mut buf);
    assert!(
        matches!(read, Ok(0)),
        "la conexión vieja sigue abierta: {read:?}"
    );
    let more = serve.lines.recv_timeout(Duration::from_millis(500));
    assert!(more.is_err(), "llegó otra línea: {more:?}");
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
fn watch_unknown_source_reports_error() {
    let mut serve = Serve::start(Env::new());
    serve.next();
    serve.send(r#"{"cmd":"watch","source":"nada"}"#);
    let error = serve.next();
    assert_eq!(error["ev"], "error", "{error}");
    assert!(error["msg"].as_str().unwrap().contains("nada"), "{error}");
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
    // Decodificar la imagen en debug puede tardar varios segundos con la máquina cargada.
    assert_palette(&serve.next_within(Duration::from_secs(60)));
    serve.close();
}

#[test]
fn focus_does_not_wait_for_a_palette() {
    let mut serve = Serve::start(Env::new());
    serve.next();
    let cmd = serde_json::json!({
        "cmd": "palette", "path": salar(), "hue": 0, "chroma": 0,
        "seed": 0, "style": "vibrante", "dark": true,
    });
    serve.send(&cmd.to_string());
    serve.send(r#"{"cmd":"focus_workspace","id":"1"}"#);
    // La imagen tarda en decodificarse: el cambio de espacio contesta antes.
    let first = serve.next_within(Duration::from_secs(60));
    assert_eq!(first["ev"], "error", "{first}");
    assert!(
        first["msg"]
            .as_str()
            .unwrap()
            .contains("compositor desconocido"),
        "{first}"
    );
    assert_palette(&serve.next_within(Duration::from_secs(60)));
    serve.close();
}

#[test]
fn palettes_answer_in_order() {
    let mut serve = Serve::start(Env::new());
    serve.next();
    let cmd = serde_json::json!({
        "cmd": "palette", "path": salar(), "hue": 0, "chroma": 0,
        "seed": 0, "style": "vibrante", "dark": true,
    });
    serve.send(&cmd.to_string());
    serve.send(r#"{"cmd":"palette","path":null,"hue":302,"chroma":0.14,"seed":0,"style":"vibrante","dark":true}"#);
    let image = serve.next_within(Duration::from_secs(60));
    assert_palette(&image);
    assert_ne!(
        image["seeds"],
        serde_json::json!([[302.0, 0.14]]),
        "{image}"
    );
    let theme = serve.next_within(Duration::from_secs(60));
    assert_eq!(
        theme["seeds"],
        serde_json::json!([[302.0, 0.14]]),
        "{theme}"
    );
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

#[test]
fn watch_sys_emits_and_unwatch_stops() {
    let mut serve = Serve::start(Env::new());
    serve.next();
    serve.send(r#"{"cmd":"watch","source":"sys"}"#);
    let (sys, _) = serve.until("sys");
    assert!(sys["cpu"].as_u64().is_some_and(|cpu| cpu <= 100), "{sys}");

    serve.send(r#"{"cmd":"unwatch","source":"sys"}"#);
    // Margen para una lectura que ya estaba en camino.
    let margin = Instant::now() + Duration::from_millis(2500);
    while let Some(left) = margin.checked_duration_since(Instant::now()) {
        let _ = serve.lines.recv_timeout(left);
    }
    let quiet = Instant::now() + Duration::from_secs(3);
    while let Some(left) = quiet.checked_duration_since(Instant::now()) {
        if let Ok(line) = serve.lines.recv_timeout(left) {
            let event: Value = serde_json::from_str(&line).unwrap();
            assert_ne!(event["ev"], "sys", "siguió llegando el uso: {event}");
        }
    }
    serve.close();
}

#[test]
fn night_without_tools_reports_error() {
    let empty = tempfile::tempdir().unwrap();
    let env = Env::from([(
        "PATH".to_string(),
        empty.path().to_string_lossy().into_owned(),
    )]);
    let mut serve = Serve::start(env);
    serve.next();
    serve.send(r#"{"cmd":"night","on":true,"warm":60}"#);
    let error = serve.next();
    assert_eq!(error["ev"], "error", "{error}");
    assert!(
        error["msg"].as_str().unwrap().contains("wlsunset"),
        "{error}"
    );
    // Después del error la luz cálida queda apagada, y la shell vuelve el ajuste.
    assert_eq!(
        serve.next(),
        serde_json::json!({"ev":"night","on":false,"tool":""})
    );
    serve.close();
}
