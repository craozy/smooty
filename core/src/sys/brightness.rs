//! Brillo de la pantalla: por el backlight de sysfs en las notebooks, o por
//! `ddcutil` (DDC/CI) en los monitores externos.

use std::any::Any;
use std::fs;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

use super::{Emit, cmd};
use crate::proto::Event;

/// Dónde publica el kernel las pantallas con backlight.
const CLASS_DIR: &str = "/sys/class/backlight";

/// Límite de cada llamada a `ddcutil` o `busctl`.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Cada cuánto se vuelve a leer el backlight, por si lo cambiaron las teclas.
const REFRESH: Duration = Duration::from_secs(2);

/// Cada cuánto se mira si hay que parar, mientras se espera la próxima lectura.
const TICK: Duration = Duration::from_millis(100);

/// Por dónde se regula el brillo.
#[derive(Debug, PartialEq)]
pub enum Backend {
    /// La carpeta de la pantalla en `/sys/class/backlight`.
    Backlight {
        dir: PathBuf,
    },
    /// Los números de monitor de `ddcutil`.
    Ddc {
        displays: Vec<u32>,
    },
    None,
}

/// Cómo se corre un programa externo: nombre y argumentos, devuelve su stdout.
type Run<'a> = &'a dyn Fn(&str, &[&str]) -> io::Result<String>;

fn system(prog: &str, args: &[&str]) -> io::Result<String> {
    cmd::run(prog, args, TIMEOUT)
}

/// Qué porcentaje de `max` es `cur`, redondeado y hasta 100.
pub fn percent(cur: u64, max: u64) -> u8 {
    if max == 0 {
        return 0;
    }
    (cur.saturating_mul(100).saturating_add(max / 2) / max).min(100) as u8
}

/// El valor de la pantalla, de 0 a `max`, que corresponde a `percent`, redondeado.
pub fn raw(percent: u8, max: u64) -> u64 {
    u64::from(percent.min(100))
        .saturating_mul(max)
        .saturating_add(50)
        / 100
}

/// Los números de monitor de `ddcutil detect --terse`. Los bloques `Invalid display`
/// no tienen número y quedan afuera.
pub fn parse_ddc_detect(out: &str) -> Vec<u32> {
    out.lines()
        .filter_map(|line| line.strip_prefix("Display ")?.trim().parse().ok())
        .collect()
}

/// Valor actual y máximo de `ddcutil getvcp --brief`: `VCP 10 C <actual> <máximo>`.
pub fn parse_getvcp(out: &str) -> Option<(u64, u64)> {
    out.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        if (words.next()?, words.next()?, words.next()?) != ("VCP", "10", "C") {
            return None;
        }
        Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
    })
}

/// Elige por dónde regular el brillo: el backlight de `class_dir` y, si no hay
/// ninguno, los monitores que encuentre `ddcutil`.
pub fn detect(class_dir: &Path) -> Backend {
    detect_with(class_dir, &system)
}

fn detect_with(class_dir: &Path, run: Run) -> Backend {
    if let Some(dir) = best_backlight(class_dir) {
        return Backend::Backlight { dir };
    }
    let displays = run("ddcutil", &["detect", "--terse"])
        .map(|out| parse_ddc_detect(&out))
        .unwrap_or_default();
    if displays.is_empty() {
        Backend::None
    } else {
        Backend::Ddc { displays }
    }
}

/// La pantalla de `class_dir` que conviene usar, según el orden que recomienda el
/// kernel: `firmware`, `platform` y por último `raw`.
fn best_backlight(class_dir: &Path) -> Option<PathBuf> {
    fs::read_dir(class_dir)
        .ok()?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .min_by_key(|dir| {
            let kind = fs::read_to_string(dir.join("type")).unwrap_or_default();
            let rank = match kind.trim() {
                "firmware" => 0,
                "platform" => 1,
                "raw" => 2,
                _ => 3,
            };
            // Entre dos del mismo tipo, siempre la misma.
            (rank, dir.clone())
        })
}

fn read_number(file: &Path) -> Option<u64> {
    fs::read_to_string(file).ok()?.trim().parse().ok()
}

fn ddc_get(display: u32, run: Run) -> Result<(u64, u64), String> {
    let display = display.to_string();
    let out = run(
        "ddcutil",
        &["--display", &display, "getvcp", "10", "--brief"],
    )
    .map_err(|e| format!("monitor {display}: {e}"))?;
    parse_getvcp(&out).ok_or_else(|| format!("monitor {display}: no informa su brillo"))
}

