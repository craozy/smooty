//! Reducción de ruido del micrófono con un `pipewire` propio: un `filter-chain` con el
//! plugin rnnoise que crea la entrada "Micrófono sin ruido". Es un proceso aparte del
//! PipeWire de la persona, y apagarlo es cerrarlo.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use crate::compositor::Env;
use crate::proto::Event;
use crate::sys::{cmd, pidfile};

/// Nombre del pid anotado y fuente de los errores.
const SOURCE: &str = "ruido";

/// El plugin que trae `noise-suppression-for-voice`.
const PLUGIN: &str = "librnnoise_ladspa.so";

/// Dónde se busca el plugin.
const DIRS: [&str; 3] = [
    "/usr/lib/ladspa",
    "/usr/lib64/ladspa",
    "/usr/local/lib/ladspa",
];

/// Así se reconoce nuestro `pipewire` en su línea de comando: termina en esta ruta.
const CONF: &str = "smooty/ruido.conf";

/// Nombre de la entrada filtrada.
const NODE: &str = "smooty-sin-ruido";

/// Cada cuánto se mira si el filtro sigue vivo.
const POLL: Duration = Duration::from_millis(100);

/// Cuánto se le da al filtro para crear la entrada antes de ponerla por defecto.
const DEFAULT_DELAY: Duration = Duration::from_millis(500);

/// Cuánto se espera a que el filtro termine con `TERM`.
const STOP_WAIT: Duration = Duration::from_secs(1);

/// Cuánto se espera a `pactl`.
const PACTL_WAIT: Duration = Duration::from_secs(2);

/// Cuánto se espera el stderr de un filtro que se cerró, y cuánto de su final se guarda.
const STDERR_WAIT: Duration = Duration::from_millis(200);
const STDERR_MAX: usize = 4096;

/// Pedidos para el trabajador del filtro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuidoMsg {
    Set(bool),
}

/// El plugin rnnoise, en la primera carpeta de `dirs` que lo tenga.
pub fn plugin(dirs: &[&Path]) -> Option<PathBuf> {
    dirs.iter()
        .map(|dir| dir.join(PLUGIN))
        .find(|file| file.is_file())
}

/// El plugin instalado en este equipo.
pub(crate) fn installed_plugin() -> Option<PathBuf> {
    plugin(&DIRS.map(Path::new))
}

/// Configuración del `pipewire` que corre el filtro, con el plugin que está en `plugin`.
// A verificar en la PC de la persona: que PipeWire la cargue y aparezca la entrada.
pub fn conf(plugin: &Path) -> String {
    let plugin = plugin.display();
    format!(
        r#"# Generado por Smooty.
context.spa-libs = {{
    audio.convert.* = audioconvert/libspa-audioconvert
    support.*       = support/libspa-support
}}

context.modules = [
    {{ name = libpipewire-module-rt
        args = {{ nice.level = -11 }}
        flags = [ ifexists nofail ]
    }}
    {{ name = libpipewire-module-protocol-native }}
    {{ name = libpipewire-module-client-node }}
    {{ name = libpipewire-module-adapter }}
    {{ name = libpipewire-module-filter-chain
        args = {{
            node.description = "Micrófono sin ruido"
            media.name = "Micrófono sin ruido"
            filter.graph = {{
                nodes = [
                    {{
                        type = ladspa
                        name = rnnoise
                        plugin = "{plugin}"
                        label = noise_suppressor_mono
                        control = {{ "VAD Threshold (%)" = 50.0 }}
                    }}
                ]
            }}
            audio.rate = 48000
            audio.position = [ MONO ]
            capture.props = {{
                node.name = "capture.{NODE}"
                node.passive = true
            }}
            playback.props = {{
                node.name = "{NODE}"
                node.description = "Micrófono sin ruido"
                media.class = Audio/Source
            }}
        }}
    }}
]
"#
    )
}

/// El `pipewire` del filtro mientras corre. Al soltarlo se lo mata.
struct Filter {
    process: pidfile::Tracked,
    stderr: Receiver<Vec<u8>>,
    /// Cuándo poner la entrada filtrada por defecto, si todavía no se hizo.
    default_at: Option<Instant>,
}

