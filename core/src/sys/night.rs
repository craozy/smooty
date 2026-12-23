//! Luz cálida con `wlsunset` o `hyprsunset`.
//!
//! El programa queda corriendo mientras la luz está prendida: para apagarla se lo
//! mata, y el compositor devuelve los colores a como estaban. Su pid se anota en un
//! archivo para cerrarlo en el próximo arranque si el núcleo muere sin poder hacerlo.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use crate::compositor::{Env, Kind};
use crate::proto::Event;

/// Cuánto se espera para ver si el programa se cayó al arrancar.
const STARTUP: Duration = Duration::from_millis(300);

/// Cuánto se espera el stderr de un programa que se cayó.
const STDERR_WAIT: Duration = Duration::from_millis(200);

/// Cuánto del final del stderr se guarda.
const STDERR_MAX: usize = 4096;

/// Cuánto se espera a que termine un programa viejo antes de arrancar otro.
const STALE_WAIT: Duration = Duration::from_secs(1);

/// Los programas que puede dejar corriendo la luz cálida.
const TOOLS: [&str; 2] = ["wlsunset", "hyprsunset"];

/// Dónde se anota el pid del programa: `$XDG_RUNTIME_DIR/smooty/night.pid`.
pub fn pid_file(env: &Env) -> Option<PathBuf> {
    env.get("XDG_RUNTIME_DIR")
        .filter(|dir| !dir.is_empty())
        .map(|dir| Path::new(dir).join("smooty/night.pid"))
}

/// Si el proceso `pid` existe y no es un zombi.
fn alive(pid: u32) -> bool {
    fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
        stat.rsplit_once(')')
            .is_some_and(|(_, rest)| !rest.trim_start().starts_with(['Z', 'X']))
    })
}

