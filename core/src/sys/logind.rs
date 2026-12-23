//! Bloquear con logind (`Lock`) y antes de suspender (`PrepareForSleep`).
//!
//! Las señales se escuchan con `gdbus monitor`: `busctl monitor` pide ser root en el bus
//! del sistema. La suspensión se frena con un inhibidor de espera (`systemd-inhibit`)
//! que se suelta cuando la shell ya bloqueó.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::compositor::Env;
use crate::proto::Event;
use crate::sys::cmd;
use crate::sys::pidfile::{self, Tracked};

/// `source` de los errores de este trabajador.
const SOURCE: &str = "logind";

/// Cuánto, como mucho, se frena la suspensión esperando a que la shell bloquee.
const HOLD: Duration = Duration::from_secs(4);

/// Cuánto se espera que un programa termine con `TERM` antes de matarlo.
const STOP_WAIT: Duration = Duration::from_secs(1);

/// Cuánto del final del stderr del inhibidor se guarda.
const STDERR_MAX: usize = 4096;

/// Pedidos para el trabajador de logind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogindMsg {
    /// La shell ya bloqueó: se suelta el inhibidor y se suspende.
    SleepReady,
}

/// Lo que avisa logind y nos interesa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Lock,
    /// `true` antes de suspender, `false` al despertar.
    Sleep(bool),
}

/// La ruta D-Bus de la sesión `id`, con el escape de logind: cada byte que no es letra
/// ni número, y un número al principio, va como `_xx`.
pub fn session_path(id: &str) -> String {
    let mut path = String::from("/org/freedesktop/login1/session/");
    for (i, byte) in id.bytes().enumerate() {
        if byte.is_ascii_alphabetic() || (i > 0 && byte.is_ascii_digit()) {
            path.push(char::from(byte));
        } else {
            path.push_str(&format!("_{byte:02x}"));
        }
    }
    path
}

/// Lee una línea de `gdbus monitor` (`<ruta>: <interfaz>.<señal> <argumentos>`).
/// `session` es la ruta de la sesión propia: el `Lock` de otra no cuenta.
pub fn parse(line: &str, session: &str) -> Option<Signal> {
    let (path, signal) = line.split_once(": ")?;
    let (name, args) = signal.split_once(' ')?;
    match (name, args) {
        ("org.freedesktop.login1.Session.Lock", _) if path == session => Some(Signal::Lock),
        ("org.freedesktop.login1.Manager.PrepareForSleep", "(true,)") => Some(Signal::Sleep(true)),
        ("org.freedesktop.login1.Manager.PrepareForSleep", "(false,)") => {
            Some(Signal::Sleep(false))
        }
        _ => None,
    }
}

/// Lo que le llega al trabajador, de la shell o de logind.
enum Input {
    Msg(LogindMsg),
    Line(String),
    /// `gdbus` cerró su salida.
    Deaf,
    /// El inhibidor con este pid cerró su stderr (terminó), y lo último que dijo.
    InhibitorGone(u32, String),
    /// Se soltó el `Sender` de los pedidos.
    Closed,
}

/// Arranca `command` anotando su pid como `name`, después de cerrar el que haya dejado
/// un núcleo anterior.
fn start(
    env: &Env,
    name: &str,
    command: &mut Command,
    (stdout, stderr): (Stdio, Stdio),
) -> Result<Tracked, String> {
    let prog = command.get_program().to_string_lossy().into_owned();
    let path = env.get("PATH").map(String::as_str);
    let found = cmd::which(&prog, path).ok_or_else(|| format!("no está instalado {prog}"))?;
    let file: Option<PathBuf> = pidfile::path(env, name);
    if let Some(file) = &file {
        pidfile::reap(file, &[&prog], "TERM", STOP_WAIT);
    }
    let mut real = Command::new(found);
    real.args(command.get_args())
        .env("PATH", path.unwrap_or_default())
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr);
    Tracked::spawn(&mut real, file).map_err(|e| format!("no se pudo arrancar {prog}: {e}"))
}

