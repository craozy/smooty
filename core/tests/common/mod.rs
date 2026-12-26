//! Ayudas compartidas por las pruebas de `serve`.

#![allow(dead_code)]

use std::io::{BufReader, PipeWriter, Read, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
use smooty_core::compositor::{Env, sway};
use smooty_core::serve::serve;

/// Cuánto se espera, como mucho, cada evento.
pub const WAIT: Duration = Duration::from_secs(5);

/// Eventos que el núcleo emite al arrancar sin que nadie los pida.
pub const STARTUP: [&str; 11] = [
    "caps",
    "greeter",
    "binds",
    "display",
    "zen",
    "ruido",
    "ai_status",
    "ai_key",
    "pkg_helper",
    "upd_list",
    "power_profile",
];

/// Fuentes de los `error` que pueden llegar al arrancar (falta `busctl` o la sesión).
pub const STARTUP_ERRORS: [&str; 1] = ["logind"];

/// Si `event` es de los que llegan solos al arrancar.
pub fn is_startup(event: &Value) -> bool {
    let ev = event["ev"].as_str().unwrap_or_default();
    STARTUP.contains(&ev)
        || (ev == "error"
            && event["source"]
                .as_str()
                .is_some_and(|s| STARTUP_ERRORS.contains(&s)))
}

fn parse(line: &str) -> Value {
    serde_json::from_str(line).unwrap_or_else(|e| panic!("línea inválida {line:?}: {e}"))
}

/// Salida de `serve` que manda cada línea completa por un canal.
pub struct Lines {
    pub buf: Vec<u8>,
    pub tx: Sender<String>,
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
pub struct Serve {
    pub input: Option<PipeWriter>,
    pub lines: Receiver<String>,
    pub done: Receiver<()>,
    /// La raíz de mentira de la pantalla de inicio, si el test no puso una.
    root: Option<tempfile::TempDir>,
}

impl Serve {
    /// Sin `SMOOTY_ROOT` en `env`, le pone una carpeta temporal: así nunca se tocan
    /// `/var/lib/smooty/greeter` ni `/etc/greetd` de verdad.
    pub fn start(mut env: Env) -> Serve {
        let root = (!env.contains_key("SMOOTY_ROOT")).then(|| {
            let root = tempfile::tempdir().unwrap();
            env.insert(
                "SMOOTY_ROOT".to_string(),
                root.path().to_string_lossy().into_owned(),
            );
            root
        });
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
            root,
        }
    }

    pub fn send(&mut self, line: &str) {
        let input = self.input.as_mut().unwrap();
        writeln!(input, "{line}").unwrap();
    }

    /// El próximo evento, salteando los de arranque (ver [`is_startup`]).
    pub fn next(&self) -> Value {
        self.next_within(WAIT)
    }

    /// Como `next`, con otro límite (solo para no colgar la suite si algo falla).
    pub fn next_within(&self, limit: Duration) -> Value {
        self.idle(limit).expect("serve no emitió nada a tiempo")
    }

    /// El próximo evento que no sea de arranque, si llega antes de `limit`. Sirve para
    /// comprobar que no llega nada más.
    pub fn idle(&self, limit: Duration) -> Option<Value> {
        let deadline = Instant::now() + limit;
        loop {
            let left = deadline.checked_duration_since(Instant::now())?;
            let event = parse(&self.lines.recv_timeout(left).ok()?);
            if !is_startup(&event) {
                return Some(event);
            }
        }
    }

    /// Cualquier evento, también los de arranque.
    pub fn next_raw(&self) -> Value {
        parse(
            &self
                .lines
                .recv_timeout(WAIT)
                .expect("serve no emitió nada a tiempo"),
        )
    }

    /// Lee hasta el primer evento `ev` (aunque sea de arranque); devuelve también lo
    /// leído antes, sin los eventos de arranque.
    pub fn until(&self, ev: &str) -> (Value, Vec<Value>) {
        let mut before = Vec::new();
        loop {
            let event = self.next_raw();
            if event["ev"] == ev && !(ev == "error" && is_startup(&event)) {
                return (event, before);
            }
            if !is_startup(&event) {
                before.push(event);
            }
        }
    }

    /// Cierra la entrada, espera a que `serve` termine y devuelve las líneas que
    /// quedaban sin leer, sin los eventos de arranque.
    pub fn close(mut self) -> Vec<String> {
        drop(self.input.take());
        self.done
            .recv_timeout(WAIT)
            .expect("serve no terminó al cerrarse la entrada");
        self.lines
            .try_iter()
            .filter(|line| !is_startup(&parse(line)))
            .collect()
    }
}

/// Escribe el programa `path` con `text` (entero, con su `#!`). Lo escribe un subproceso:
/// si lo abriera este proceso, un `fork` de otra prueba podría heredar el archivo abierto y
/// el programa fallaría al arrancar con "Text file busy".
pub fn write_program(path: &Path, text: &str) {
    let mut child = Command::new("sh")
        .args([
            "-c",
            "cat > \"$0.new\" && chmod 755 \"$0.new\" && mv \"$0.new\" \"$0\"",
        ])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
}

/// Para las pruebas con `/usr/bin` en el `PATH`: el núcleo pregunta al arrancar por la
/// clave de la IA y por Ollama. Deja en `bin` un `secret-tool` sin claves y, con `curl`,
/// un `curl` que no encuentra a nadie, así no se tocan el llavero ni un Ollama de verdad.
pub fn no_ai(bin: &Path, curl: bool) {
    write_program(&bin.join("secret-tool"), "#!/bin/sh\nexit 1\n");
    if curl {
        write_program(
            &bin.join("curl"),
            "#!/bin/sh\necho 'curl: (7) Failed to connect' >&2\nexit 7\n",
        );
    }
}

/// Lo que recibió un Sway de mentira: `(tipo, contenido)` de cada mensaje, en orden.
pub type SwayLog = Arc<Mutex<Vec<(u32, String)>>>;

/// Respuestas de fábrica del Sway de mentira: la suscripción se acepta, no hay espacios
/// ni salidas ni teclados, y cualquier otro pedido sale bien.
const SWAY_DEFAULTS: [(u32, &str); 5] = [
    (1, "[]"),
    (2, r#"{"success":true}"#),
    (3, "[]"),
    (4, r#"{"type":"root","nodes":[]}"#),
    (100, "[]"),
];

/// Sway de mentira en `<dir>/sway.sock`: contesta cada mensaje con lo que diga
/// `replies` para su tipo (o lo de fábrica; `[{"success":true}]` si no hay nada) y lo
/// anota en el registro antes de contestar. Nunca manda eventos.
pub fn fake_sway(replies: &[(u32, &str)]) -> (tempfile::TempDir, Env, SwayLog) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sway.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let mut table: Vec<(u32, String)> = replies
        .iter()
        .map(|(kind, reply)| (*kind, reply.to_string()))
        .collect();
    for (kind, reply) in SWAY_DEFAULTS {
        if !table.iter().any(|(k, _)| *k == kind) {
            table.push((kind, reply.to_string()));
        }
    }
    let table = Arc::new(table);
    let log = SwayLog::default();
    {
        let log = log.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let (log, table) = (log.clone(), table.clone());
                thread::spawn(move || {
                    loop {
                        let mut header = [0; 14];
                        if stream.read_exact(&mut header).is_err() {
                            return;
                        }
                        let len = u32::from_le_bytes(header[6..10].try_into().unwrap());
                        let kind = u32::from_le_bytes(header[10..].try_into().unwrap());
                        let mut payload = vec![0; len as usize];
                        if stream.read_exact(&mut payload).is_err() {
                            return;
                        }
                        let payload = String::from_utf8_lossy(&payload).into_owned();
                        log.lock().unwrap().push((kind, payload));
                        let reply = table
                            .iter()
                            .find(|(k, _)| *k == kind)
                            .map_or(r#"[{"success":true}]"#, |(_, r)| r.as_str());
                        if stream.write_all(&sway::encode(kind, reply)).is_err() {
                            return;
                        }
                    }
                });
            }
        });
    }
    let env = Env::from([("SWAYSOCK".to_string(), path.to_string_lossy().into_owned())]);
    (dir, env, log)
}

/// Los comandos (`RUN_COMMAND`) que recibió el Sway de mentira, en orden.
pub fn sway_commands(log: &SwayLog) -> Vec<String> {
    log.lock()
        .unwrap()
        .iter()
        .filter(|(kind, _)| *kind == 0)
        .map(|(_, payload)| payload.clone())
        .collect()
}
