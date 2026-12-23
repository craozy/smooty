//! Grabación de pantalla con `gpu-screen-recorder` o `wf-recorder`.
//!
//! Se para con `INT`, para que el programa cierre bien el archivo, y solo si no termina
//! a tiempo se lo mata. Su pid se anota en un archivo para pararlo en el próximo
//! arranque si el núcleo muere sin poder hacerlo.

use std::fs;
use std::io::Read;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use crate::compositor::Env;
use crate::proto::Event;
use crate::sys::{cmd, panic_text, pidfile};

/// Los programas que graban, en orden de preferencia.
pub const TOOLS: [&str; 2] = ["gpu-screen-recorder", "wf-recorder"];

/// Cómo aparecen en `/proc/<pid>/comm`, que corta a las 15 letras.
const COMMS: [&str; 2] = ["wf-recorder", "gpu-screen-reco"];

/// Cuánto se espera, después de `INT`, a que el programa guarde el archivo.
const STOP_WAIT: Duration = Duration::from_secs(5);

/// Cada cuánto mira el trabajador si el programa sigue vivo.
const CHECK: Duration = Duration::from_millis(500);

/// Cuánto se espera para ver si el programa se cayó al arrancar.
const STARTUP: Duration = Duration::from_millis(300);

/// Cada cuánto se mira si el programa ya terminó.
const POLL: Duration = Duration::from_millis(20);

/// Cuánto se espera el stderr de un programa que se cerró.
const STDERR_WAIT: Duration = Duration::from_millis(200);

/// Cuánto del final del stderr se guarda.
const STDERR_MAX: usize = 4096;

/// Fuente de los errores de la grabación.
const SOURCE: &str = "rec";

/// Pedido para el trabajador de la grabación.
pub enum RecMsg {
    /// Graba el monitor `output` en el archivo `path`.
    Start {
        output: String,
        path: String,
    },
    Stop,
}

/// El primero de `TOOLS` que esté instalado, según `which`.
pub fn pick(which: &dyn Fn(&str) -> Option<PathBuf>) -> Option<(&'static str, PathBuf)> {
    TOOLS
        .into_iter()
        .find_map(|tool| which(tool).map(|bin| (tool, bin)))
}

/// La línea de comando para grabar `output` (vacío: sin elegir monitor) en `file`.
pub fn argv(tool: &str, bin: PathBuf, output: &str, file: &str) -> Vec<String> {
    // A verificar en la PC de la persona: las opciones de los dos programas.
    let bin = bin.to_string_lossy().into_owned();
    if tool == "gpu-screen-recorder" {
        let window = if output.is_empty() { "screen" } else { output };
        return [&bin, "-w", window, "-f", "60", "-o", file]
            .map(String::from)
            .to_vec();
    }
    let mut argv = [&bin, "-f", file].map(String::from).to_vec();
    if !output.is_empty() {
        argv.extend(["-o", output].map(String::from));
    }
    argv
}

/// Lee `pipe` hasta que se cierre y entrega solo el final. Se lee siempre, aunque
/// no interese: un programa que queda corriendo se trabaría con la tubería llena.
fn tail(pipe: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut kept = Vec::new();
        if let Some(mut pipe) = pipe {
            let mut chunk = [0; 1024];
            while let Ok(n @ 1..) = pipe.read(&mut chunk) {
                kept.extend_from_slice(&chunk[..n]);
                kept.drain(..kept.len().saturating_sub(STDERR_MAX));
            }
        }
        let _ = tx.send(kept);
    });
    rx
}

/// Una grabación en curso.
struct Running {
    path: String,
    child: Child,
    stderr: Receiver<Vec<u8>>,
    pid_file: Option<PathBuf>,
}

impl Running {
    /// Lo que dijo el programa al cerrarse solo, o que se cerró.
    fn last_words(&self, tool: &str) -> String {
        let err = self.stderr.recv_timeout(STDERR_WAIT).unwrap_or_default();
        let err = String::from_utf8_lossy(&err);
        match err.trim() {
            "" => format!("{tool} se cerró"),
            err => err.to_string(),
        }
    }

    fn forget_pid(&self) {
        if let Some(file) = &self.pid_file {
            pidfile::clear(file);
        }
    }
}

