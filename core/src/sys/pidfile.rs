//! Pids de los programas que deja corriendo el núcleo, anotados en
//! `$XDG_RUNTIME_DIR/smooty/<nombre>.pid` para cerrarlos en el próximo arranque si el
//! núcleo muere sin poder hacerlo.
//!
//! Lo ideal sería que el sistema los matara junto con el núcleo (`PR_SET_PDEATHSIG`),
//! pero eso pide `prctl` en un `pre_exec`, que es `unsafe` y necesita `libc`: por eso
//! se anotan y se cosechan.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::compositor::Env;

/// Cada cuánto se mira si el proceso ya terminó.
const POLL: Duration = Duration::from_millis(20);

/// Dónde se anota el pid de `name`: `$XDG_RUNTIME_DIR/smooty/<name>.pid`.
pub fn path(env: &Env, name: &str) -> Option<PathBuf> {
    under(env.get("XDG_RUNTIME_DIR").map(String::as_str), name)
}

/// Como `path`, con el entorno de este proceso: para las fuentes, que no reciben un
/// `Env`. En `serve` los dos son el mismo.
pub fn path_from_process(name: &str) -> Option<PathBuf> {
    under(std::env::var("XDG_RUNTIME_DIR").ok().as_deref(), name)
}

fn under(runtime: Option<&str>, name: &str) -> Option<PathBuf> {
    runtime
        .filter(|dir| !dir.is_empty())
        .map(|dir| Path::new(dir).join(format!("smooty/{name}.pid")))
}

/// Anota `pid` en `file`, creando la carpeta. Si no se puede, el programa anda igual:
/// solo se pierde la limpieza del próximo arranque.
pub fn save(file: &Path, pid: u32) {
    if let Some(dir) = file.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(file, format!("{pid}\n"));
}

/// Borra `file`, si está.
pub fn clear(file: &Path) {
    let _ = fs::remove_file(file);
}

/// Borra `file` solo si todavía tiene `pid`: en una recarga de la shell conviven un rato el
/// núcleo viejo y el nuevo, y el nuevo puede haber anotado ya el suyo.
pub fn clear_own(file: &Path, pid: u32) {
    if fs::read_to_string(file).is_ok_and(|text| text.trim().parse() == Ok(pid)) {
        clear(file);
    }
}

/// Si el proceso `pid` existe y no es un zombi.
pub fn alive(pid: u32) -> bool {
    fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
        stat.rsplit_once(')')
            .is_some_and(|(_, rest)| !rest.trim_start().starts_with(['Z', 'X']))
    })
}