impl Filter {
    fn start(env: &Env, plugin: &Path) -> Result<Filter, String> {
        let file = env
            .get("XDG_RUNTIME_DIR")
            .filter(|dir| !dir.is_empty())
            .map(|dir| Path::new(dir).join(CONF))
            .ok_or("falta XDG_RUNTIME_DIR")?;
        let pipewire = which(env, "pipewire").ok_or("no está instalado pipewire")?;
        file.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&file, conf(plugin)))
            .map_err(|e| format!("no se pudo escribir {}: {e}", file.display()))?;
        let mut command = Command::new(pipewire);
        command
            .arg("-c")
            .arg(&file)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let mut process = pidfile::Tracked::spawn(&mut command, pidfile::path(env, SOURCE))
            .map_err(|e| format!("no se pudo arrancar el filtro de ruido: {e}"))?;
        // El stderr se lee siempre: con la tubería llena, el filtro se trabaría.
        let pipe = process.child().stderr.take();
        let (tx, stderr) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(
                pipe.map(|pipe| cmd::tail(pipe, STDERR_MAX))
                    .unwrap_or_default(),
            );
        });
        Ok(Filter {
            process,
            stderr,
            default_at: Some(Instant::now() + DEFAULT_DELAY),
        })
    }

    /// Cómo terminó, si ya no está corriendo.
    fn exited(&mut self) -> Option<ExitStatus> {
        self.process.child().try_wait().ok().flatten()
    }

    /// Por qué se cerró solo: su estado y la última línea que dejó en stderr.
    fn death(&self, status: ExitStatus) -> String {
        let err = self.stderr.recv_timeout(STDERR_WAIT).unwrap_or_default();
        let err = String::from_utf8_lossy(&err);
        let msg = format!("el filtro de ruido se cerró solo ({status})");
        match err.trim().lines().last() {
            Some(line) => format!("{msg}: {line}"),
            None => msg,
        }
    }

    /// Le pide que termine y lo espera; si no alcanza, al soltarlo se lo mata.
    fn stop(mut self) {
        pidfile::signal(self.process.id(), "TERM");
        let limit = Instant::now() + STOP_WAIT;
        while self.exited().is_none() && Instant::now() < limit {
            thread::sleep(Duration::from_millis(20));
        }
    }
}

fn which(env: &Env, prog: &str) -> Option<PathBuf> {
    cmd::which(prog, env.get("PATH").map(String::as_str))
}

/// Pone la entrada filtrada como micrófono por defecto.
fn make_default(env: &Env) -> Result<(), String> {
    let pactl = which(env, "pactl").ok_or("no está instalado pactl")?;
    cmd::run(pactl, &["set-default-source", NODE], PACTL_WAIT)
        .map(drop)
        .map_err(|e| format!("no se pudo poner el micrófono sin ruido por defecto: {e}"))
}

/// Cierra el filtro que dejó un núcleo anterior. Se mira la línea de comando además del
/// nombre: el pid anotado podría ser ahora el del PipeWire de la persona.
fn reap(file: &Path) {
    let ours = fs::read_to_string(file)
        .ok()
        .and_then(|text| text.trim().parse::<u32>().ok())
        .and_then(|pid| fs::read(format!("/proc/{pid}/cmdline")).ok())
        .is_some_and(|line| String::from_utf8_lossy(&line).contains(CONF));
    if ours {
        pidfile::reap(file, &["pipewire"], "TERM", STOP_WAIT);
    } else {
        pidfile::clear(file);
    }
}

/// Atiende los pedidos hasta que se suelta el `Sender`, y entonces cierra el filtro.
pub fn worker(env: Env, rx: Receiver<RuidoMsg>, emit: &dyn Fn(Event)) {
    run(&env, &rx, emit, &DIRS.map(Path::new));
}

