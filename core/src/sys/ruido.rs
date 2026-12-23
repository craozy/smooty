//! Reducción de ruido del micrófono con un `pipewire` propio: un `filter-chain` con el
//! plugin rnnoise que crea la entrada "Micrófono sin ruido". Es un proceso aparte del
//! PipeWire de la persona, y apagarlo es cerrarlo.

use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use crate::compositor::Env;
use crate::proto::Event;
use crate::sys::{cmd, panic_text, pidfile};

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

/// Así se reconoce nuestro `pipewire`: su línea de comando contiene esta ruta.
const CONF: &str = "smooty/ruido.conf";

/// Nombre de la entrada filtrada.
const NODE: &str = "smooty-sin-ruido";

/// Cada cuánto se mira si el filtro sigue vivo.
const POLL: Duration = Duration::from_millis(100);

/// Cuánto se le da al filtro para crear la entrada antes de ponerla por defecto.
const DEFAULT_DELAY: Duration = Duration::from_millis(500);

/// Cuánto se espera a que el filtro termine con `TERM`.
const STOP_WAIT: Duration = Duration::from_secs(1);

/// Cuántas veces se intenta poner la entrada por defecto, y cada cuánto: puede tardar
/// en aparecer.
const DEFAULT_TRIES: u8 = 5;
const RETRY: Duration = Duration::from_millis(300);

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
/// Captura de `target`; sin él, del micrófono por defecto.
// A verificar en la PC de la persona: que PipeWire la cargue y aparezca la entrada.
pub fn conf(plugin: &Path, target: Option<&str>) -> String {
    let plugin = plugin.display();
    // Sin destino fijo, al ser la salida la entrada por defecto, WirePlumber podría
    // capturar de otro micrófono.
    let target = target.map_or(String::new(), |name| {
        format!(
            "\n                target.object = {}",
            serde_json::Value::from(name)
        )
    });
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
                node.passive = true{target}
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
    /// El micrófono que estaba por defecto: de ahí se captura y a él se vuelve.
    previous: Option<String>,
    /// Cuándo (volver a) intentar poner la entrada filtrada por defecto, si falta.
    default_at: Option<Instant>,
    /// Cuántos intentos quedan.
    tries: u8,
    /// Si ya se la puso por defecto.
    is_default: bool,
}

impl Filter {
    fn start(env: &Env, plugin: &Path) -> Result<Filter, String> {
        let file = env
            .get("XDG_RUNTIME_DIR")
            .filter(|dir| !dir.is_empty())
            .map(|dir| Path::new(dir).join(CONF))
            .ok_or("falta XDG_RUNTIME_DIR")?;
        let pipewire = which(env, "pipewire").ok_or("no está instalado pipewire")?;
        let previous = default_source(env).filter(|name| name != NODE);
        file.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&file, conf(plugin, previous.as_deref())))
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
            previous,
            default_at: Some(Instant::now() + DEFAULT_DELAY),
            tries: DEFAULT_TRIES,
            is_default: false,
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

fn pactl(env: &Env, args: &[&str]) -> Result<String, String> {
    let pactl = which(env, "pactl").ok_or("no está instalado pactl")?;
    cmd::run(pactl, args, PACTL_WAIT).map_err(|e| e.to_string())
}

/// El micrófono por defecto, si se puede saber.
fn default_source(env: &Env) -> Option<String> {
    let name = pactl(env, &["get-default-source"]).ok()?;
    Some(name.trim().to_string()).filter(|name| !name.is_empty())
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

/// Lo que el trabajador tiene entre un pedido y otro.
struct Worker<'a> {
    env: &'a Env,
    dirs: &'a [&'a Path],
    emit: &'a dyn Fn(Event),
    filter: Option<Filter>,
}