fn event(percent: Option<u8>) -> Event {
    Event::Brightness {
        available: percent.is_some(),
        percent: percent.unwrap_or(0),
    }
}

/// El brillo actual. Con varios monitores, el del primero que conteste.
pub fn read(b: &Backend) -> Event {
    read_with(b, &system)
}

fn read_with(b: &Backend, run: Run) -> Event {
    event(match b {
        Backend::Backlight { dir } => read_number(&dir.join("brightness"))
            .zip(read_number(&dir.join("max_brightness")))
            .filter(|&(_, max)| max > 0)
            .map(|(cur, max)| percent(cur, max)),
        Backend::Ddc { displays } => displays
            .iter()
            .find_map(|&display| ddc_get(display, run).ok())
            .map(|(cur, max)| percent(cur, max)),
        Backend::None => None,
    })
}

/// Pone el brillo en `percent`.
pub fn write(b: &Backend, percent: u8) -> Result<(), String> {
    write_with(b, percent, &system)
}

fn write_with(b: &Backend, percent: u8, run: Run) -> Result<(), String> {
    match b {
        Backend::Backlight { dir } => write_backlight(dir, percent, run),
        Backend::Ddc { displays } => {
            // Un monitor que falla no deja sin cambiar a los demás.
            let mut result = Ok(());
            for &display in displays {
                result = result.and(write_ddc(display, percent, run));
            }
            result
        }
        Backend::None => Err("no hay ninguna pantalla con brillo regulable".into()),
    }
}

/// Se lo pide a logind, que no necesita permisos; si no puede, escribe en sysfs.
fn write_backlight(dir: &Path, percent: u8, run: Run) -> Result<(), String> {
    let max = read_number(&dir.join("max_brightness"))
        .ok_or_else(|| format!("no se pudo leer el brillo máximo de {}", dir.display()))?;
    let value = raw(percent, max).to_string();
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    let logind = run(
        "busctl",
        &[
            "call",
            "org.freedesktop.login1",
            "/org/freedesktop/login1/session/auto",
            "org.freedesktop.login1.Session",
            "SetBrightness",
            "ssu",
            "backlight",
            &name,
            &value,
        ],
    );
    let Err(logind) = logind else { return Ok(()) };
    fs::write(dir.join("brightness"), value)
        .map_err(|sysfs| format!("logind: {logind}; sysfs: {sysfs}"))
}

fn write_ddc(display: u32, percent: u8, run: Run) -> Result<(), String> {
    let (_, max) = ddc_get(display, run)?;
    let value = raw(percent, max).to_string();
    let display = display.to_string();
    run("ddcutil", &["--display", &display, "setvcp", "10", &value])
        .map(drop)
        .map_err(|e| format!("monitor {display}: {e}"))
}

/// Corre `job` y, si entra en pánico, lo convierte en un error: así el hilo que lo
/// corre no muere.
fn shielded(job: impl FnOnce() -> Result<Event, String>) -> Result<Event, String> {
    panic::catch_unwind(AssertUnwindSafe(job))
        .unwrap_or_else(|payload| Err(format!("falló el brillo: {}", panic_text(&*payload))))
}

