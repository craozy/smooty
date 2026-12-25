//! Programas externos como subprocesos, con tiempo límite.

use std::ffi::OsStr;
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

/// Cada cuánto se mira si el proceso terminó.
const POLL: Duration = Duration::from_millis(20);

/// Lee todo `pipe` en un hilo propio, para que un proceso que escribe mucho en una
/// tubería no se trabe esperando que alguien lea la otra.
fn drain(pipe: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        let _ = tx.send(buf);
    });
    rx
}

/// Lee `pipe` hasta el final (o hasta el primer error) y devuelve solo los últimos
/// `max` bytes.
pub fn tail(mut pipe: impl Read, max: usize) -> Vec<u8> {
    let mut kept = Vec::new();
    let mut chunk = [0; 1024];
    while let Ok(n @ 1..) = pipe.read(&mut chunk) {
        kept.extend_from_slice(&chunk[..n]);
        kept.drain(..kept.len().saturating_sub(max));
    }
    kept
}

fn timed_out(prog: &OsStr, timeout: Duration) -> io::Error {
    io::Error::new(
        ErrorKind::TimedOut,
        format!(
            "{} tardó más de {} ms",
            prog.to_string_lossy(),
            timeout.as_millis()
        ),
    )
}

/// Pone en cero `bytes` (una contraseña que ya se usó), para que no quede en la memoria
/// que se libera. `black_box` evita que el compilador saque la escritura por inútil.
pub fn wipe(bytes: &mut [u8]) {
    bytes.fill(0);
    std::hint::black_box(&*bytes);
}

/// Como `wipe`, para un texto: lo deja vacío con sus bytes en cero.
pub fn wipe_string(text: &mut String) {
    let mut bytes = std::mem::take(text).into_bytes();
    wipe(&mut bytes);
}

/// Escribe `input` en la entrada del proceso desde un hilo propio y la cierra: un
/// proceso que escribe antes de terminar de leer no se traba con las tuberías llenas.
/// La copia que se lleva el hilo (puede ser una contraseña) se pone en cero al terminar.
fn write_input(stdin: Option<ChildStdin>, input: &[u8]) {
    let Some(mut stdin) = stdin else { return };
    if input.is_empty() {
        return;
    }
    let mut input = input.to_vec();
    // Si el proceso no lee todo (o ya terminó), lo que sobra se descarta.
    thread::spawn(move || {
        let _ = stdin.write_all(&input);
        wipe(&mut input);
    });
}

/// Espera a que termine `child`. Si se pasa de `deadline`, se lo mata y el error es
/// `TimedOut`.
fn wait(
    child: &mut Child,
    prog: &OsStr,
    deadline: Instant,
    timeout: Duration,
) -> io::Result<ExitStatus> {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(POLL),
            result => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(result.err().unwrap_or_else(|| timed_out(prog, timeout)));
            }
        }
    }
}

fn failed(prog: &OsStr, status: ExitStatus) -> io::Error {
    io::Error::other(format!("{} terminó con {status}", prog.to_string_lossy()))
}

/// Lo que dejó un proceso: cómo salió, su stdout y su stderr.
pub struct Output {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Corre `prog` con `args` y `input` en su entrada, y devuelve cómo salió y lo que
/// escribió, salga con el código que salga. Si se pasa de `timeout`, se lo mata y el
/// error es `TimedOut`.
pub fn output(
    prog: impl AsRef<OsStr>,
    args: &[&str],
    input: &[u8],
    timeout: Duration,
) -> io::Result<Output> {
    let prog = prog.as_ref();
    let deadline = Instant::now() + timeout;
    let mut child = Command::new(prog)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    write_input(child.stdin.take(), input);
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let status = wait(&mut child, prog, deadline, timeout)?;
    let collect = |rx: Receiver<Vec<u8>>| {
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_| timed_out(prog, timeout))
    };
    Ok(Output {
        status,
        stdout: collect(stdout)?,
        stderr: collect(stderr)?,
    })
}

/// Corre `prog` con `args` y `input` en su entrada, y devuelve los bytes que escribió
/// en stdout si salió con 0. Si salió con otro código, el error trae su stderr. Si se
/// pasa de `timeout`, se lo mata y el error es `TimedOut`.
pub fn pipe(
    prog: impl AsRef<OsStr>,
    args: &[&str],
    input: &[u8],
    timeout: Duration,
) -> io::Result<Vec<u8>> {
    let prog = prog.as_ref();
    let deadline = Instant::now() + timeout;
    let mut child = Command::new(prog)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    write_input(child.stdin.take(), input);
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let status = wait(&mut child, prog, deadline, timeout)?;

    // Un nieto que heredó las tuberías puede tenerlas abiertas: tampoco se lo espera de más.
    let collect = |rx: Receiver<Vec<u8>>| {
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_| timed_out(prog, timeout))
    };
    let out = collect(stdout)?;
    if status.success() {
        return Ok(out);
    }
    let err = collect(stderr)?;
    let err = String::from_utf8_lossy(&err);
    let err = err.trim();
    Err(if err.is_empty() {
        failed(prog, status)
    } else {
        io::Error::other(err.to_string())
    })
}

