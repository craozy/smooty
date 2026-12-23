//! Grabación de pantalla con `gpu-screen-recorder` o `wf-recorder`.
//!
//! Se para con `INT`, para que el programa cierre bien el archivo, y solo si no termina
//! a tiempo se lo mata. Su pid se anota en un archivo para pararlo en el próximo
//! arranque si el núcleo muere sin poder hacerlo.
//!
//! Su stderr va a un archivo y no a una tubería: si el núcleo muere, el programa no
//! recibe `SIGPIPE` al escribir y sigue grabando hasta que se lo pare.

use std::fs::{self, File};
use std::io::{Seek, SeekFrom};
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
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

/// Cuánto del final del stderr se cuenta en un error.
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
    // `-y`: si el archivo ya está, lo pisa en vez de preguntar (no hay a quién).
    let mut argv = [&bin, "-y", "-f", file].map(String::from).to_vec();
    if !output.is_empty() {
        argv.extend(["-o", output].map(String::from));
    }
    argv
}

/// Crea (o vacía) el archivo donde escribe el programa. Sin él, su stderr se pierde.
fn stderr_to(log: Option<&Path>) -> Stdio {
    let file = log.and_then(|log| {
        if let Some(dir) = log.parent() {
            let _ = fs::create_dir_all(dir);
        }
        File::create(log).ok()
    });
    file.map_or_else(Stdio::null, Stdio::from)
}

/// El final de `log`; vacío si no se puede leer.
fn log_end(log: &Path) -> String {
    let read = || -> std::io::Result<Vec<u8>> {
        let mut file = File::open(log)?;
        let len = file.metadata()?.len();
        // Se salta al final: el registro de una grabación larga puede ser grande.
        file.seek(SeekFrom::Start(len.saturating_sub(STDERR_MAX as u64)))?;
        Ok(cmd::tail(file, STDERR_MAX))
    };
    String::from_utf8_lossy(&read().unwrap_or_default()).into_owned()
}

/// Una grabación en curso.
struct Running {
    path: String,
    child: Child,
    log: Option<PathBuf>,
    pid_file: Option<PathBuf>,
}

impl Running {
    /// Lo que dijo el programa al cerrarse solo, o que se cerró.
    fn last_words(&self, tool: &str) -> String {
        let err = self.log.as_deref().map(log_end).unwrap_or_default();
        match err.trim() {
            "" => format!("{tool} se cerró"),
            err => err.to_string(),
        }
    }