/// Le manda la señal `sig` (`TERM`, `INT`, `KILL`…) a `pid` con el programa `kill`.
/// Devuelve si `kill` salió con 0.
pub fn signal(pid: u32, sig: &str) -> bool {
    Command::new("kill")
        .args(["-s", sig, &pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Cierra el programa que dejó anotado en `file` un núcleo anterior (muerto por una
/// señal, por ejemplo) y borra `file`. Solo le manda `sig` si el pid sigue siendo de
/// uno de `comms` (según `/proc/<pid>/comm`): el número puede haber pasado a otro
/// proceso. Después espera hasta `wait` a que termine.
pub fn reap(file: &Path, comms: &[&str], sig: &str, wait: Duration) {
    let Ok(text) = fs::read_to_string(file) else {
        return;
    };
    clear(file);
    let Ok(pid) = text.trim().parse::<u32>() else {
        return;
    };
    let comm = fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
    if !comms.contains(&comm.trim()) || !signal(pid, sig) {
        return;
    }
    let limit = Instant::now() + wait;
    while alive(pid) && Instant::now() < limit {
        thread::sleep(POLL);
    }
}

/// Un programa hijo que queda corriendo, con su pid anotado en `file` mientras vive.
/// Al soltarlo se lo mata, se lo espera y se borra el archivo (si todavía tiene su
/// pid: otro arrancado después puede haberlo pisado); también si el hilo que lo tenía
/// entra en pánico.
pub struct Tracked {
    child: Child,
    file: Option<PathBuf>,
}

impl Tracked {
    /// Arranca `command` y anota su pid en `file`, si hay dónde.
    pub fn spawn(command: &mut Command, file: Option<PathBuf>) -> io::Result<Tracked> {
        let child = command.spawn()?;
        if let Some(file) = &file {
            save(file, child.id());
        }
        Ok(Tracked { child, file })
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    pub fn child(&mut self) -> &mut Child {
        &mut self.child
    }
}

impl Drop for Tracked {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(file) = &self.file {
            clear_own(file, self.child.id());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Child;

    fn env(pairs: &[(&str, &str)]) -> Env {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    /// Un `sleep` que ya figura como tal en `/proc/<pid>/comm`: `spawn` puede volver
    /// antes de que el núcleo del sistema le cambie el nombre.
    fn sleeper() -> Child {
        let child = Command::new("sleep")
            .arg("30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let comm = format!("/proc/{}/comm", child.id());
        let limit = Instant::now() + Duration::from_secs(5);
        while fs::read_to_string(&comm).unwrap().trim() != "sleep" {
            assert!(Instant::now() < limit, "no arrancó sleep");
            thread::sleep(POLL);
        }
        child
    }

    #[test]
    fn path_lives_in_the_runtime_dir() {
        let runtime = env(&[("XDG_RUNTIME_DIR", "/run/user/1000")]);
        assert_eq!(
            path(&runtime, "night"),
            Some(PathBuf::from("/run/user/1000/smooty/night.pid"))
        );
        assert_eq!(
            path(&runtime, "clip"),
            Some(PathBuf::from("/run/user/1000/smooty/clip.pid"))
        );
        assert_eq!(path(&Env::new(), "night"), None);
        assert_eq!(path(&env(&[("XDG_RUNTIME_DIR", "")]), "night"), None);
    }

    #[test]
    fn save_creates_the_folder_and_clear_removes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("smooty/rec.pid");
        save(&file, 1234);
        assert_eq!(fs::read_to_string(&file).unwrap().trim(), "1234");
        clear(&file);
        assert!(!file.exists());
        // Borrar lo que no está no hace nada.
        clear(&file);
    }

    #[test]
    fn alive_and_signal() {
        assert!(alive(std::process::id()));
        let mut child = sleeper();
        let pid = child.id();
        assert!(alive(pid));
        assert!(signal(pid, "TERM"));
        child.wait().unwrap();
        assert!(!alive(pid));
        // El proceso ya no existe: `kill` falla.
        assert!(!signal(pid, "TERM"));
    }

    #[test]
    fn reap_signals_only_matching_comm() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("prueba.pid");

        let mut child = sleeper();
        save(&file, child.id());
        let start = Instant::now();
        reap(&file, &["sleep"], "TERM", Duration::from_secs(1));
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "{:?}",
            start.elapsed()
        );
        assert!(!alive(child.id()), "sigue vivo");
        assert!(!file.exists());
        child.wait().unwrap();

        let mut other = sleeper();
        save(&file, other.id());
        reap(&file, &["otro"], "TERM", Duration::from_secs(1));
        assert!(other.try_wait().unwrap().is_none(), "mató a otro programa");
        assert!(!file.exists());
        other.kill().unwrap();
        other.wait().unwrap();
    }

    #[test]
    fn tracked_child_is_written_down_and_killed_on_drop() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("smooty/net.pid");
        let tracked = Tracked::spawn(
            Command::new("sleep").arg("30").stdin(Stdio::null()),
            Some(file.clone()),
        )
        .unwrap();
        let pid = tracked.id();
        assert_eq!(fs::read_to_string(&file).unwrap().trim(), pid.to_string());
        assert!(alive(pid));
        drop(tracked);
        assert!(!alive(pid));
        assert!(!file.exists());
    }

    #[test]
    fn an_old_child_does_not_erase_the_new_one_s_pid() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("net.pid");
        let spawn = || {
            Tracked::spawn(
                Command::new("sleep").arg("30").stdin(Stdio::null()),
                Some(file.clone()),
            )
            .unwrap()
        };
        let old = spawn();
        let new = spawn();
        drop(old);
        assert_eq!(
            fs::read_to_string(&file).unwrap().trim(),
            new.id().to_string()
        );
        drop(new);
        assert!(!file.exists());
    }

    #[test]
    fn tracked_child_dies_with_a_panicking_thread() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("net.pid");
        let thread_file = file.clone();
        let pid = std::thread::spawn(move || {
            let tracked = Tracked::spawn(
                Command::new("sleep").arg("30").stdin(Stdio::null()),
                Some(thread_file),
            )
            .unwrap();
            std::panic::panic_any(tracked.id());
        })
        .join()
        .unwrap_err();
        let pid = *pid.downcast::<u32>().unwrap();
        assert!(!alive(pid));
        assert!(!file.exists());
    }

    #[test]
    fn clear_own_leaves_another_pid() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("rec.pid");
        save(&file, 1234);
        // En una recarga, el núcleo nuevo puede haber anotado ya el suyo.
        clear_own(&file, 99);
        assert_eq!(fs::read_to_string(&file).unwrap().trim(), "1234");
        clear_own(&file, 1234);
        assert!(!file.exists());
        clear_own(&file, 1234);
    }

    #[test]
    fn reap_ignores_missing_or_garbage() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("prueba.pid");
        reap(&file, &["sleep"], "TERM", Duration::from_secs(1));
        fs::write(&file, "no es un pid").unwrap();
        reap(&file, &["sleep"], "TERM", Duration::from_secs(1));
        assert!(!file.exists());
    }
}
