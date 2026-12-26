//! Dictado, siempre local: graba el micrófono con `pw-record` mientras se escucha y al
//! terminar lo pasa a texto con `whisper-cli` (whisper.cpp). El audio va a un temporal
//! de la carpeta de la sesión que se borra al terminar.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use crate::ai::{Ai, models};
use crate::proto::Event;
use crate::sys::cmd;

/// Cada cuánto se cuenta el nivel mientras se escucha.
const LEVEL_EVERY: Duration = Duration::from_millis(100);

/// Lo más que se escucha: si nadie dice que termine, termina solo.
pub const MAX_LISTEN: Duration = Duration::from_secs(120);

/// Lo más que tarda en pasarlo a texto.
const TRANSCRIBE: Duration = Duration::from_secs(120);

/// Cuánto se espera que `pw-record` cierre el archivo.
const STOP_WAIT: Duration = Duration::from_secs(3);

/// 16 kHz, mono, 16 bits: lo que lee whisper.cpp.
const RATE: &str = "16000";

/// El encabezado de un WAV, que no es audio.
const WAV_HEADER: u64 = 44;

/// Los últimos 100 ms de audio (16 bits a 16 kHz).
const WINDOW: u64 = 3200;

/// El nombre del modelo de whisper.cpp, si es seguro para una ruta.
fn model_name(name: &str) -> &str {
    let ok = !name.is_empty()
        && name.len() <= 32
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && !name.contains("..");
    if ok { name } else { models::WHISPER }
}

/// Dónde se busca el modelo `name`: el de Smooty y los de los paquetes.
pub fn model_paths(home: &Path, name: &str) -> Vec<PathBuf> {
    let name = model_name(name);
    let file = format!("ggml-{name}.bin");
    vec![
        home.join(".local/share/smooty/whisper").join(&file),
        PathBuf::from(format!("/usr/share/whisper.cpp-model-{name}")).join(&file),
        PathBuf::from("/usr/share/whisper.cpp/models").join(&file),
    ]
}

/// Cómo bajar el modelo `name`.
fn missing_model(name: &str) -> String {
    let name = model_name(name);
    format!(
        "Falta el modelo de dictado «{name}»: bajalo con «curl -L --create-dirs -o ~/.local/share/smooty/whisper/ggml-{name}.bin https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-{name}.bin»."
    )
}

/// Lo que escribió whisper-cli, sin marcas como `[BLANK_AUDIO]` y en una línea.
pub fn clean(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '[' => depth += 1,
            ']' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// El nivel (0 a 1) de los últimos 100 ms de `file`.
pub fn level(file: &Path) -> f64 {
    let Ok(mut f) = fs::File::open(file) else {
        return 0.0;
    };
    let len = f.metadata().map_or(0, |m| m.len());
    if len <= WAV_HEADER + 2 {
        return 0.0;
    }
    // Siempre en una muestra entera, contada desde el fin del encabezado.
    let start = len.saturating_sub(WINDOW).max(WAV_HEADER);
    let start = start - (start - WAV_HEADER) % 2;
    let mut buf = Vec::new();
    if f.seek(SeekFrom::Start(start)).is_err() || f.read_to_end(&mut buf).is_err() {
        return 0.0;
    }
    let samples: Vec<f64> = buf
        .chunks_exact(2)
        .map(|b| f64::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0)
        .collect();
    if samples.is_empty() {
        return 0.0;
    }
    let rms = (samples.iter().map(|s| s * s).sum::<f64>() / samples.len() as f64).sqrt();
    (rms * 4.0).min(1.0)
}

/// Una grabación en curso.
struct Recording {
    child: Child,
    file: PathBuf,
}

impl Recording {
    /// Para `pw-record` con SIGINT, para que cierre bien el WAV; si no termina, lo mata.
    fn stop(&mut self, ai: &Ai) {
        let kill = ai.which("kill").unwrap_or_else(|| PathBuf::from("kill"));
        let _ = cmd::run(
            &kill,
            &["-INT", &self.child.id().to_string()],
            Duration::from_secs(1),
        );
        let deadline = Instant::now() + STOP_WAIT;
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_file(&self.file);
    }
}

/// Lo que hace falta para dictar: `pw-record`, `whisper-cli` y el modelo.
fn tools(ai: &Ai, model: &str) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let record = ai
        .which("pw-record")
        .ok_or("Falta pw-record para grabar el micrófono (paquete pipewire).")?;
    let whisper = ai
        .which("whisper-cli")
        .ok_or("Falta whisper-cli para el dictado: instalalo con «sudo pacman -S whisper-cpp».")?;
    let model_file = model_paths(&ai.home, model)
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| missing_model(model))?;
    Ok((record, whisper, model_file))
}