/// Como `worker`, buscando el plugin en `dirs`.
fn run(env: &Env, rx: &Receiver<RuidoMsg>, emit: &dyn Fn(Event), dirs: &[&Path]) {
    let state = |on| Event::Ruido {
        available: plugin(dirs).is_some(),
        on,
    };
    let error = |msg: String| emit(Event::error_from(SOURCE, msg));
    if let Some(file) = pidfile::path(env, SOURCE) {
        reap(&file);
    }
    emit(state(false));
    let mut filter: Option<Filter> = None;
    loop {
        match rx.recv_timeout(POLL) {
            Ok(RuidoMsg::Set(true)) if filter.is_some() => emit(state(true)),
            Ok(RuidoMsg::Set(true)) => match plugin(dirs) {
                None => error("hace falta noise-suppression-for-voice".into()),
                Some(plugin) => match Filter::start(env, &plugin) {
                    Ok(started) => {
                        filter = Some(started);
                        emit(state(true));
                    }
                    Err(msg) => error(msg),
                },
            },
            Ok(RuidoMsg::Set(false)) => {
                if let Some(running) = filter.take() {
                    running.stop();
                }
                emit(state(false));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        let Some(running) = &mut filter else { continue };
        if let Some(status) = running.exited() {
            error(running.death(status));
            filter = None;
            emit(state(false));
        } else if running.default_at.is_some_and(|at| Instant::now() >= at) {
            running.default_at = None;
            if let Err(msg) = make_default(env) {
                error(msg);
            }
        }
    }
    if let Some(running) = filter {
        running.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use std::sync::mpsc::{self, Sender};
    use std::thread::{self, JoinHandle};
    use std::time::Instant;

    /// Lo escribe un subproceso para que ningún `fork` herede el archivo abierto.
    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        let status = Command::new("sh")
            .args([
                "-c",
                "printf '#!/bin/sh\\n%s\\n' \"$1\" > \"$0\" && chmod +x \"$0\"",
            ])
            .arg(&path)
            .arg(body)
            .status()
            .unwrap();
        assert!(status.success());
        path
    }

    fn env_in(dir: &Path) -> Env {
        Env::from([
            ("PATH".into(), dir.display().to_string()),
            ("XDG_RUNTIME_DIR".into(), dir.display().to_string()),
        ])
    }

    struct Running {
        tx: Sender<RuidoMsg>,
        events: mpsc::Receiver<Event>,
        thread: JoinHandle<()>,
    }

    impl Running {
        fn start(env: Env, dir: PathBuf) -> Running {
            let (tx, rx) = mpsc::channel();
            let (out, events) = mpsc::channel();
            let thread = thread::spawn(move || {
                let emit = |event| {
                    let _ = out.send(event);
                };
                run(&env, &rx, &emit, &[&dir]);
            });
            Running { tx, events, thread }
        }

        fn next(&self) -> Event {
            self.events.recv_timeout(Duration::from_secs(5)).unwrap()
        }

        fn close(self) -> Vec<Event> {
            drop(self.tx);
            self.thread.join().unwrap();
            self.events.try_iter().collect()
        }
    }

    fn state(available: bool, on: bool) -> Event {
        Event::Ruido { available, on }
    }

    fn pid_in(dir: &Path) -> u32 {
        let text = fs::read_to_string(dir.join("smooty/ruido.pid")).unwrap();
        text.trim().parse().unwrap()
    }

    fn until(what: &str, done: impl Fn() -> bool) {
        let limit = Instant::now() + Duration::from_secs(2);
        while !done() {
            assert!(Instant::now() < limit, "{what}");
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn with_plugin() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(PLUGIN), "").unwrap();
        dir
    }

    #[test]
    fn plugin_found_in_first_dir() {
        let (empty, first, second) = (tempfile::tempdir().unwrap(), with_plugin(), with_plugin());
        let dirs = [empty.path(), first.path(), second.path()];
        assert_eq!(plugin(&dirs), Some(first.path().join(PLUGIN)));
        assert_eq!(plugin(&[empty.path()]), None);
    }

    #[test]
    fn conf_has_nodes() {
        let conf = conf(Path::new("/usr/lib/ladspa/librnnoise_ladspa.so"));
        for part in [
            "smooty-sin-ruido",
            "capture.smooty-sin-ruido",
            "Micrófono sin ruido",
            "\"/usr/lib/ladspa/librnnoise_ladspa.so\"",
            "noise_suppressor_mono",
            "\"VAD Threshold (%)\" = 50.0",
            "Audio/Source",
            "libpipewire-module-filter-chain",
        ] {
            assert!(conf.contains(part), "falta {part}");
        }
    }

    #[test]
    fn set_true_without_plugin_is_error() {
        let dir = tempfile::tempdir().unwrap();
        let worker = Running::start(env_in(dir.path()), dir.path().into());
        assert_eq!(worker.next(), state(false, false));
        worker.tx.send(RuidoMsg::Set(true)).unwrap();
        assert_eq!(
            worker.next(),
            Event::error_from("ruido", "hace falta noise-suppression-for-voice")
        );
        assert_eq!(worker.close(), []);
        assert!(!dir.path().join("smooty/ruido.conf").exists());
    }

    #[test]
    fn worker_starts_and_stops_pipewire() {
        let dir = with_plugin();
        let log = dir.path().join("pactl.log");
        script(dir.path(), "pipewire", "exec sleep 30");
        script(
            dir.path(),
            "pactl",
            &format!("echo \"$@\" >> '{}'", log.display()),
        );
        let worker = Running::start(env_in(dir.path()), dir.path().into());
        assert_eq!(worker.next(), state(true, false));

        let start = Instant::now();
        worker.tx.send(RuidoMsg::Set(true)).unwrap();
        assert_eq!(worker.next(), state(true, true));
        let pid = pid_in(dir.path());
        assert!(pidfile::alive(pid));
        let conf = fs::read_to_string(dir.path().join("smooty/ruido.conf")).unwrap();
        assert!(conf.contains("smooty-sin-ruido"));
        until("no llamó a pactl", || {
            fs::read_to_string(&log).is_ok_and(|t| t == "set-default-source smooty-sin-ruido\n")
        });
        assert!(start.elapsed() >= Duration::from_millis(500));

        // Pedirlo de nuevo no arranca otro.
        worker.tx.send(RuidoMsg::Set(true)).unwrap();
        assert_eq!(worker.next(), state(true, true));
        assert_eq!(pid_in(dir.path()), pid);

        worker.tx.send(RuidoMsg::Set(false)).unwrap();
        assert_eq!(worker.next(), state(true, false));
        until("sigue vivo", || !pidfile::alive(pid));
        assert!(!dir.path().join("smooty/ruido.pid").exists());
        assert_eq!(worker.close(), []);
    }

    #[test]
    fn closing_the_channel_stops_pipewire() {
        let dir = with_plugin();
        script(dir.path(), "pipewire", "exec sleep 30");
        let worker = Running::start(env_in(dir.path()), dir.path().into());
        assert_eq!(worker.next(), state(true, false));
        worker.tx.send(RuidoMsg::Set(true)).unwrap();
        assert_eq!(worker.next(), state(true, true));
        let pid = pid_in(dir.path());
        worker.close();
        assert!(!pidfile::alive(pid));
    }

    #[test]
    fn a_pipewire_that_dies_is_reported() {
        let dir = with_plugin();
        script(dir.path(), "pipewire", "echo 'sin remoto' >&2; exit 1");
        let worker = Running::start(env_in(dir.path()), dir.path().into());
        assert_eq!(worker.next(), state(true, false));
        worker.tx.send(RuidoMsg::Set(true)).unwrap();
        assert_eq!(worker.next(), state(true, true));
        let Event::Error { msg, source } = worker.next() else {
            panic!("esperaba un error");
        };
        assert!(msg.contains("sin remoto"), "{msg}");
        assert_eq!(source.as_deref(), Some("ruido"));
        assert_eq!(worker.next(), state(true, false));
        assert_eq!(worker.close(), []);
    }

    #[test]
    fn reap_closes_only_our_pipewire() {
        let dir = tempfile::tempdir().unwrap();
        // Un proceso que se llama `pipewire`, como el de la persona o el nuestro.
        // Termina solo a los 5 s: si el test falla, no queda colgado.
        let body = "i=0; while [ $i -lt 100 ]; do sleep 0.05; i=$((i+1)); done";
        let fake = script(dir.path(), "pipewire", body);
        let file = dir.path().join("smooty/ruido.pid");
        let spawn = |conf: &str| {
            let child = Command::new(&fake).args(["-c", conf]).spawn().unwrap();
            // Durante el `exec` el nombre cambia antes que la línea de comando.
            let line = format!("/proc/{}/cmdline", child.id());
            until("no arrancó", || {
                fs::read_to_string(&line).is_ok_and(|l| l.contains(conf))
            });
            pidfile::save(&file, child.id());
            child
        };

        let mut theirs = spawn("/etc/pipewire/pipewire.conf");
        reap(&file);
        assert!(theirs.try_wait().unwrap().is_none(), "cerró otro pipewire");
        assert!(!file.exists());
        theirs.kill().unwrap();
        theirs.wait().unwrap();

        let mut ours = spawn("/run/user/1000/smooty/ruido.conf");
        reap(&file);
        assert!(!pidfile::alive(ours.id()));
        assert!(!file.exists());
        ours.wait().unwrap();
    }
}
