//! Los adaptadores dejan de escuchar cuando `emit` devuelve false, y le entregan el
//! estado después de cada evento aunque no haya cambiado.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::atomic::AtomicU32;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use smooty_core::compositor::{Env, State, hyprland, mango, niri, sway};

type WatchFn = fn(&Env, &AtomicU32, &mut dyn FnMut(State) -> bool) -> std::io::Result<()>;

/// Corre `watch` con un `emit` que pide seguir la primera vez y parar la segunda.
/// Devuelve cuántas veces se llamó a `emit`.
fn stops_on_second_emit(watch: WatchFn, env: Env) -> u32 {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut calls = 0;
        let result = watch(&env, &AtomicU32::new(5), &mut |_| {
            calls += 1;
            calls < 2
        });
        let _ = tx.send((result.map_err(|e| e.to_string()), calls));
    });
    let (result, calls) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("watch no terminó cuando emit devolvió false");
    assert_eq!(result, Ok(()));
    calls
}

/// Atiende cada conexión a `path` con `handle`, en su propio hilo.
fn listen(path: &Path, handle: fn(UnixStream)) {
    let listener = UnixListener::bind(path).unwrap();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let stream = stream.unwrap();
            thread::spawn(move || handle(stream));
        }
    });
}

/// Mantiene abierta la conexión hasta que la cierre el otro lado.
fn hold(stream: &mut UnixStream) {
    let _ = stream.read_to_end(&mut Vec::new());
}

#[test]
fn niri_stops_when_emit_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("niri.sock");
    listen(&path, |mut stream| {
        BufReader::new(&stream)
            .read_line(&mut String::new())
            .unwrap();
        stream.write_all(b"{\"Ok\":\"Handled\"}\n").unwrap();
        stream
            .write_all(include_str!("fixtures/niri/events.jsonl").as_bytes())
            .unwrap();
        hold(&mut stream);
    });
    let env = Env::from([("NIRI_SOCKET".into(), path.to_string_lossy().into())]);
    assert_eq!(stops_on_second_emit(niri::watch, env), 2);
}

#[test]
fn hyprland_stops_when_emit_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let sockets = dir.path().join("hypr/prueba");
    std::fs::create_dir_all(&sockets).unwrap();
    listen(&sockets.join(".socket.sock"), |mut stream| {
        let mut buf = [0; 256];
        let n = stream.read(&mut buf).unwrap();
        let reply = match &buf[..n] {
            b"j/monitors" => include_str!("fixtures/hyprland/monitors.json"),
            b"j/workspaces" => include_str!("fixtures/hyprland/workspaces.json"),
            _ => include_str!("fixtures/hyprland/activewindow.json"),
        };
        let _ = stream.write_all(reply.as_bytes());
    });
    // Un evento que no cambia nada igual vuelve a entregar el estado.
    listen(&sockets.join(".socket2.sock"), |mut stream| {
        stream.write_all(b"workspacev2>>1,1\n").unwrap();
        hold(&mut stream);
    });
    let env = Env::from([
        ("HYPRLAND_INSTANCE_SIGNATURE".into(), "prueba".into()),
        (
            "XDG_RUNTIME_DIR".into(),
            dir.path().to_string_lossy().into(),
        ),
    ]);
    assert_eq!(stops_on_second_emit(hyprland::watch, env), 2);
}

#[test]
fn sway_stops_when_emit_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sway.sock");
    listen(&path, |mut stream| {
        loop {
            let mut header = [0; 14];
            if stream.read_exact(&mut header).is_err() {
                return;
            }
            let len = u32::from_le_bytes(header[6..10].try_into().unwrap()) as usize;
            let kind = u32::from_le_bytes(header[10..].try_into().unwrap());
            stream.read_exact(&mut vec![0; len]).unwrap();
            let reply = match kind {
                1 => include_str!("fixtures/sway/workspaces.json"),
                4 => include_str!("fixtures/sway/tree.json"),
                _ => r#"{"success":true}"#,
            };
            stream.write_all(&sway::encode(kind, reply)).unwrap();
            if kind == 2 {
                // Un evento que no cambia nada igual vuelve a entregar el estado.
                stream.write_all(&sway::encode(0x8000_0000, "{}")).unwrap();
            }
        }
    });
    let env = Env::from([("SWAYSOCK".into(), path.to_string_lossy().into())]);
    assert_eq!(stops_on_second_emit(sway::watch, env), 2);
}

#[test]
fn mango_stops_when_emit_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mango.sock");
    listen(&path, |mut stream| {
        let mut command = String::new();
        BufReader::new(&stream).read_line(&mut command).unwrap();
        let reply = match command.trim() {
            "watch all-tags" => include_str!("fixtures/mango/tags.json"),
            "watch all-clients" => include_str!("fixtures/mango/clients.json"),
            _ => include_str!("fixtures/mango/monitors.json"),
        };
        // Dos veces: la segunda no cambia nada y llega después del primer estado completo.
        for _ in 0..2 {
            stream.write_all(reply.trim().as_bytes()).unwrap();
            stream.write_all(b"\n").unwrap();
        }
        hold(&mut stream);
    });
    let env = Env::from([(
        "MANGO_INSTANCE_SIGNATURE".into(),
        path.to_string_lossy().into(),
    )]);
    assert_eq!(stops_on_second_emit(mango::watch, env), 2);
}