/// Corre `prog` con `args`, sin entrada, y devuelve lo que escribió en stdout como
/// texto. Los errores son los de `pipe`.
pub fn run(prog: impl AsRef<OsStr>, args: &[&str], timeout: Duration) -> io::Result<String> {
    pipe(prog, args, b"", timeout).map(|out| String::from_utf8_lossy(&out).into_owned())
}

/// Corre `prog` con `args` y `input` en su entrada, sin mirar su salida. Espera solo
/// al proceso: `wl-copy`, por ejemplo, deja un hijo en segundo plano que se queda con
/// las tuberías. Si sale con otro código que 0 o se pasa de `timeout`, es un error.
pub fn feed(
    prog: impl AsRef<OsStr>,
    args: &[&str],
    input: &[u8],
    timeout: Duration,
) -> io::Result<()> {
    let prog = prog.as_ref();
    let deadline = Instant::now() + timeout;
    let mut child = Command::new(prog)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    write_input(child.stdin.take(), input);
    let status = wait(&mut child, prog, deadline, timeout)?;
    if status.success() {
        Ok(())
    } else {
        Err(failed(prog, status))
    }
}

/// Busca `prog` entre las carpetas de `path` (con el formato de `PATH`). Solo cuenta
/// un archivo con permiso de ejecución. Sin `path`, no lo encuentra.
pub fn which(prog: &str, path: Option<&str>) -> Option<PathBuf> {
    if prog.is_empty() || prog.contains('/') {
        return None;
    }
    std::env::split_paths(path?)
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join(prog))
        .find(|file| {
            file.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

/// Si `prog` está en el `PATH` de este proceso.
pub fn installed(prog: &str) -> bool {
    which(prog, std::env::var("PATH").ok().as_deref()).is_some()
}

/// Escribe el programa `path` con `text` (entero, con su `#!`) para las pruebas. Lo
/// escribe un subproceso: si lo abriera este proceso, un `fork` de otra prueba podría
/// heredar el archivo abierto y el programa fallaría al arrancar con "Text file busy".
#[cfg(test)]
pub(crate) fn write_program(path: &std::path::Path, text: &str) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn wipe_zeroes_every_byte() {
        let mut bytes = b"clave\n".to_vec();
        wipe(&mut bytes);
        assert_eq!(bytes, [0; 6]);
        let mut text = String::from("otra clave");
        wipe_string(&mut text);
        assert!(text.is_empty());
    }

    #[test]
    fn tail_keeps_only_the_end() {
        let long: Vec<u8> = (0..5000u32).map(|n| (n % 251) as u8).collect();
        assert_eq!(tail(&long[..], 4096), long[long.len() - 4096..]);
        assert_eq!(tail(&b"corto"[..], 4096), b"corto");
    }

    #[test]
    fn run_returns_stdout() {
        let out = run("sh", &["-c", "echo hola"], Duration::from_secs(1)).unwrap();
        assert_eq!(out, "hola\n");
    }

    #[test]
    fn run_reports_stderr() {
        let err = run(
            "sh",
            &["-c", "echo malo >&2; exit 3"],
            Duration::from_secs(1),
        )
        .unwrap_err();
        assert!(err.to_string().contains("malo"), "{err}");
    }

    #[test]
    fn run_times_out() {
        let start = Instant::now();
        let err = run("sleep", &["5"], Duration::from_millis(200)).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::TimedOut);
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "{:?}",
            start.elapsed()
        );
    }

    #[test]
    fn pipe_passes_stdin_and_returns_bytes() {
        let out = pipe(
            "sh",
            &["-c", "cat"],
            b"\x00\xffhola",
            Duration::from_secs(1),
        )
        .unwrap();
        assert_eq!(out, b"\x00\xffhola");
    }

    #[test]
    fn feed_does_not_wait_for_background_children() {
        let start = Instant::now();
        feed(
            "sh",
            &["-c", "cat >/dev/null; sleep 3 & exit 0"],
            b"hola",
            Duration::from_secs(1),
        )
        .unwrap();
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "{:?}",
            start.elapsed()
        );
    }

    #[test]
    fn feed_reports_status() {
        let err = feed("sh", &["-c", "exit 2"], b"", Duration::from_secs(1)).unwrap_err();
        assert!(err.to_string().contains("terminó"), "{err}");
    }

    #[test]
    fn which_finds_only_executables() {
        let dir = tempfile::tempdir().unwrap();
        for (name, mode) in [("a", 0o755), ("b", 0o644)] {
            let path = dir.path().join(name);
            fs::write(&path, "#!/bin/sh\n").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        }
        let path = dir.path().to_str().unwrap();
        assert_eq!(which("a", Some(path)), Some(dir.path().join("a")));
        assert_eq!(which("b", Some(path)), None);
        assert_eq!(which("a", None), None);
    }
}