impl Worker<'_> {
    fn state(&self, on: bool) {
        (self.emit)(Event::Ruido {
            available: plugin(self.dirs).is_some(),
            on,
        });
    }

    fn error(&self, msg: String) {
        (self.emit)(Event::error_from(SOURCE, msg));
    }

    fn handle(&mut self, msg: RuidoMsg) {
        match msg {
            RuidoMsg::Set(true) if self.filter.is_some() => self.state(true),
            RuidoMsg::Set(true) => match plugin(self.dirs) {
                None => self.error("hace falta noise-suppression-for-voice".into()),
                Some(plugin) => match Filter::start(self.env, &plugin) {
                    Ok(filter) => {
                        self.filter = Some(filter);
                        self.state(true);
                    }
                    Err(msg) => self.error(msg),
                },
            },
            RuidoMsg::Set(false) => {
                self.stop();
                self.state(false);
            }
        }
    }

    /// Mira si el filtro sigue vivo y, si toca, lo pone por defecto.
    fn tick(&mut self) {
        let Some(filter) = &mut self.filter else {
            return;
        };
        if let Some(status) = filter.exited() {
            let msg = filter.death(status);
            // Lo configurado sigue siendo nuestra entrada, que ya no existe.
            if let Some(filter) = self.filter.take() {
                self.restore(&filter);
            }
            self.error(msg);
            self.state(false);
        } else if filter.default_at.is_some_and(|at| Instant::now() >= at) {
            filter.tries -= 1;
            let result = pactl(self.env, &["set-default-source", NODE]);
            filter.is_default = result.is_ok();
            filter.default_at =
                (result.is_err() && filter.tries > 0).then(|| Instant::now() + RETRY);
            if let Err(e) = result
                && filter.tries == 0
            {
                self.error(format!(
                    "no se pudo poner el micrófono sin ruido por defecto: {e}"
                ));
            }
        }
    }

    /// Vuelve al micrófono de antes, si se lo había cambiado.
    fn restore(&self, filter: &Filter) {
        let Some(previous) = filter.previous.as_deref().filter(|_| filter.is_default) else {
            return;
        };
        if let Err(e) = pactl(self.env, &["set-default-source", previous]) {
            self.error(format!("no se pudo volver al micrófono {previous}: {e}"));
        }
    }

    /// Cierra el filtro, si está. Si mientras tanto la persona eligió otro micrófono,
    /// se lo deja.
    fn stop(&mut self) {
        let Some(filter) = self.filter.take() else {
            return;
        };
        let chosen = default_source(self.env).is_some_and(|name| name != NODE);
        if !chosen {
            self.restore(&filter);
        }
        filter.stop();
    }

    /// Corre `job`. Si entra en pánico, cierra el filtro, avisa y el trabajador sigue.
    fn shielded(&mut self, job: impl FnOnce(&mut Self)) {
        if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(|| job(self))) {
            self.stop();
            self.error(format!(
                "falló la reducción de ruido: {}",
                panic_text(&*payload)
            ));
            self.state(false);
        }
    }
}

/// Atiende los pedidos hasta que se suelta el `Sender`, y entonces cierra el filtro.
pub fn worker(env: Env, rx: Receiver<RuidoMsg>, emit: &dyn Fn(Event)) {
    run(&env, &rx, emit, &DIRS.map(Path::new));
}