/// El programa que está grabando, si hay uno.
pub struct Recorder {
    stop_wait: Duration,
    /// El programa de la grabación en curso o de la última; vacío si no hubo.
    tool: &'static str,
    running: Option<Running>,
}

impl Recorder {
    /// `stop_wait` es cuánto se espera después de `INT` antes de matar al programa.
    pub fn new(stop_wait: Duration) -> Recorder {
        Recorder {
            stop_wait,
            tool: "",
            running: None,
        }
    }

    fn event(&self, on: bool, path: String) -> Event {
        Event::Rec {
            on,
            path,
            tool: self.tool.into(),
        }
    }

    /// Empieza a grabar `output` en `path`, anotando el pid en `pid`. Si ya graba,
    /// contesta la grabación en curso.
    pub fn start(
        &mut self,
        output: &str,
        path: &str,
        which: &dyn Fn(&str) -> Option<PathBuf>,
        pid: Option<&Path>,
    ) -> Result<Event, String> {
        if let Some(running) = &self.running {
            return Ok(self.event(true, running.path.clone()));
        }
        self.tool = "";
        let (tool, bin) =
            pick(which).ok_or("no está instalado wf-recorder ni gpu-screen-recorder")?;
        self.tool = tool;
        if let Some(dir) = Path::new(path).parent() {
            fs::create_dir_all(dir)
                .map_err(|e| format!("no se pudo crear {}: {e}", dir.display()))?;
        }
        let argv = argv(tool, bin, output, path);
        let mut child = Command::new(&argv[0])
            .args(&argv[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("no se pudo arrancar {tool}: {e}"))?;
        let running = Running {
            path: path.to_string(),
            stderr: tail(child.stderr.take()),
            child,
            pid_file: pid.map(Path::to_path_buf),
        };

        thread::sleep(STARTUP);
        let running = self.running.insert(running);
        match running.child.try_wait() {
            Ok(None) => {
                if let Some(file) = &running.pid_file {
                    pidfile::save(file, running.child.id());
                }
                Ok(self.event(true, path.to_string()))
            }
            Ok(Some(_)) => {
                let err = running.last_words(tool);
                self.running = None;
                Err(err)
            }
            Err(e) => {
                let _ = running.child.kill();
                let _ = running.child.wait();
                self.running = None;
                Err(format!("no se pudo vigilar {tool}: {e}"))
            }
        }
    }

    /// Para la grabación, si hay una, y dice si el archivo quedó.
    pub fn stop(&mut self) -> Option<Result<Event, String>> {
        let mut running = self.running.take()?;
        pidfile::signal(running.child.id(), "INT");
        let limit = Instant::now() + self.stop_wait;
        while matches!(running.child.try_wait(), Ok(None)) && Instant::now() < limit {
            thread::sleep(POLL);
        }
        // Si ya terminó, no hacen nada.
        let _ = running.child.kill();
        let _ = running.child.wait();
        running.forget_pid();
        let saved = fs::metadata(&running.path).is_ok_and(|m| m.len() > 0);
        Some(if saved {
            Ok(self.event(false, running.path))
        } else {
            Err("la grabación no quedó guardada".into())
        })
    }

    /// Si el programa se cerró solo, cuenta por qué.
    pub fn poll(&mut self) -> Option<Result<Event, String>> {
        let running = self.running.as_mut()?;
        if matches!(running.child.try_wait(), Ok(None)) {
            return None;
        }
        let running = self.running.take()?;
        running.forget_pid();
        Some(Err(running.last_words(self.tool)))
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Corre `job` y emite su resultado: un error va seguido de la grabación apagada. Si
/// entra en pánico, la grabación se descarta (parándola) y el trabajador sigue.
fn answer(
    recorder: &mut Recorder,
    emit: &dyn Fn(Event),
    job: impl FnOnce(&mut Recorder) -> Option<Result<Event, String>>,
) {
    let result =
        panic::catch_unwind(AssertUnwindSafe(|| job(recorder))).unwrap_or_else(|payload| {
            *recorder = Recorder::new(recorder.stop_wait);
            Some(Err(format!(
                "falló la grabación: {}",
                panic_text(&*payload)
            )))
        });
    match result {
        Some(Ok(event)) => emit(event),
        Some(Err(msg)) => {
            emit(Event::error_from(SOURCE, msg));
            emit(recorder.event(false, String::new()));
        }
        None => {}
    }
}

/// Atiende los pedidos de grabación hasta que se suelta el `Sender`; entonces para la
/// que esté en curso.
pub fn worker(env: Env, rx: Receiver<RecMsg>, emit: &dyn Fn(Event)) {
    let pid = pidfile::path(&env, SOURCE);
    // La que dejó grabando un núcleo anterior que murió sin pararla.
    if let Some(file) = &pid {
        pidfile::reap(file, &COMMS, "INT", STOP_WAIT);
    }
    let which = |prog: &str| cmd::which(prog, env.get("PATH").map(String::as_str));
    let mut recorder = Recorder::new(STOP_WAIT);
    loop {
        match rx.recv_timeout(CHECK) {
            Ok(RecMsg::Start { output, path }) => answer(&mut recorder, emit, |r| {
                Some(r.start(&output, &path, &which, pid.as_deref()))
            }),
            Ok(RecMsg::Stop) => answer(&mut recorder, emit, |r| {
                r.stop().or_else(|| {
                    Some(Ok(Event::Rec {
                        on: false,
                        path: String::new(),
                        tool: String::new(),
                    }))
                })
            }),
            Err(RecvTimeoutError::Timeout) => answer(&mut recorder, emit, Recorder::poll),
            Err(RecvTimeoutError::Disconnected) => {
                answer(&mut recorder, emit, Recorder::stop);
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;
    use std::time::Instant;

    /// Crea un script ejecutable. Lo escribe un subproceso: si lo escribiera este
    /// proceso, un `fork` de otro test podría heredar el archivo abierto y el script
    /// fallaría al arrancar con "Text file busy".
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

    /// Espera como un grabador, pero termina sola a los 30 s si un test falla.
    const WAIT_LOOP: &str = "i=0; while [ $i -lt 600 ]; do sleep 0.05; i=$((i+1)); done";

    /// Un `wf-recorder` de mentira que, con `INT`, escribe `listo` en el archivo.
    fn recorder_tool(dir: &Path) -> PathBuf {
        let body = format!(
            "while [ $# -gt 0 ]; do [ \"$1\" = -f ] && f=$2; shift; done\n\
             trap 'echo listo > \"$f\"; exit 0' INT\n{WAIT_LOOP}"
        );
        script(dir, "wf-recorder", &body)
    }

    fn only_wf(tool: PathBuf) -> impl Fn(&str) -> Option<PathBuf> {
        move |prog| (prog == "wf-recorder").then(|| tool.clone())
    }

    fn rec_event(on: bool, path: &str) -> Event {
        Event::Rec {
            on,
            path: path.into(),
            tool: "wf-recorder".into(),
        }
    }

    #[test]
    fn pick_prefers_gpu_screen_recorder() {
        let found = |prog: &str| Some(Path::new("/usr/bin").join(prog));
        assert_eq!(
            pick(&found),
            Some((
                "gpu-screen-recorder",
                PathBuf::from("/usr/bin/gpu-screen-recorder")
            ))
        );
        let only = |prog: &str| found(prog).filter(|_| prog == "wf-recorder");
        assert_eq!(pick(&only).unwrap().0, "wf-recorder");
        assert_eq!(pick(&|_| None), None);
    }

    #[test]
    fn argv_both_tools() {
        let wf = PathBuf::from("/usr/bin/wf-recorder");
        assert_eq!(
            argv("wf-recorder", wf.clone(), "DP-1", "/v/a.mp4"),
            ["/usr/bin/wf-recorder", "-f", "/v/a.mp4", "-o", "DP-1"]
        );
        assert_eq!(
            argv("wf-recorder", wf, "", "/v/a.mp4"),
            ["/usr/bin/wf-recorder", "-f", "/v/a.mp4"]
        );
        let gsr = PathBuf::from("/usr/bin/gpu-screen-recorder");
        for (output, window) in [("DP-1", "DP-1"), ("", "screen")] {
            assert_eq!(
                argv("gpu-screen-recorder", gsr.clone(), output, "/v/a.mp4"),
                [
                    "/usr/bin/gpu-screen-recorder",
                    "-w",
                    window,
                    "-f",
                    "60",
                    "-o",
                    "/v/a.mp4"
                ]
            );
        }
    }

    #[test]
    fn missing_tools_is_error() {
        let mut recorder = Recorder::new(Duration::from_secs(1));
        let err = recorder
            .start("", "/no/importa.mp4", &|_| None, None)
            .unwrap_err();
        assert!(err.contains("wf-recorder"), "{err}");
        assert_eq!(recorder.stop(), None);
        assert_eq!(recorder.poll(), None);
    }

    #[test]
    fn stop_sends_int_and_keeps_file() {
        let dir = tempfile::tempdir().unwrap();
        let which = only_wf(recorder_tool(dir.path()));
        let file = dir.path().join("videos/a.mp4");
        let path = file.to_str().unwrap();
        let pid = dir.path().join("smooty/rec.pid");
        let mut recorder = Recorder::new(Duration::from_secs(5));
        assert_eq!(
            recorder.start("DP-1", path, &which, Some(&pid)),
            Ok(rec_event(true, path))
        );
        assert!(pid.exists());
        assert_eq!(recorder.poll(), None);
        assert_eq!(recorder.stop(), Some(Ok(rec_event(false, path))));
        assert_eq!(fs::read_to_string(&file).unwrap(), "listo\n");
        assert!(!pid.exists());
        assert_eq!(recorder.stop(), None);
    }

    #[test]
    fn stop_kills_after_wait() {
        let dir = tempfile::tempdir().unwrap();
        let body = format!("trap '' INT\n{WAIT_LOOP}");
        let which = only_wf(script(dir.path(), "wf-recorder", &body));
        let file = dir.path().join("a.mp4");
        let mut recorder = Recorder::new(Duration::from_millis(300));
        recorder
            .start("", file.to_str().unwrap(), &which, None)
            .unwrap();
        let start = Instant::now();
        assert_eq!(
            recorder.stop(),
            Some(Err("la grabación no quedó guardada".into()))
        );
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "{:?}",
            start.elapsed()
        );
    }

    #[test]
    fn died_on_its_own_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let body = "sleep 0.5; echo sin salida >&2; exit 1";
        let which = only_wf(script(dir.path(), "wf-recorder", body));
        let file = dir.path().join("a.mp4");
        let pid = dir.path().join("rec.pid");
        let mut recorder = Recorder::new(Duration::from_secs(1));
        recorder
            .start("", file.to_str().unwrap(), &which, Some(&pid))
            .unwrap();
        let limit = Instant::now() + Duration::from_secs(3);
        let result = loop {
            if let Some(result) = recorder.poll() {
                break result;
            }
            assert!(Instant::now() < limit, "no se enteró");
            thread::sleep(Duration::from_millis(20));
        };
        assert!(result.unwrap_err().contains("sin salida"));
        assert!(!pid.exists());
        assert_eq!(recorder.stop(), None);
    }

    #[test]
    fn early_exit_fails_the_start() {
        let dir = tempfile::tempdir().unwrap();
        let which = only_wf(script(dir.path(), "wf-recorder", "exit 1"));
        let file = dir.path().join("a.mp4");
        let mut recorder = Recorder::new(Duration::from_secs(1));
        assert_eq!(
            recorder.start("", file.to_str().unwrap(), &which, None),
            Err("wf-recorder se cerró".into())
        );
    }

    #[test]
    fn start_twice_keeps_one() {
        let dir = tempfile::tempdir().unwrap();
        let which = only_wf(recorder_tool(dir.path()));
        let first = dir.path().join("a.mp4");
        let second = dir.path().join("b.mp4");
        let first = first.to_str().unwrap();
        let mut recorder = Recorder::new(Duration::from_secs(5));
        recorder.start("", first, &which, None).unwrap();
        assert_eq!(
            recorder.start("", second.to_str().unwrap(), &which, None),
            Ok(rec_event(true, first))
        );
        assert_eq!(recorder.stop(), Some(Ok(rec_event(false, first))));
        assert!(!second.exists());
    }
}