fn panic_text(payload: &(dyn Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("error desconocido")
}

fn error(msg: String) -> Event {
    Event::Error { msg }
}

/// Fuente `brightness`: emite el brillo al empezar y, con backlight, cada 2 s. Por
/// DDC se lee una sola vez, porque es lento.
pub fn run(stop: &AtomicBool, emit: &dyn Fn(Event)) {
    let mut backend = Backend::None;
    emit(
        shielded(|| {
            backend = detect(Path::new(CLASS_DIR));
            Ok(read(&backend))
        })
        .unwrap_or_else(error),
    );
    if !matches!(backend, Backend::Backlight { .. }) {
        return;
    }
    let mut next = Instant::now() + REFRESH;
    while !stop.load(Ordering::Relaxed) {
        if Instant::now() < next {
            thread::sleep(TICK);
            continue;
        }
        next = Instant::now() + REFRESH;
        emit(shielded(|| Ok(read(&backend))).unwrap_or_else(error));
    }
}

/// Canal por el que se pide un brillo nuevo, en porcentaje.
pub fn setter(emit: Emit) -> Sender<u8> {
    // Se detecta en el primer pedido, ya en el hilo, y se recuerda. Mientras no haya
    // nada se vuelve a buscar: el monitor puede aparecer después.
    let found = Mutex::new(Backend::None);
    setter_with(emit, move |percent| {
        let mut backend = found.lock().unwrap_or_else(|e| e.into_inner());
        if *backend == Backend::None {
            *backend = detect(Path::new(CLASS_DIR));
        }
        write(&backend, percent).map_err(|e| format!("no se pudo cambiar el brillo: {e}"))?;
        Ok(match *backend {
            // Volver a preguntarle al monitor tarda demasiado.
            Backend::Ddc { .. } => event(Some(percent.min(100))),
            _ => read(&backend),
        })
    })
}

/// Como `setter`, cambiando el brillo con `write`, que devuelve el evento a emitir.
/// Aplica de a un pedido, y de los que se juntaron mientras tanto solo el último.
/// Un error que se repite se avisa una sola vez.
pub fn setter_with(
    emit: Emit,
    write: impl Fn(u8) -> Result<Event, String> + Send + 'static,
) -> Sender<u8> {
    let (tx, rx) = mpsc::channel::<u8>();
    thread::spawn(move || {
        let mut reported = None;
        while let Ok(first) = rx.recv() {
            let percent = rx.try_iter().last().unwrap_or(first);
            match shielded(|| write(percent)) {
                Ok(event) => {
                    reported = None;
                    emit(event);
                }
                Err(msg) if reported.as_ref() == Some(&msg) => {}
                Err(msg) => {
                    reported = Some(msg.clone());
                    emit(error(msg));
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::fs;
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::Duration;

    fn brightness(percent: u8) -> Event {
        Event::Brightness {
            available: true,
            percent,
        }
    }

    /// Una pantalla de sysfs llamada `name` dentro de `class`.
    fn device(class: &Path, name: &str, kind: &str) -> PathBuf {
        let dir = class.join(name);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("type"), format!("{kind}\n")).unwrap();
        fs::write(dir.join("brightness"), "480\n").unwrap();
        fs::write(dir.join("max_brightness"), "960\n").unwrap();
        dir
    }

    /// Como si el programa no estuviera instalado.
    fn missing(_: &str, _: &[&str]) -> io::Result<String> {
        Err(io::ErrorKind::NotFound.into())
    }

    #[test]
    fn percent_and_raw() {
        assert_eq!(percent(480, 960), 50);
        assert_eq!(percent(2, 3), 67);
        assert_eq!(percent(5, 0), 0);
        assert_eq!(raw(50, 960), 480);
        assert_eq!(raw(1, 960), 10);
        assert_eq!(raw(0, 960), 0);
        assert_eq!(raw(200, 960), 960);
    }

    #[test]
    fn ddc_parsers() {
        assert_eq!(parse_getvcp("VCP 10 C 50 100\n"), Some((50, 100)));
        assert_eq!(parse_getvcp("VCP 10 ERR\n"), None);
        assert_eq!(parse_getvcp(""), None);
        assert_eq!(
            parse_ddc_detect("Display 1\n   I2C bus: /dev/i2c-4\nInvalid display\nDisplay 2\n"),
            [1, 2]
        );
    }

    #[test]
    fn detect_prefers_firmware() {
        let class = tempfile::tempdir().unwrap();
        device(class.path(), "intel_backlight", "raw");
        let acpi = device(class.path(), "acpi_video0", "firmware");
        assert_eq!(
            detect_with(class.path(), &missing),
            Backend::Backlight { dir: acpi }
        );
    }

    #[test]
    fn detect_falls_back_to_ddc_and_then_none() {
        let class = tempfile::tempdir().unwrap();
        assert_eq!(detect_with(class.path(), &missing), Backend::None);
        let ddc = |prog: &str, args: &[&str]| {
            assert_eq!((prog, args), ("ddcutil", &["detect", "--terse"][..]));
            Ok("Display 1\n   I2C bus: /dev/i2c-4\n".to_string())
        };
        assert_eq!(
            detect_with(&class.path().join("no-existe"), &ddc),
            Backend::Ddc { displays: vec![1] }
        );
    }

    #[test]
    fn read_backlight() {
        let class = tempfile::tempdir().unwrap();
        let dir = device(class.path(), "panel", "raw");
        assert_eq!(read(&Backend::Backlight { dir }), brightness(50));
        let unavailable = Event::Brightness {
            available: false,
            percent: 0,
        };
        assert_eq!(read(&Backend::None), unavailable);
        let dir = class.path().join("no-existe");
        assert_eq!(read(&Backend::Backlight { dir }), unavailable);
    }

    #[test]
    fn write_backlight_uses_logind_and_falls_back_to_sysfs() {
        let class = tempfile::tempdir().unwrap();
        let dir = device(class.path(), "panel", "raw");
        let backend = Backend::Backlight { dir: dir.clone() };

        let calls = RefCell::new(Vec::new());
        let logind = |prog: &str, args: &[&str]| {
            calls
                .borrow_mut()
                .push(format!("{prog} {}", args.join(" ")));
            Ok(String::new())
        };
        write_with(&backend, 25, &logind).unwrap();
        assert_eq!(
            *calls.borrow(),
            [
                "busctl call org.freedesktop.login1 /org/freedesktop/login1/session/auto \
              org.freedesktop.login1.Session SetBrightness ssu backlight panel 240"
            ]
        );
        assert_eq!(fs::read_to_string(dir.join("brightness")).unwrap(), "480\n");

        write_with(&backend, 25, &missing).unwrap();
        assert_eq!(fs::read_to_string(dir.join("brightness")).unwrap(), "240");

        assert!(write_with(&Backend::None, 25, &missing).is_err());
    }

    #[test]
    fn ddc_reads_and_writes_every_display() {
        let backend = Backend::Ddc {
            displays: vec![1, 2],
        };
        let calls = RefCell::new(Vec::new());
        let ddc = |prog: &str, args: &[&str]| {
            assert_eq!(prog, "ddcutil");
            calls.borrow_mut().push(args.join(" "));
            // El segundo monitor tiene otra escala.
            Ok(match args[1] {
                "1" => "VCP 10 C 50 100\n",
                _ => "VCP 10 C 100 200\n",
            }
            .to_string())
        };
        assert_eq!(read_with(&backend, &ddc), brightness(50));
        calls.borrow_mut().clear();
        write_with(&backend, 30, &ddc).unwrap();
        assert_eq!(
            *calls.borrow(),
            [
                "--display 1 getvcp 10 --brief",
                "--display 1 setvcp 10 30",
                "--display 2 getvcp 10 --brief",
                "--display 2 setvcp 10 60",
            ]
        );
    }

    /// Corre un `setter_with` con los pedidos `values` y devuelve lo que emitió.
    fn drive(
        values: impl IntoIterator<Item = u8>,
        pause: Duration,
        write: impl Fn(u8) -> Result<Event, String> + Send + 'static,
    ) -> Vec<Event> {
        let (events, received) = mpsc::channel();
        let emit: Emit = Arc::new(move |event| events.send(event).unwrap());
        let tx = setter_with(emit, write);
        for value in values {
            tx.send(value).unwrap();
            thread::sleep(pause);
        }
        drop(tx);
        // Termina cuando el hilo suelta `emit`.
        received.iter().collect()
    }

    #[test]
    fn setter_coalesces_to_last_value() {
        let written = Arc::new(Mutex::new(Vec::new()));
        let log = written.clone();
        let events = drive(1..=20, Duration::ZERO, move |value| {
            thread::sleep(Duration::from_millis(100));
            log.lock().unwrap().push(value);
            Ok(brightness(value))
        });
        let written = written.lock().unwrap();
        assert!(written.len() <= 3, "{written:?}");
        assert_eq!(written.last(), Some(&20));
        assert_eq!(events.last(), Some(&brightness(20)));
    }

    #[test]
    fn setter_reports_a_repeated_error_once() {
        let events = drive([1, 2, 3, 4], Duration::from_millis(30), |value| {
            if value == 3 {
                Ok(brightness(value))
            } else {
                Err("no anda".into())
            }
        });
        let error = Event::Error {
            msg: "no anda".into(),
        };
        assert_eq!(events, [error.clone(), brightness(3), error]);
    }

    #[test]
    fn setter_survives_a_panic() {
        let events = drive([1, 2], Duration::from_millis(30), |value| {
            if value == 1 {
                panic!("se quemó la lámpara");
            }
            Ok(brightness(value))
        });
        let Event::Error { msg } = &events[0] else {
            panic!("{events:?}");
        };
        assert!(
            msg.contains("brillo") && msg.contains("se quemó la lámpara"),
            "{msg}"
        );
        assert_eq!(events[1], brightness(2));
    }
}
