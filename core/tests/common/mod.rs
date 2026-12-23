//! Ayudas compartidas por las pruebas de `serve`.

#![allow(dead_code)]

use std::io::{BufReader, PipeWriter, Write};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use serde_json::Value;
use smooty_core::compositor::Env;
use smooty_core::serve::serve;

/// Cuánto se espera, como mucho, cada evento.
pub const WAIT: Duration = Duration::from_secs(5);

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
}

impl Serve {
    pub fn start(env: Env) -> Serve {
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

    pub fn send(&mut self, line: &str) {
        let input = self.input.as_mut().unwrap();
        writeln!(input, "{line}").unwrap();
    }

    pub fn next(&self) -> Value {
        self.next_within(WAIT)
    }

    /// Como `next`, con otro límite (solo para no colgar la suite si algo falla).
    pub fn next_within(&self, limit: Duration) -> Value {
        let line = self
            .lines
            .recv_timeout(limit)
            .expect("serve no emitió nada a tiempo");
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("línea inválida {line:?}: {e}"))
    }

    /// Lee hasta el primer evento `ev`; devuelve también todo lo leído antes.
    pub fn until(&self, ev: &str) -> (Value, Vec<Value>) {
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
    pub fn close(mut self) -> Vec<String> {
        drop(self.input.take());
        self.done
            .recv_timeout(WAIT)
            .expect("serve no terminó al cerrarse la entrada");
        self.lines.try_iter().collect()
    }
}