/// Le pide a `child` que termine y lo espera; si no, `Tracked` lo mata.
fn stop(mut child: Tracked) {
    if matches!(child.child().try_wait(), Ok(None)) {
        pidfile::signal(child.id(), "TERM");
        let limit = Instant::now() + STOP_WAIT;
        while matches!(child.child().try_wait(), Ok(None)) && Instant::now() < limit {
            thread::sleep(Duration::from_millis(20));
        }
    }
}

/// El inhibidor de espera: mientras vive, logind demora la suspensión. Arrancar no
/// alcanza (logind o polkit pueden negarlo): se avisa por `tx` cuando termina, con lo
/// que escribió en stderr.
fn inhibit(env: &Env, tx: &Sender<Input>) -> Result<Tracked, String> {
    let mut command = Command::new("systemd-inhibit");
    command.args([
        "--what=sleep",
        "--mode=delay",
        "--who=Smooty",
        "--why=Bloquear antes de suspender",
        "sleep",
        "infinity",
    ]);
    let stdio = (Stdio::null(), Stdio::piped());
    let mut child = start(env, "inhibit", &mut command, stdio)?;
    let (pid, err, tx) = (child.id(), child.child().stderr.take(), tx.clone());
    thread::spawn(move || {
        let end = err.map(|err| cmd::tail(err, STDERR_MAX));
        let end = String::from_utf8_lossy(&end.unwrap_or_default())
            .trim()
            .to_string();
        let _ = tx.send(Input::InhibitorGone(pid, end));
    });
    Ok(child)
}

/// Pasa al canal del trabajador las líneas de `gdbus` y los pedidos.
fn forward(out: Option<ChildStdout>, rx: Receiver<LogindMsg>, tx: Sender<Input>) {
    let lines = tx.clone();
    thread::spawn(move || {
        if let Some(out) = out {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let _ = lines.send(Input::Line(line));
            }
        }
        let _ = lines.send(Input::Deaf);
    });
    thread::spawn(move || {
        for msg in rx {
            let _ = tx.send(Input::Msg(msg));
        }
        let _ = tx.send(Input::Closed);
    });
}

/// `gdbus` escuchando a logind, y la ruta de la sesión propia.
fn listen(env: &Env) -> Result<(Tracked, String), String> {
    let session = env
        .get("XDG_SESSION_ID")
        .filter(|id| !id.is_empty())
        .ok_or("falta XDG_SESSION_ID")?;
    let mut command = Command::new("gdbus");
    command.args(["monitor", "--system", "--dest", "org.freedesktop.login1"]);
    let stdio = (Stdio::piped(), Stdio::null());
    let listener = start(env, "logind", &mut command, stdio)?;
    Ok((listener, session_path(session)))
}