/// Un archivo nuevo para el audio en `dir`, que solo la persona puede leer. Nunca uno que
/// ya estaba (ni un enlace que dejó otro): se crea con `create_new`.
fn audio_file(dir: &Path) -> io::Result<PathBuf> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let file = dir.join(format!("smooty-dictado-{}-{n}.wav", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&file)
        {
            Ok(_) => return Ok(file),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
}

fn start(ai: &Ai, record: &Path) -> Result<Recording, String> {
    let dir = ai
        .runtime
        .as_deref()
        .ok_or("No se puede grabar: falta la carpeta privada de la sesión (XDG_RUNTIME_DIR).")?;
    let file = audio_file(dir).map_err(|e| format!("No se pudo empezar a grabar: {e}"))?;
    let child = Command::new(record)
        .args(["--rate", RATE, "--channels", "1", "--format", "s16"])
        .arg(&file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            let _ = fs::remove_file(&file);
            format!("No se pudo empezar a grabar: {e}")
        })?;
    Ok(Recording { child, file })
}

/// Por qué no hubo texto.
enum Stop {
    /// Se cerró el núcleo: no hay a quién contarle.
    Closed,
    Failed(String),
}

fn kill(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Pasa `file` a texto con whisper-cli. Mientras tanto sigue atento a `rx`: si se cierra,
/// mata a whisper-cli enseguida; si al terminar el último pedido fue empezar (`true`),
/// queda en `again` para después.
fn transcribe(
    whisper: &Path,
    model: &Path,
    file: &Path,
    rx: &Receiver<bool>,
    again: &mut bool,
) -> Result<String, Stop> {
    let fail = |e: &dyn std::fmt::Display| Stop::Failed(format!("No se pudo pasar a texto: {e}"));
    let mut child = Command::new(whisper)
        .args([
            "-m".as_ref(),
            model.as_os_str(),
            "-f".as_ref(),
            file.as_os_str(),
        ])
        .args(["-l", "auto", "-nt", "-np"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| fail(&e))?;
    let (out_tx, out_rx) = mpsc::channel();
    if let Some(mut stdout) = child.stdout.take() {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = stdout.read_to_end(&mut buf);
            let _ = out_tx.send(buf);
        });
    }
    let (err_tx, err_rx) = mpsc::channel();
    if let Some(stderr) = child.stderr.take() {
        thread::spawn(move || {
            let _ = err_tx.send(cmd::tail(stderr, 2048));
        });
    }
    let deadline = Instant::now() + TRANSCRIBE;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(e) => {
                kill(&mut child);
                return Err(fail(&e));
            }
        }
        match rx.try_recv() {
            // Apretar y soltar mientras tanto no deja nada pendiente.
            Ok(on) => *again = on,
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                kill(&mut child);
                return Err(Stop::Closed);
            }
        }
        if Instant::now() > deadline {
            kill(&mut child);
            return Err(fail(&"tardó demasiado"));
        }
        thread::sleep(Duration::from_millis(20));
    };
    let out = out_rx
        .recv_timeout(Duration::from_secs(1))
        .unwrap_or_default();
    if !status.success() {
        let err = err_rx
            .recv_timeout(Duration::from_secs(1))
            .unwrap_or_default();
        let err = String::from_utf8_lossy(&err).trim().to_string();
        return Err(if err.is_empty() {
            fail(&format!("whisper-cli terminó con {status}"))
        } else {
            fail(&err)
        });
    }
    match clean(&String::from_utf8_lossy(&out)) {
        text if text.is_empty() => Err(Stop::Failed("No se escuchó nada.".into())),
        text => Ok(text),
    }
}

