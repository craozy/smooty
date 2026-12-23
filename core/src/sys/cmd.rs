//! Programas externos como subprocesos, con tiempo límite.

use std::ffi::OsStr;
use std::io::{self, ErrorKind, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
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

/// Corre `prog` con `args` y devuelve lo que escribió en stdout si salió con 0. Si
/// salió con otro código, el error trae su stderr. Si se pasa de `timeout`, se lo
/// mata y el error es `TimedOut`.
pub fn run(prog: impl AsRef<OsStr>, args: &[&str], timeout: Duration) -> io::Result<String> {
    let prog = prog.as_ref();
    let deadline = Instant::now() + timeout;
    let mut child = Command::new(prog)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());

    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => thread::sleep(POLL),
            result => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(result.err().unwrap_or_else(|| timed_out(prog, timeout)));
            }
        }
    };

    // Un nieto que heredó las tuberías puede tenerlas abiertas: tampoco se lo espera de más.
    let collect = |rx: Receiver<Vec<u8>>| {
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map(|buf| String::from_utf8_lossy(&buf).into_owned())
            .map_err(|_| timed_out(prog, timeout))
    };
    let out = collect(stdout)?;
    if status.success() {
        return Ok(out);
    }
    let err = collect(stderr)?;
    let err = err.trim();
    Err(io::Error::other(if err.is_empty() {
        format!("{} terminó con {status}", prog.to_string_lossy())
    } else {
        err.to_string()
    }))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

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