/// Atiende los pedidos hasta que se suelta el `Sender`.
pub fn worker(env: Env, rx: Receiver<LogindMsg>, emit: &dyn Fn(Event)) {
    let report = |msg: String| emit(Event::error_from(SOURCE, msg));
    let (mut listener, session) = match listen(&env) {
        Ok(listening) => listening,
        Err(msg) => {
            report(msg);
            for _msg in rx {}
            return;
        }
    };
    let (tx, inputs) = mpsc::channel();
    let events = tx.clone();
    let take = || inhibit(&env, &events).map_err(report).ok();
    let mut inhibitor = take();
    // Hasta cuándo se frena la suspensión en curso, si hay una.
    let mut deadline: Option<Instant> = None;
    forward(listener.child().stdout.take(), rx, tx);
    loop {
        let input = match deadline {
            Some(at) => inputs.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => inputs.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match input {
            Ok(Input::Line(line)) => match parse(&line, &session) {
                Some(Signal::Lock) => emit(Event::Logind {
                    event: "lock".into(),
                }),
                Some(Signal::Sleep(true)) => {
                    deadline = Some(Instant::now() + HOLD);
                    emit(Event::Logind {
                        event: "sleep".into(),
                    });
                }
                Some(Signal::Sleep(false)) => {
                    deadline = None;
                    if inhibitor.is_none() {
                        inhibitor = take();
                    }
                    emit(Event::Logind {
                        event: "wake".into(),
                    });
                }
                None => {}
            },
            // La shell ya bloqueó, o se acabó el plazo.
            Ok(Input::Msg(LogindMsg::SleepReady)) | Err(RecvTimeoutError::Timeout) => {
                if deadline.take().is_some()
                    && let Some(child) = inhibitor.take()
                {
                    stop(child);
                }
            }
            // Sin escuchar a logind, el inhibidor solo demoraría cada suspensión.
            Ok(Input::Deaf) => {
                report("se dejó de escuchar a logind".into());
                deadline = None;
                if let Some(child) = inhibitor.take() {
                    stop(child);
                }
            }
            // Si es el que está tomado, terminó solo: los que soltamos ya no están. Se
            // vuelve a tomar al despertar.
            Ok(Input::InhibitorGone(pid, said)) => {
                if let Some(child) = inhibitor.take_if(|child| child.id() == pid) {
                    stop(child);
                    let said = if said.is_empty() {
                        String::new()
                    } else {
                        format!(": {said}")
                    };
                    report(format!("systemd-inhibit terminó{said}"));
                }
            }
            Ok(Input::Closed) | Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    if let Some(child) = inhibitor {
        stop(child);
    }
    stop(listener);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys::pidfile;
    use std::fs;
    use std::path::Path;
    use std::process::Command;
    use std::sync::mpsc::{self, Sender};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    const SESSION: &str = "/org/freedesktop/login1/session/_32";
    const LOCK: &str =
        "/org/freedesktop/login1/session/_32: org.freedesktop.login1.Session.Lock ()";
    const SLEEP: &str =
        "/org/freedesktop/login1: org.freedesktop.login1.Manager.PrepareForSleep (true,)";
    const WAKE: &str =
        "/org/freedesktop/login1: org.freedesktop.login1.Manager.PrepareForSleep (false,)";

    #[test]
    fn session_path_escapes() {
        assert_eq!(session_path("2"), SESSION);
        assert_eq!(session_path("c1"), "/org/freedesktop/login1/session/c1");
        assert_eq!(session_path("12"), "/org/freedesktop/login1/session/_312");
        assert_eq!(
            session_path("a-b_"),
            "/org/freedesktop/login1/session/a_2db_5f"
        );
    }

    #[test]
    fn parse_lock_only_for_this_session() {
        assert_eq!(parse(LOCK, SESSION), Some(Signal::Lock));
        assert_eq!(parse(LOCK, &session_path("3")), None);
        let unlock = LOCK.replace("Session.Lock", "Session.Unlock");
        assert_eq!(parse(&unlock, SESSION), None);
    }

    #[test]
    fn parse_prepare_for_sleep() {
        assert_eq!(parse(SLEEP, SESSION), Some(Signal::Sleep(true)));
        assert_eq!(parse(WAKE, SESSION), Some(Signal::Sleep(false)));
        for other in [
            "Monitoring signals from all objects owned by org.freedesktop.login1",
            "The name org.freedesktop.login1 is owned by :1.1",
            "/org/freedesktop/login1: org.freedesktop.login1.Manager.PrepareForShutdown (true,)",
            "",
        ] {
            assert_eq!(parse(other, SESSION), None, "{other}");
        }
    }

    /// Crea un script ejecutable. Lo escribe un subproceso: si lo escribiera este
    /// proceso, un `fork` de otro test podría heredar el archivo abierto y el script
    /// fallaría al arrancar con "Text file busy".
    fn script(dir: &Path, name: &str, body: &str) {
        let status = Command::new("sh")
            .args([
                "-c",
                "printf '#!/bin/sh\\n%s\\n' \"$1\" > \"$0\" && chmod +x \"$0\"",
            ])
            .arg(dir.join(name))
            .arg(body)
            .status()
            .unwrap();
        assert!(status.success());
    }

    /// El trabajador corriendo con un `gdbus` y un `systemd-inhibit` de mentira. El
    /// `gdbus` imprime lo que se le deje en `say`; cada inhibidor anota su pid y sus
    /// argumentos en `taken`.
    struct Fake {
        dir: tempfile::TempDir,
        tx: Option<Sender<LogindMsg>>,
        events: Receiver<Event>,
        worker: Option<JoinHandle<()>>,
    }

    impl Fake {
        fn start() -> Fake {
            Fake::with_inhibitor("exec sleep 30")
        }

        /// Como `start`, con lo que hace cada inhibidor después de anotarse.
        fn with_inhibitor(then: &str) -> Fake {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().display();
            script(
                dir.path(),
                "gdbus",
                &format!(
                    "echo \"$@\" > {root}/args\n\
                     while [ -d {root} ]; do\n\
                     if mv {root}/say {root}/said 2>/dev/null; then cat {root}/said; fi\n\
                     sleep 0.02\n\
                     done"
                ),
            );
            script(
                dir.path(),
                "systemd-inhibit",
                &format!("echo \"$$ $*\" >> {root}/taken\n{then}"),
            );
            Fake::run(dir)
        }

        fn run(dir: tempfile::TempDir) -> Fake {
            let root = dir.path().display();
            let env = Env::from([
                ("PATH".to_string(), format!("{root}:/usr/bin:/bin")),
                ("XDG_SESSION_ID".to_string(), "2".to_string()),
                ("XDG_RUNTIME_DIR".to_string(), root.to_string()),
            ]);
            let (tx, rx) = mpsc::channel();
            let (emit, events) = mpsc::channel();
            let worker = thread::spawn(move || {
                super::worker(env, rx, &|e| {
                    let _ = emit.send(e);
                });
            });
            Fake {
                dir,
                tx: Some(tx),
                events,
                worker: Some(worker),
            }
        }

        fn say(&self, line: &str) {
            let tmp = self.dir.path().join("say.tmp");
            fs::write(&tmp, format!("{line}\n")).unwrap();
            fs::rename(tmp, self.dir.path().join("say")).unwrap();
        }

        fn event(&self) -> Event {
            self.events.recv_timeout(Duration::from_secs(3)).unwrap()
        }

        /// Espera al inhibidor número `n` (desde 1) y devuelve su pid.
        fn inhibitor(&self, n: usize) -> u32 {
            let limit = Instant::now() + Duration::from_secs(3);
            loop {
                let text = fs::read_to_string(self.dir.path().join("taken")).unwrap_or_default();
                if let Some(line) = text.lines().nth(n - 1) {
                    return line.split(' ').next().unwrap().parse().unwrap();
                }
                assert!(Instant::now() < limit, "no se tomó el inhibidor {n}");
                thread::sleep(Duration::from_millis(10));
            }
        }

        fn close(&mut self) {
            drop(self.tx.take());
            if let Some(worker) = self.worker.take() {
                worker.join().unwrap();
            }
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            self.close();
        }
    }

    /// Cuánto tarda en terminar `pid`, como mucho `limit`.
    fn ends_within(pid: u32, limit: Duration) -> Option<Duration> {
        let start = Instant::now();
        while pidfile::alive(pid) {
            if start.elapsed() > limit {
                return None;
            }
            thread::sleep(Duration::from_millis(10));
        }
        Some(start.elapsed())
    }

    fn logind(event: &str) -> Event {
        Event::Logind {
            event: event.into(),
        }
    }

    #[test]
    fn worker_releases_on_ready_or_timeout() {
        let fake = Fake::start();
        let first = fake.inhibitor(1);
        let taken = fs::read_to_string(fake.dir.path().join("taken")).unwrap();
        assert_eq!(
            taken.trim_end().split_once(' ').unwrap().1,
            "--what=sleep --mode=delay --who=Smooty --why=Bloquear antes de suspender sleep infinity"
        );

        // Sin `sleep_ready` se suelta solo, a los 4 s.
        fake.say(SLEEP);
        assert_eq!(fake.event(), logind("sleep"));
        let took = ends_within(first, Duration::from_secs(5)).expect("no se soltó");
        assert!(took > Duration::from_secs(3), "{took:?}");

        // Al despertar se vuelve a tomar.
        fake.say(WAKE);
        assert_eq!(fake.event(), logind("wake"));
        let second = fake.inhibitor(2);
        assert!(pidfile::alive(second));

        // Con `sleep_ready` se suelta enseguida.
        fake.say(SLEEP);
        assert_eq!(fake.event(), logind("sleep"));
        assert!(pidfile::alive(second));
        fake.tx
            .as_ref()
            .unwrap()
            .send(LogindMsg::SleepReady)
            .unwrap();
        assert!(
            ends_within(second, Duration::from_secs(2)).is_some(),
            "no se soltó con sleep_ready"
        );
    }

    #[test]
    fn worker_locks_ignores_stray_ready_and_closes() {
        let mut fake = Fake::start();
        let pid = fake.inhibitor(1);
        fake.say(LOCK);
        assert_eq!(fake.event(), logind("lock"));
        let args = fs::read_to_string(fake.dir.path().join("args")).unwrap();
        assert_eq!(
            args.trim_end(),
            "monitor --system --dest org.freedesktop.login1"
        );

        // Sin una suspensión pendiente, `sleep_ready` no suelta nada.
        fake.tx
            .as_ref()
            .unwrap()
            .send(LogindMsg::SleepReady)
            .unwrap();
        assert_eq!(ends_within(pid, Duration::from_millis(300)), None);

        let listener: u32 = fs::read_to_string(fake.dir.path().join("smooty/logind.pid"))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        fake.close();
        assert!(!pidfile::alive(pid) && !pidfile::alive(listener));
        assert!(!fake.dir.path().join("smooty/inhibit.pid").exists());
        assert!(!fake.dir.path().join("smooty/logind.pid").exists());
    }

    #[test]
    fn worker_reports_a_failed_inhibitor_and_takes_it_again_on_wake() {
        let fake = Fake::with_inhibitor("echo 'Failed to inhibit: Access denied' >&2\nexit 1");
        let failed = Event::error_from(
            "logind",
            "systemd-inhibit terminó: Failed to inhibit: Access denied",
        );
        assert_eq!(fake.event(), failed);

        // Sigue escuchando, y al despertar lo vuelve a intentar.
        fake.say(WAKE);
        assert_eq!(fake.event(), logind("wake"));
        fake.inhibitor(2);
        assert_eq!(fake.event(), failed);
    }

    #[test]
    fn worker_releases_the_inhibitor_when_listening_stops() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().display();
        // Se va recién cuando el inhibidor ya está tomado.
        script(
            dir.path(),
            "gdbus",
            &format!("while [ ! -s {root}/taken ]; do sleep 0.02; done\nexit 1"),
        );
        script(
            dir.path(),
            "systemd-inhibit",
            &format!("echo \"$$\" >> {root}/taken\nexec sleep 30"),
        );
        let fake = Fake::run(dir);
        let pid = fake.inhibitor(1);
        assert_eq!(
            fake.event(),
            Event::error_from("logind", "se dejó de escuchar a logind")
        );
        assert!(
            ends_within(pid, Duration::from_secs(2)).is_some(),
            "el inhibidor sigue tomado"
        );
    }

    #[test]
    fn worker_without_session_or_gdbus_reports_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_str().unwrap().to_string();
        let session = ("XDG_SESSION_ID".to_string(), "2".to_string());
        for (env, msg) in [
            (
                Env::from([("PATH".to_string(), path.clone()), session]),
                "no está instalado gdbus",
            ),
            (
                Env::from([("PATH".to_string(), "/usr/bin:/bin".to_string())]),
                "falta XDG_SESSION_ID",
            ),
        ] {
            let (tx, rx) = mpsc::channel();
            tx.send(LogindMsg::SleepReady).unwrap();
            drop(tx);
            let events = std::cell::RefCell::new(Vec::new());
            super::worker(env, rx, &|e| events.borrow_mut().push(e));
            assert_eq!(events.into_inner(), [Event::error_from("logind", msg)]);
        }
    }
}