/// Atiende el dictado hasta que se suelta el `Sender`: `true` empieza a escuchar, `false`
/// termina y lo pasa a texto. Si se suelta mientras escucha, para sin transcribir.
pub fn run(ai: &Ai, rx: Receiver<bool>, emit: &dyn Fn(Event)) {
    let send = |state: &str, level: f64, text: String, error: String| {
        emit(Event::Dictate {
            state: state.into(),
            level,
            text,
            error,
        })
    };
    // Un pedido de escuchar que llegó mientras se pasaba a texto.
    let mut again = false;
    loop {
        let on = if again {
            again = false;
            true
        } else {
            match rx.recv() {
                Ok(on) => on,
                Err(_) => return,
            }
        };
        if !on {
            continue;
        }
        let model = ai.config().whisper;
        let (record, whisper, model_file) = match tools(ai, &model) {
            Ok(found) => found,
            Err(e) => {
                send("error", 0.0, String::new(), e);
                continue;
            }
        };
        let mut recording = match start(ai, &record) {
            Ok(r) => r,
            Err(e) => {
                send("error", 0.0, String::new(), e);
                continue;
            }
        };
        send("escuchando", 0.0, String::new(), String::new());
        let began = Instant::now();
        let finish = loop {
            match rx.recv_timeout(LEVEL_EVERY) {
                Ok(true) => {}
                Ok(false) => break true,
                Err(RecvTimeoutError::Disconnected) => break false,
                Err(RecvTimeoutError::Timeout) => {
                    if began.elapsed() > MAX_LISTEN {
                        break true;
                    }
                    if let Ok(Some(_)) = recording.child.try_wait() {
                        send(
                            "error",
                            0.0,
                            String::new(),
                            "Se cortó la grabación del micrófono.".into(),
                        );
                        break false;
                    }
                    send(
                        "escuchando",
                        level(&recording.file),
                        String::new(),
                        String::new(),
                    );
                }
            }
        };
        recording.stop(ai);
        if finish {
            send("procesando", 0.0, String::new(), String::new());
            match transcribe(&whisper, &model_file, &recording.file, &rx, &mut again) {
                Ok(text) => send("listo", 0.0, text, String::new()),
                Err(Stop::Failed(e)) => send("error", 0.0, String::new(), e),
                // Al soltarse se borra el audio.
                Err(Stop::Closed) => return,
            }
        }
        // Al soltarse se borra el audio.
        drop(recording);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::testing::FakeBin;
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};

    /// `pw-record` de mentira: anota sus argumentos, escribe un WAV con audio fuerte y se
    /// queda grabando hasta que le llega SIGINT.
    const PW_RECORD: &str = r#"#!/bin/sh
PATH=/usr/bin:/bin
for f; do :; done
printf '%s ' "$@" > "@DIR@/pw.args"
printf 'RIFF\044\000\000\000WAVEfmt \020\000\000\000\001\000\001\000\200\076\000\000\000\175\000\000\002\000\020\000data\000\000\000\000' > "$f"
i=0
while [ $i -lt 400 ]; do printf '\000\100\000\300' >> "$f"; i=$((i+1)); done
trap 'echo int > "@DIR@/pw.stopped"; exit 0' INT
while :; do sleep 0.05; done
"#;

    const WHISPER: &str = r#"#!/bin/sh
PATH=/usr/bin:/bin
printf '%s ' "$@" > "@DIR@/whisper.args"
printf '\n [BLANK_AUDIO]\n Hola, esto es una prueba.\n'
"#;

    fn ready() -> FakeBin {
        let bin = FakeBin::new();
        bin.script("pw-record", PW_RECORD);
        bin.script("whisper-cli", WHISPER);
        let models = bin.home().join(".local/share/smooty/whisper");
        fs::create_dir_all(&models).unwrap();
        fs::write(models.join("ggml-base.bin"), "modelo").unwrap();
        bin
    }

    /// Corre el dictado y devuelve el canal para mandarle pedidos y los eventos.
    fn spawn(
        bin: &FakeBin,
    ) -> (
        mpsc::Sender<bool>,
        Arc<Mutex<Vec<Event>>>,
        thread::JoinHandle<()>,
    ) {
        let (tx, rx) = mpsc::channel();
        let events = Arc::new(Mutex::new(Vec::new()));
        let ai = bin.ai();
        let got = events.clone();
        let worker = thread::spawn(move || run(&ai, rx, &|e| got.lock().unwrap().push(e)));
        (tx, events, worker)
    }

    fn states(events: &Mutex<Vec<Event>>) -> Vec<String> {
        events
            .lock()
            .unwrap()
            .iter()
            .map(|e| match e {
                Event::Dictate { state, .. } => state.clone(),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    fn wait_for(events: &Mutex<Vec<Event>>, state: &str) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !states(events).iter().any(|s| s == state) {
            assert!(
                Instant::now() < deadline,
                "no llegó {state}: {:?}",
                states(events)
            );
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn records_then_transcribes_and_cleans_up() {
        let bin = ready();
        let (tx, events, worker) = spawn(&bin);
        tx.send(true).unwrap();
        wait_for(&events, "escuchando");
        thread::sleep(Duration::from_millis(400));
        tx.send(false).unwrap();
        wait_for(&events, "listo");
        drop(tx);
        worker.join().unwrap();

        let got = events.lock().unwrap().clone();
        // Mientras escucha cuenta el nivel; el audio de mentira es fuerte.
        assert!(
            got.iter().any(|e| matches!(e, Event::Dictate { state, level, .. } if state == "escuchando" && *level > 0.5)),
            "{got:?}"
        );
        let last = got.last().unwrap();
        assert_eq!(
            last,
            &Event::Dictate {
                state: "listo".into(),
                level: 0.0,
                text: "Hola, esto es una prueba.".into(),
                error: String::new(),
            }
        );
        let states = states(&events);
        let processing = states.iter().position(|s| s == "procesando").unwrap();
        assert_eq!(states[processing + 1..], ["listo"]);
        // 16 kHz mono para whisper; pw-record paró con SIGINT; el audio se borró.
        let pw = fs::read_to_string(bin.path().join("pw.args")).unwrap();
        assert!(
            pw.starts_with("--rate 16000 --channels 1 --format s16 "),
            "{pw}"
        );
        assert!(bin.path().join("pw.stopped").exists());
        let whisper = fs::read_to_string(bin.path().join("whisper.args")).unwrap();
        assert!(
            whisper.contains("ggml-base.bin") && whisper.contains("-nt"),
            "{whisper}"
        );
        let leftovers: Vec<_> = fs::read_dir(bin.path())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".wav"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    #[test]
    fn missing_tools_are_explained() {
        let bin = ready();
        bin.remove("whisper-cli");
        let (tx, events, worker) = spawn(&bin);
        tx.send(true).unwrap();
        wait_for(&events, "error");
        let got = events.lock().unwrap().clone();
        let Event::Dictate { error, .. } = &got[0] else {
            panic!()
        };
        assert!(error.contains("whisper-cpp"), "{error}");
        assert!(!bin.path().join("pw.args").exists(), "no grabó nada");

        bin.script("whisper-cli", WHISPER);
        fs::remove_file(bin.home().join(".local/share/smooty/whisper/ggml-base.bin")).unwrap();
        events.lock().unwrap().clear();
        tx.send(true).unwrap();
        wait_for(&events, "error");
        let got = events.lock().unwrap().clone();
        let Event::Dictate { error, .. } = &got[0] else {
            panic!()
        };
        assert!(
            error.contains("Falta el modelo de dictado «base»"),
            "{error}"
        );
        drop(tx);
        worker.join().unwrap();
    }

    #[test]
    fn closing_while_listening_stops_without_transcribing() {
        let bin = ready();
        let (tx, events, worker) = spawn(&bin);
        tx.send(true).unwrap();
        wait_for(&events, "escuchando");
        drop(tx);
        worker.join().unwrap();
        assert!(!states(&events).iter().any(|s| s == "procesando"));
        assert!(!bin.path().join("whisper.args").exists());
    }

    #[test]
    fn closing_while_transcribing_stops_whisper() {
        let bin = ready();
        bin.script(
            "whisper-cli",
            "#!/bin/sh\nPATH=/usr/bin:/bin\necho $$ > \"@DIR@/whisper.pid\"\nexec sleep 30\n",
        );
        let (tx, events, worker) = spawn(&bin);
        tx.send(true).unwrap();
        wait_for(&events, "escuchando");
        tx.send(false).unwrap();
        wait_for(&events, "procesando");
        let pid_file = bin.path().join("whisper.pid");
        let deadline = Instant::now() + Duration::from_secs(5);
        while !pid_file.exists() {
            assert!(Instant::now() < deadline, "whisper no arrancó");
            thread::sleep(Duration::from_millis(20));
        }
        let start = Instant::now();
        drop(tx);
        worker.join().unwrap();
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "{:?}",
            start.elapsed()
        );
        let pid = fs::read_to_string(&pid_file).unwrap();
        assert!(
            !Path::new("/proc").join(pid.trim()).exists(),
            "whisper sigue corriendo"
        );
    }

    #[test]
    fn start_and_stop_while_transcribing_do_not_record_again() {
        let bin = ready();
        bin.script(
            "whisper-cli",
            "#!/bin/sh\nPATH=/usr/bin:/bin\nsleep 0.5\necho Hola\n",
        );
        let (tx, events, worker) = spawn(&bin);
        tx.send(true).unwrap();
        wait_for(&events, "escuchando");
        tx.send(false).unwrap();
        wait_for(&events, "procesando");
        // Se suelta y se vuelve a apretar mientras se pasa a texto.
        tx.send(true).unwrap();
        tx.send(false).unwrap();
        wait_for(&events, "listo");
        thread::sleep(Duration::from_millis(400));
        let after: Vec<String> = states(&events)
            .into_iter()
            .skip_while(|s| s != "listo")
            .skip(1)
            .collect();
        assert!(after.is_empty(), "volvió a grabar: {after:?}");
        drop(tx);
        worker.join().unwrap();
    }

    #[test]
    fn without_a_private_runtime_dir_it_does_not_record() {
        let bin = ready();
        let mut env = bin.env();
        env.remove("XDG_RUNTIME_DIR");
        let ai = Ai::from_env(&env);
        let (tx, rx) = mpsc::channel();
        let events = Mutex::new(Vec::new());
        tx.send(true).unwrap();
        drop(tx);
        run(&ai, rx, &|e| events.lock().unwrap().push(e));
        let got = events.into_inner().unwrap();
        assert!(
            matches!(&got[..], [Event::Dictate { state, error, .. }] if state == "error" && error.contains("XDG_RUNTIME_DIR")),
            "{got:?}"
        );
        assert!(!bin.path().join("pw.args").exists(), "no grabó nada");
    }

    #[test]
    fn the_audio_file_is_never_an_existing_one() {
        let dir = tempfile::tempdir().unwrap();
        let first = audio_file(dir.path()).unwrap();
        let second = audio_file(dir.path()).unwrap();
        assert_ne!(first, second);
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&first).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn whisper_marks_are_removed() {
        assert_eq!(clean(" [BLANK_AUDIO]\n"), "");
        assert_eq!(clean(" Hola\n  qué tal [Música] \n"), "Hola qué tal");
        assert_eq!(model_name("../../etc"), "base");
        assert_eq!(model_name("small.en"), "small.en");
    }
}