/// Cierra el programa que dejó un núcleo anterior (muerto por una señal, por ejemplo)
/// y borra `file`. Solo lo cierra si el pid anotado sigue siendo un wlsunset o un
/// hyprsunset: el número puede haber pasado a otro proceso.
pub fn kill_stale(file: &Path) {
    let Ok(text) = fs::read_to_string(file) else {
        return;
    };
    let _ = fs::remove_file(file);
    let Ok(pid) = text.trim().parse::<u32>() else {
        return;
    };
    let comm = fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
    if !TOOLS.contains(&comm.trim()) {
        return;
    }
    let killed = Command::new("kill")
        .arg(pid.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if killed.is_ok_and(|status| status.success()) {
        // Dos programas de gamma a la vez se pisan: se espera a que el viejo termine.
        let limit = Instant::now() + STALE_WAIT;
        while alive(pid) && Instant::now() < limit {
            thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Temperatura de color, en kelvin, para la calidez `warm` (0 a 100).
pub fn kelvin(warm: u8) -> u32 {
    6500 - 35 * u32::from(warm.min(100))
}

/// El programa que sirve en `kind`: `hyprsunset` solo anda en Hyprland.
fn pick(
    kind: Option<Kind>,
    which: &dyn Fn(&str) -> Option<PathBuf>,
) -> Option<(&'static str, PathBuf)> {
    let find = |tool| which(tool).map(|path| (tool, path));
    (kind == Some(Kind::Hyprland))
        .then(|| find("hyprsunset"))
        .flatten()
        .or_else(|| find("wlsunset"))
}

fn argv(tool: &str, path: PathBuf, warm: u8) -> Vec<String> {
    let temp = kelvin(warm);
    let mut argv = vec![
        path.to_string_lossy().into_owned(),
        "-t".into(),
        temp.to_string(),
    ];
    // A verificar en la PC de la persona: las opciones de los dos programas.
    // `hyprsunset -t <K>` deja fija esa temperatura. A `wlsunset` se le pide la
    // misma de día y de noche (la de día tiene que ser mayor, por eso el +1), con
    // amanecer y atardecer a mano para que no necesite la ubicación.
    if tool == "wlsunset" {
        let day = (temp + 1).to_string();
        argv.extend(["-T", &day, "-S", "06:00", "-s", "18:00"].map(String::from));
    }
    argv
}

/// La línea de comando que pone la calidez `warm`, o `None` si no hay con qué.
pub fn command(
    kind: Option<Kind>,
    which: &dyn Fn(&str) -> Option<PathBuf>,
    warm: u8,
) -> Option<Vec<String>> {
    pick(kind, which).map(|(tool, path)| argv(tool, path, warm))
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

struct Running {
    tool: &'static str,
    child: Child,
}

/// El programa de luz cálida que está corriendo, si hay uno.
pub struct Night {
    running: Option<Running>,
    /// Dónde se anota el pid del programa, si hay dónde.
    pid_file: Option<PathBuf>,
}

impl Night {
    pub fn new() -> Night {
        Night {
            running: None,
            pid_file: None,
        }
    }

    /// Como `new`, anotando en `file` el pid del programa mientras corre.
    pub fn with_pid_file(file: PathBuf) -> Night {
        Night {
            running: None,
            pid_file: Some(file),
        }
    }

    /// Prende (`on`) la luz cálida con la calidez `warm` (0 a 100), o la apaga.
    /// `which` busca los programas. Apagarla sin haberla prendido no hace nada.
    pub fn apply(
        &mut self,
        kind: Option<Kind>,
        on: bool,
        warm: u8,
        which: &dyn Fn(&str) -> Option<PathBuf>,
    ) -> Result<Event, String> {
        // También al prender: así un cambio de `warm` reinicia el programa.
        let stopped = self.stop();
        let tool = if on {
            self.start(kind, warm, which)?
        } else {
            stopped.unwrap_or_default()
        };
        Ok(Event::Night {
            on,
            tool: tool.into(),
        })
    }

    fn start(
        &mut self,
        kind: Option<Kind>,
        warm: u8,
        which: &dyn Fn(&str) -> Option<PathBuf>,
    ) -> Result<&'static str, String> {
        let (tool, path) = pick(kind, which).ok_or("no está instalado wlsunset ni hyprsunset")?;
        let argv = argv(tool, path, warm);
        let mut child = Command::new(&argv[0])
            .args(&argv[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("no se pudo arrancar {tool}: {e}"))?;
        let stderr = tail(child.stderr.take());

        thread::sleep(STARTUP);
        match child.try_wait() {
            Ok(None) => {
                self.write_pid(child.id());
                self.running = Some(Running { tool, child });
                Ok(tool)
            }
            Ok(Some(_)) => {
                let err = stderr.recv_timeout(STDERR_WAIT).unwrap_or_default();
                let err = String::from_utf8_lossy(&err);
                Err(format!("{tool} terminó enseguida: {}", err.trim()))
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(format!("no se pudo vigilar {tool}: {e}"))
            }
        }
    }

    /// Cierra el programa, si hay uno, y devuelve cuál era.
    fn stop(&mut self) -> Option<&'static str> {
        let mut running = self.running.take()?;
        let _ = running.child.kill();
        let _ = running.child.wait();
        if let Some(file) = &self.pid_file {
            let _ = fs::remove_file(file);
        }
        Some(running.tool)
    }

    /// Anota el pid. Si no se puede, la luz anda igual: solo se pierde la limpieza
    /// del próximo arranque.
    fn write_pid(&self, pid: u32) {
        if let Some(file) = &self.pid_file {
            if let Some(dir) = file.parent() {
                let _ = fs::create_dir_all(dir);
            }
            let _ = fs::write(file, format!("{pid}\n"));
        }
    }
}

impl Default for Night {
    fn default() -> Night {
        Night::new()
    }
}

impl Drop for Night {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    fn found(prog: &str) -> Option<PathBuf> {
        Some(Path::new("/usr/bin").join(prog))
    }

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

    fn alive(pid: u32) -> bool {
        Path::new(&format!("/proc/{pid}")).exists()
    }

    fn event(on: bool, tool: &str) -> Result<Event, String> {
        Ok(Event::Night {
            on,
            tool: tool.into(),
        })
    }

    #[test]
    fn kelvin_scale() {
        assert_eq!(kelvin(0), 6500);
        assert_eq!(kelvin(60), 4400);
        assert_eq!(kelvin(100), 3000);
        assert_eq!(kelvin(200), 3000);
    }

    #[test]
    fn hyprsunset_on_hyprland() {
        assert_eq!(
            command(Some(Kind::Hyprland), &found, 60).unwrap(),
            ["/usr/bin/hyprsunset", "-t", "4400"]
        );
    }

    #[test]
    fn wlsunset_elsewhere() {
        let args = [
            "/usr/bin/wlsunset",
            "-t",
            "4400",
            "-T",
            "4401",
            "-S",
            "06:00",
            "-s",
            "18:00",
        ];
        assert_eq!(command(Some(Kind::Niri), &found, 60).unwrap(), args);
        let only_wlsunset = |prog: &str| found(prog).filter(|_| prog == "wlsunset");
        assert_eq!(
            command(Some(Kind::Hyprland), &only_wlsunset, 60).unwrap(),
            args
        );
    }

    #[test]
    fn command_without_tools_is_none() {
        assert_eq!(command(Some(Kind::Hyprland), &|_| None, 60), None);
        assert_eq!(command(None, &|_| None, 60), None);
        // hyprsunset solo sirve en Hyprland.
        let only_hyprsunset = |prog: &str| found(prog).filter(|_| prog == "hyprsunset");
        assert_eq!(command(Some(Kind::Sway), &only_hyprsunset, 60), None);
        assert_eq!(
            Night::new().apply(Some(Kind::Sway), true, 60, &only_hyprsunset),
            Err("no está instalado wlsunset ni hyprsunset".into())
        );
    }

    #[test]
    fn apply_starts_and_stops() {
        let dir = tempfile::tempdir().unwrap();
        let tool = script(dir.path(), "wlsunset", "exec sleep 30");
        let which = |prog: &str| (prog == "wlsunset").then(|| tool.clone());
        let kind = Some(Kind::Niri);
        let mut night = Night::new();
        let pid = |night: &Night| night.running.as_ref().unwrap().child.id();

        // Lo primero que manda la shell al arrancar: apagar sin haber prendido.
        assert_eq!(night.apply(kind, false, 60, &which), event(false, ""));
        assert!(night.running.is_none());

        assert_eq!(night.apply(kind, true, 60, &which), event(true, "wlsunset"));
        let first = pid(&night);
        assert!(alive(first));

        // Otra calidez reinicia el programa.
        assert_eq!(night.apply(kind, true, 80, &which), event(true, "wlsunset"));
        let second = pid(&night);
        assert!(!alive(first) && alive(second));

        assert_eq!(
            night.apply(kind, false, 80, &which),
            event(false, "wlsunset")
        );
        assert!(!alive(second));

        night.apply(kind, true, 60, &which).unwrap();
        let third = pid(&night);
        drop(night);
        assert!(!alive(third));
    }

    #[test]
    fn apply_reports_early_exit() {
        let dir = tempfile::tempdir().unwrap();
        let tool = script(dir.path(), "wlsunset", "echo sin gamma >&2; exit 1");
        let mut night = Night::new();
        let err = night
            .apply(None, true, 60, &|_| Some(tool.clone()))
            .unwrap_err();
        assert_eq!(err, "wlsunset terminó enseguida: sin gamma");
        assert!(night.running.is_none());
    }

    /// Un programa de mentira que se llama `name` en `/proc/<pid>/comm`: el script
    /// queda vivo (sin `exec`), así el nombre del proceso es el del script. Termina
    /// solo a los 30 s y no hereda la salida, por si un test falla sin cerrarlo.
    fn impostor(dir: &Path, name: &str) -> std::process::Child {
        let tool = script(dir, name, "for i in $(seq 30); do sleep 1; done");
        Command::new(tool)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    }

    /// Espera hasta 2 s a que `child` termine; devuelve si terminó.
    fn ended(child: &mut std::process::Child) -> bool {
        let limit = std::time::Instant::now() + Duration::from_secs(2);
        while std::time::Instant::now() < limit {
            if child.try_wait().unwrap().is_some() {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn pid_file_lives_in_the_runtime_dir() {
        let env = crate::compositor::Env::from([(
            "XDG_RUNTIME_DIR".to_string(),
            "/run/user/1000".to_string(),
        )]);
        assert_eq!(
            pid_file(&env),
            Some(PathBuf::from("/run/user/1000/smooty/night.pid"))
        );
        assert_eq!(pid_file(&crate::compositor::Env::new()), None);
        let empty = crate::compositor::Env::from([("XDG_RUNTIME_DIR".to_string(), String::new())]);
        assert_eq!(pid_file(&empty), None);
    }

    #[test]
    fn running_program_is_written_down() {
        let dir = tempfile::tempdir().unwrap();
        let tool = script(dir.path(), "wlsunset", "exec sleep 30");
        let file = dir.path().join("smooty/night.pid");
        let mut night = Night::with_pid_file(file.clone());
        night
            .apply(None, true, 60, &|_| Some(tool.clone()))
            .unwrap();
        let pid = night.running.as_ref().unwrap().child.id();
        assert_eq!(fs::read_to_string(&file).unwrap().trim(), pid.to_string());

        night
            .apply(None, false, 60, &|_| Some(tool.clone()))
            .unwrap();
        assert!(!file.exists());

        night
            .apply(None, true, 60, &|_| Some(tool.clone()))
            .unwrap();
        drop(night);
        assert!(!file.exists());
    }

    #[test]
    fn stale_program_is_killed() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("night.pid");
        for name in ["wlsunset", "hyprsunset"] {
            let mut old = impostor(dir.path(), name);
            fs::write(&file, format!("{}\n", old.id())).unwrap();
            kill_stale(&file);
            assert!(ended(&mut old), "{name} sigue vivo");
            assert!(!file.exists());
        }
    }

    #[test]
    fn stale_pid_of_another_program_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("night.pid");
        let mut other = impostor(dir.path(), "otro");
        fs::write(&file, other.id().to_string()).unwrap();
        kill_stale(&file);
        assert!(other.try_wait().unwrap().is_none(), "mató a otro programa");
        assert!(!file.exists());
        other.kill().unwrap();
        other.wait().unwrap();

        // Sin archivo o con basura adentro no pasa nada.
        kill_stale(&file);
        fs::write(&file, "no es un pid").unwrap();
        kill_stale(&file);
        assert!(!file.exists());
    }
}