    fn forget_pid(&self) {
        if let Some(file) = &self.pid_file {
            pidfile::clear_own(file, self.child.id());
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

    /// Empieza a grabar `output` en `path`, anotando el pid en `pid`; el stderr del
    /// programa queda al lado, con extensión `log`. Si ya graba, contesta la grabación
    /// en curso.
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
        let log = pid.map(|pid| pid.with_extension("log"));
        let child = Command::new(&argv[0])
            .args(&argv[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(stderr_to(log.as_deref()))
            .spawn()
            .map_err(|e| format!("no se pudo arrancar {tool}: {e}"))?;
        let running = Running {
            path: path.to_string(),
            child,
            log,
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
        let hung = matches!(running.child.try_wait(), Ok(None));
        // Si ya terminó, no hacen nada.
        let _ = running.child.kill();
        let _ = running.child.wait();
        running.forget_pid();
        Some(if hung {
            Err("la grabación no se cerró bien: el archivo puede estar dañado".into())
        } else if saved(&running.path) {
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

/// Si `path` es un archivo con algo adentro.
fn saved(path: &str) -> bool {
    fs::metadata(path).is_ok_and(|m| m.len() > 0)
}

/// La grabación anotada en `file` por un núcleo anterior: su pid, el programa y el archivo,
/// leídos de `/proc/<pid>/cmdline`. `None` si ese pid ya no es un grabador.
fn left_behind(file: &Path) -> Option<(u32, &'static str, String)> {
    let pid = fs::read_to_string(file).ok()?.trim().parse::<u32>().ok()?;
    let comm = fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    // Las opciones con que se lanzó el archivo, como en `argv`.
    let (tool, flag) = match comm.trim() {
        "wf-recorder" => ("wf-recorder", "-f"),
        "gpu-screen-reco" => ("gpu-screen-recorder", "-o"),
        _ => return None,
    };
    let cmdline = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let args: Vec<&[u8]> = cmdline.split(|b| *b == 0).collect();
    let path = args.windows(2).find(|w| w[0] == flag.as_bytes())?[1];
    Some((pid, tool, String::from_utf8(path.to_vec()).ok()?))
}

/// Para la grabación que dejó un núcleo anterior y dice cómo quedó: si el archivo se
/// guardó, con su ruta (así la shell avisa "Grabación guardada"); si no, apagada.
fn stop_left_behind(file: &Path) -> Event {
    // Se lee antes del `INT`: después el proceso ya no está.
    let left = left_behind(file);
    pidfile::reap(file, &COMMS, "INT", STOP_WAIT);
    match left {
        Some((pid, tool, path)) if !pidfile::alive(pid) && saved(&path) => Event::Rec {
            on: false,
            path,
            tool: tool.into(),
        },
        _ => off(),
    }
}

/// No se graba ni hay archivo que contar.
fn off() -> Event {
    Event::Rec {
        on: false,
        path: String::new(),
        tool: String::new(),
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
    // La que dejó grabando un núcleo anterior que murió sin pararla. La shell puede
    // seguir mostrándola: se le dice que ya no se graba.
    if let Some(file) = pid.as_deref().filter(|file| file.exists()) {
        emit(stop_left_behind(file));
    }
    let which = |prog: &str| cmd::which(prog, env.get("PATH").map(String::as_str));
    let mut recorder = Recorder::new(STOP_WAIT);
    loop {
        match rx.recv_timeout(CHECK) {
            Ok(RecMsg::Start { output, path }) => answer(&mut recorder, emit, |r| {
                Some(r.start(&output, &path, &which, pid.as_deref()))
            }),
            Ok(RecMsg::Stop) => answer(&mut recorder, emit, |r| r.stop().or(Some(Ok(off())))),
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
    use std::sync::mpsc;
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

    const HUNG: &str = "la grabación no se cerró bien: el archivo puede estar dañado";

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
        // `-y`: si el archivo ya está, lo pisa sin preguntar (no tiene a quién).
        assert_eq!(
            argv("wf-recorder", wf.clone(), "DP-1", "/v/a.mp4"),
            ["/usr/bin/wf-recorder", "-y", "-f", "/v/a.mp4", "-o", "DP-1"]
        );
        assert_eq!(
            argv("wf-recorder", wf, "", "/v/a.mp4"),
            ["/usr/bin/wf-recorder", "-y", "-f", "/v/a.mp4"]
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
        assert_eq!(recorder.stop(), Some(Err(HUNG.into())));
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
    fn killed_recording_is_an_error_even_with_data() {
        let dir = tempfile::tempdir().unwrap();
        let body = format!(
            "while [ $# -gt 0 ]; do [ \"$1\" = -f ] && f=$2; shift; done\n\
             trap '' INT\necho a medias > \"$f\"\n{WAIT_LOOP}"
        );
        let which = only_wf(script(dir.path(), "wf-recorder", &body));
        let file = dir.path().join("a.mp4");
        let mut recorder = Recorder::new(Duration::from_millis(300));
        recorder
            .start("", file.to_str().unwrap(), &which, None)
            .unwrap();
        assert_eq!(recorder.stop(), Some(Err(HUNG.into())));
    }

    #[test]
    fn missing_file_after_stop_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let body = format!("trap 'exit 0' INT\n{WAIT_LOOP}");
        let which = only_wf(script(dir.path(), "wf-recorder", &body));
        let file = dir.path().join("a.mp4");
        let mut recorder = Recorder::new(Duration::from_secs(5));
        recorder
            .start("", file.to_str().unwrap(), &which, None)
            .unwrap();
        assert_eq!(
            recorder.stop(),
            Some(Err("la grabación no quedó guardada".into()))
        );
    }

    #[test]
    fn stderr_goes_to_a_log_truncated_on_each_start() {
        let dir = tempfile::tempdir().unwrap();
        let body = format!("echo \"uno $$\" >&2\ntrap 'exit 0' INT\n{WAIT_LOOP}");
        let which = only_wf(script(dir.path(), "wf-recorder", &body));
        let file = dir.path().join("a.mp4");
        let path = file.to_str().unwrap();
        let pid = dir.path().join("smooty/rec.pid");
        let log = dir.path().join("smooty/rec.log");
        let mut recorder = Recorder::new(Duration::from_secs(5));
        for _ in 0..2 {
            recorder.start("", path, &which, Some(&pid)).unwrap();
            let child = fs::read_to_string(&pid).unwrap();
            // Solo lo de esta grabación, y en un archivo: sin tubería no hay SIGPIPE.
            assert_eq!(
                fs::read_to_string(&log).unwrap(),
                format!("uno {}\n", child.trim())
            );
            recorder.stop();
        }
    }

    #[test]
    fn worker_stops_the_recording_left_by_a_dead_core() {
        for name in TOOLS {
            let dir = tempfile::tempdir().unwrap();
            let (ready, got) = (dir.path().join("listo"), dir.path().join("int"));
            let body = format!(
                "trap 'echo INT > \"{}\"; exit 0' INT\n: > \"{}\"\n{WAIT_LOOP}",
                got.display(),
                ready.display()
            );
            let mut old = Command::new(script(dir.path(), name, &body))
                .spawn()
                .unwrap();
            let limit = Instant::now() + Duration::from_secs(3);
            while !ready.exists() {
                assert!(Instant::now() < limit, "no arrancó");
                thread::sleep(Duration::from_millis(20));
            }
            let pid = dir.path().join("smooty/rec.pid");
            pidfile::save(&pid, old.id());

            assert_eq!(run_worker(dir.path()), [off()], "{name}");
            assert_eq!(fs::read_to_string(&got).unwrap(), "INT\n", "{name}");
            assert!(!pid.exists());
            old.wait().unwrap();
        }
    }

    #[test]
    fn worker_tells_where_the_left_recording_was_saved() {
        for (name, flag) in [("wf-recorder", "-f"), ("gpu-screen-recorder", "-o")] {
            let dir = tempfile::tempdir().unwrap();
            let ready = dir.path().join("listo");
            let video = dir.path().join("Videos/a b.mp4");
            fs::create_dir_all(video.parent().unwrap()).unwrap();
            // Con `INT` cierra el archivo, como el de verdad.
            let body = format!(
                "while [ $# -gt 0 ]; do [ \"$1\" = {flag} ] && f=$2; shift; done\n\
                 trap 'echo listo > \"$f\"; exit 0' INT\n: > \"{}\"\n{WAIT_LOOP}",
                ready.display()
            );
            let mut old = Command::new(script(dir.path(), name, &body))
                .args(["-w", "DP-1", flag])
                .arg(&video)
                .spawn()
                .unwrap();
            let limit = Instant::now() + Duration::from_secs(3);
            while !ready.exists() {
                assert!(Instant::now() < limit, "no arrancó");
                thread::sleep(Duration::from_millis(20));
            }
            pidfile::save(&dir.path().join("smooty/rec.pid"), old.id());

            let path = video.to_str().unwrap();
            assert_eq!(
                run_worker(dir.path()),
                [Event::Rec {
                    on: false,
                    path: path.into(),
                    tool: name.into()
                }],
                "{name}"
            );
            assert_eq!(fs::read_to_string(&video).unwrap(), "listo\n", "{name}");
            old.wait().unwrap();
        }
    }

    #[test]
    fn stop_keeps_a_pid_written_by_another_core() {
        let dir = tempfile::tempdir().unwrap();
        let which = only_wf(recorder_tool(dir.path()));
        let file = dir.path().join("a.mp4");
        let pid = dir.path().join("smooty/rec.pid");
        let mut recorder = Recorder::new(Duration::from_secs(5));
        recorder
            .start("", file.to_str().unwrap(), &which, Some(&pid))
            .unwrap();
        // En una recarga conviven dos núcleos: el nuevo ya anotó el suyo.
        fs::write(&pid, "4321\n").unwrap();
        recorder.stop();
        assert_eq!(fs::read_to_string(&pid).unwrap(), "4321\n");
    }

    #[test]
    fn worker_leaves_other_programs_alone() {
        let dir = tempfile::tempdir().unwrap();
        let mut other = Command::new("sleep").arg("30").spawn().unwrap();
        let pid = dir.path().join("smooty/rec.pid");
        pidfile::save(&pid, other.id());
        // La isla igual se apaga: había una grabación anotada.
        assert_eq!(run_worker(dir.path()), [off()]);
        assert!(other.try_wait().unwrap().is_none(), "mató a otro programa");
        assert!(!pid.exists());
        other.kill().unwrap();
        other.wait().unwrap();
        // Sin nada anotado no se emite nada.
        assert_eq!(run_worker(dir.path()), []);
    }

    /// Arranca el trabajador con `runtime` y la entrada ya cerrada; devuelve lo emitido.
    fn run_worker(runtime: &Path) -> Vec<Event> {
        let env = Env::from([(
            "XDG_RUNTIME_DIR".to_string(),
            runtime.to_str().unwrap().to_string(),
        )]);
        let events = std::cell::RefCell::new(Vec::new());
        let (_, rx) = mpsc::channel();
        worker(env, rx, &|event| events.borrow_mut().push(event));
        events.into_inner()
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