/// Como `worker`, buscando el plugin en `dirs`.
fn run(env: &Env, rx: &Receiver<RuidoMsg>, emit: &dyn Fn(Event), dirs: &[&Path]) {
    if let Some(file) = pidfile::path(env, SOURCE) {
        reap(&file);
    }
    let mut worker = Worker {
        env,
        dirs,
        emit,
        filter: None,
    };
    worker.state(false);
    loop {
        match rx.recv_timeout(POLL) {
            Ok(msg) => worker.shielded(|w| w.handle(msg)),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        worker.shielded(Worker::tick);
    }
    worker.shielded(Worker::stop);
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
        let conf = conf(Path::new("/usr/lib/ladspa/librnnoise_ladspa.so"), None);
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

    const MIC: &str = "alsa_input.usb-mic.mono-fallback";
    const SET_OURS: &str = "set-default-source smooty-sin-ruido";

    /// Un `pactl` de mentira que guarda el micrófono por defecto en un archivo y anota
    /// cada cambio. Los primeros `fails` cambios fallan.
    fn fake_pactl(dir: &Path, default: &str, fails: u32) {
        fs::write(dir.join("default"), format!("{default}\n")).unwrap();
        let body = format!(
            "cd '{}'\n\
             if [ \"$1\" = get-default-source ]; then cat default; exit; fi\n\
             echo \"$@\" >> pactl.log\n\
             n=0; while read -r _; do n=$((n+1)); done < pactl.log\n\
             [ $n -le {fails} ] && exit 1\n\
             echo \"$2\" > default",
            dir.display()
        );
        script(dir, "pactl", &body);
    }

    fn changes(dir: &Path) -> Vec<String> {
        let log = fs::read_to_string(dir.join("pactl.log")).unwrap_or_default();
        log.lines().map(String::from).collect()
    }

    fn default_of(dir: &Path) -> String {
        let text = fs::read_to_string(dir.join("default")).unwrap_or_default();
        text.trim().to_string()
    }

    fn conf_in(dir: &Path) -> String {
        fs::read_to_string(dir.join("smooty/ruido.conf")).unwrap()
    }

    /// Plugin, `pipewire` que se queda y `pactl` con `default` puesto; ya prendido.
    fn turned_on(pipewire: &str, default: &str, fails: u32) -> (tempfile::TempDir, Running) {
        let dir = with_plugin();
        script(dir.path(), "pipewire", pipewire);
        fake_pactl(dir.path(), default, fails);
        let worker = Running::start(env_in(dir.path()), dir.path().into());
        assert_eq!(worker.next(), state(true, false));
        worker.tx.send(RuidoMsg::Set(true)).unwrap();
        assert_eq!(worker.next(), state(true, true));
        (dir, worker)
    }

    fn made_default(dir: &Path) {
        until("no quedó por defecto", || default_of(dir) == NODE);
    }

    #[test]
    fn worker_starts_and_stops_pipewire() {
        let start = Instant::now();
        let (dir, worker) = turned_on("exec sleep 30", MIC, 0);
        let pid = pid_in(dir.path());
        assert!(pidfile::alive(pid));
        made_default(dir.path());
        assert!(start.elapsed() >= Duration::from_millis(500));
        assert_eq!(changes(dir.path()), [SET_OURS]);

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
    fn captures_the_previous_mic_and_gives_it_back() {
        let (dir, worker) = turned_on("exec sleep 30", MIC, 0);
        assert!(conf_in(dir.path()).contains(&format!("target.object = \"{MIC}\"")));
        made_default(dir.path());
        worker.tx.send(RuidoMsg::Set(false)).unwrap();
        assert_eq!(worker.next(), state(true, false));
        assert_eq!(default_of(dir.path()), MIC);
        assert_eq!(
            changes(dir.path()),
            [SET_OURS.to_string(), format!("set-default-source {MIC}")]
        );
        assert_eq!(worker.close(), []);
    }

    #[test]
    fn our_own_node_is_never_the_target() {
        let (dir, worker) = turned_on("exec sleep 30", NODE, 0);
        assert!(!conf_in(dir.path()).contains("target.object"));
        until("no llamó a pactl", || !changes(dir.path()).is_empty());
        worker.close();
        assert_eq!(changes(dir.path()), [SET_OURS]);
    }

    #[test]
    fn a_mic_chosen_while_on_is_respected() {
        let (dir, worker) = turned_on("exec sleep 30", MIC, 0);
        made_default(dir.path());
        fs::write(dir.path().join("default"), "otro\n").unwrap();
        worker.close();
        assert_eq!(default_of(dir.path()), "otro");
    }

    #[test]
    fn closing_the_channel_restores_the_mic() {
        let (dir, worker) = turned_on("exec sleep 30", MIC, 0);
        made_default(dir.path());
        worker.close();
        assert_eq!(default_of(dir.path()), MIC);
    }

    #[test]
    fn a_death_restores_the_mic() {
        let (dir, worker) = turned_on("exec sleep 1.5", MIC, 0);
        made_default(dir.path());
        assert!(matches!(worker.next(), Event::Error { .. }));
        assert_eq!(worker.next(), state(true, false));
        assert_eq!(default_of(dir.path()), MIC);
        worker.close();
    }

    #[test]
    fn making_it_default_is_retried() {
        let (dir, worker) = turned_on("exec sleep 30", MIC, 3);
        made_default(dir.path());
        assert_eq!(changes(dir.path()), [SET_OURS; 4]);
        worker.tx.send(RuidoMsg::Set(true)).unwrap();
        // Ningún error antes de la respuesta.
        assert_eq!(worker.next(), state(true, true));
        worker.close();
    }

    #[test]
    fn gives_up_after_five_tries() {
        let (dir, worker) = turned_on("exec sleep 30", MIC, 100);
        let Event::Error { msg, .. } = worker.next() else {
            panic!("esperaba un error");
        };
        assert!(msg.contains("por defecto"), "{msg}");
        assert_eq!(changes(dir.path()), [SET_OURS; 5]);
        // No vuelve a probar ni, como no llegó a cambiarlo, lo restaura.
        assert_eq!(worker.close(), []);
        assert_eq!(changes(dir.path()).len(), 5);
    }

    #[test]
    fn a_panic_does_not_kill_the_worker() {
        let dir = with_plugin();
        script(dir.path(), "pipewire", "exec sleep 30");
        let env = env_in(dir.path());
        let (tx, rx) = mpsc::channel();
        let (out, events) = mpsc::channel();
        let plugins = dir.path().to_path_buf();
        let thread = thread::spawn(move || {
            let panicked = std::cell::Cell::new(false);
            let emit = |event: Event| {
                if matches!(event, Event::Ruido { on: true, .. }) && !panicked.replace(true) {
                    panic!("a propósito");
                }
                let _ = out.send(event);
            };
            run(&env, &rx, &emit, &[&plugins]);
        });
        let worker = Running { tx, events, thread };
        assert_eq!(worker.next(), state(true, false));
        worker.tx.send(RuidoMsg::Set(true)).unwrap();
        assert_eq!(
            worker.next(),
            Event::error_from("ruido", "falló la reducción de ruido: a propósito")
        );
        assert_eq!(worker.next(), state(true, false));
        assert!(!dir.path().join("smooty/ruido.pid").exists());
        worker.tx.send(RuidoMsg::Set(true)).unwrap();
        assert_eq!(worker.next(), state(true, true));
        worker.close();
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
