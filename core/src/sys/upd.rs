//! Actualizaciones del sistema: revisa qué paquetes tienen una versión nueva y las instala
//! todas («Actualizar todo»).
//!
//! Revisa con `checkupdates` (de pacman-contrib), que sincroniza una copia propia de las
//! bases de los repos (`CHECKUPDATES_DB`, en una carpeta privada de `XDG_RUNTIME_DIR`) sin
//! tocar la del sistema ni pedir contraseña, y con `paru -Qua` (o `yay -Qua`) para AUR. Lo
//! hace al arrancar si ya tocaba, cada «Revisar cada» horas (`revisar` en `config.json`) y
//! cuando la shell lo pide; lo último que se sabe queda en
//! `~/.config/smooty/actualizaciones.json`.
//!
//! «Actualizar todo» es una instalación de Paquetes (ver [`pkg`]): la misma contraseña por el
//! socket del ayudante, la misma salida y las mismas etapas, y una instalación a la vez
//! entre las dos. Corre `sudo -A pacman -Syu --noconfirm` y, si la tarjeta que se confirmó
//! incluía lo de AUR (`aur` en `upd_run`), con «Incluir AUR» (`incAur`) y paru o yay,
//! `<paru|yay> -Sua --noconfirm` con `--sudoflags -A` y el guion de makepkg.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::compositor::Env;
use crate::proto::{Event, Secret, UpdItem};
use crate::sys::pkg::{self, OneAtATime, Runner, Tools};
use crate::sys::{Emit, files};

/// `checkupdates`, con su ruta fija bajo la raíz de [`Tools`].
const CHECKUPDATES: &str = "/usr/bin/checkupdates";

/// `vercmp` (de pacman), con su ruta fija bajo la raíz de [`Tools`].
const VERCMP: &str = "/usr/bin/vercmp";

/// La base local de pacman: cambia cuando se instala o se actualiza algo.
const LOCAL_DB: &str = "/var/lib/pacman/local";

/// Dónde queda lo último que se sabe, dentro de la carpeta de la persona.
const SAVED: &str = ".config/smooty/actualizaciones.json";

/// La carpeta privada (en `XDG_RUNTIME_DIR/smooty/`) de la copia de las bases.
const DB_DIR: &str = "checkup-db";

const HOUR: u64 = 3_600_000;

/// Después de una revisión fallida (sin red, por ejemplo), cuándo se prueba de nuevo.
const RETRY: u64 = 15 * 60_000;

/// Cuánto puede tardar `checkupdates` (baja las bases) y `paru -Qua` (pregunta a AUR).
const CHECK_TIMEOUT: Duration = Duration::from_secs(300);
const AUR_TIMEOUT: Duration = Duration::from_secs(120);

/// Cada cuánto se vuelve a mirar la configuración y si cambió la base local.
const POLL: Duration = Duration::from_secs(60);

const NO_CHECKUPDATES: &str = "Falta pacman-contrib para revisar actualizaciones.";
const NO_FAKEROOT: &str = "Falta fakeroot para revisar actualizaciones.";
const CHECK_FAILED: &str =
    "No se pudieron revisar las actualizaciones: revisá la conexión y probá de nuevo.";
const AUR_FAILED: &str =
    "No se pudieron revisar las actualizaciones de AUR: revisá la conexión y probá de nuevo.";
const NO_RUNTIME: &str = "No se pudieron revisar las actualizaciones: falta XDG_RUNTIME_DIR.";

/// Pedidos para el trabajador de actualizaciones.
#[derive(Debug, PartialEq)]
pub enum UpdMsg {
    /// Revisar ya.
    Check,
    /// «Actualizar todo»; la contraseña es solo para esta vez. `aur`: si la tarjeta que se
    /// confirmó incluía lo de AUR.
    Run {
        id: u64,
        password: Secret,
        aur: bool,
    },
}

/// Lo que dice `config.json` de las actualizaciones.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Cada cuánto se revisa, en milisegundos (`revisar`: 1, 6 o 24 horas; 6 de fábrica).
    pub every: u64,
    /// Si «Actualizar todo» también actualiza AUR (`incAur`; prendido de fábrica).
    pub aur: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            every: 6 * HOUR,
            aur: true,
        }
    }
}

impl Settings {
    /// La de un `config.json` ya leído; lo que falta o no se entiende queda de fábrica.
    pub fn from_json(config: &Value) -> Settings {
        let text = |key: &str| match &config[key] {
            Value::String(s) => s.trim().to_string(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        };
        let hours = match text("revisar").as_str() {
            "1" => 1,
            "24" => 24,
            _ => 6,
        };
        Settings {
            every: hours * HOUR,
            aur: text("incAur") != "no",
        }
    }

    /// La de `~/.config/smooty/config.json`; sin carpeta o sin archivo, la de fábrica.
    pub fn load(home: Option<&Path>) -> Settings {
        home.and_then(|home| fs::read_to_string(home.join(".config/smooty/config.json")).ok())
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .map(|v| Settings::from_json(&v))
            .unwrap_or_default()
    }
}

/// Si `name` es un kernel: `linux` y sus variantes (`linux-lts`, `linux-zen`,
/// `linux-cachyos-bore`…), sin el firmware, los encabezados ni la documentación.
pub fn is_kernel(name: &str) -> bool {
    name == "linux"
        || (name.starts_with("linux-")
            && !name.starts_with("linux-firmware")
            && !name.ends_with("-headers")
            && !name.ends_with("-docs"))
}

/// Los paquetes de la salida de `checkupdates` o de `paru -Qua` (`nombre vieja -> nueva`),
/// con `repo`. Los que pacman ignora (`[ignored]`) no cuentan.
pub fn parse_updates(text: &str, repo: &str) -> Vec<UpdItem> {
    text.lines()
        .map(pkg::clean)
        .filter(|line| !line.contains("[ignored]"))
        .filter_map(
            |line| match line.split_whitespace().collect::<Vec<_>>()[..] {
                [name, old, "->", new] if pkg::valid_name(name) => Some(UpdItem {
                    name: name.into(),
                    old: old.into(),
                    new: new.into(),
                    repo: repo.into(),
                }),
                _ => None,
            },
        )
        .collect()
}

/// El paquete que dice `line` que se está instalando (`upgrading linux...`).
fn upgraded(line: &str) -> Option<&str> {
    let line = line.trim();
    ["upgrading ", "installing ", "reinstalling "]
        .iter()
        .find_map(|p| line.strip_prefix(p))?
        .strip_suffix("...")
}

/// Lo que se sabe de las actualizaciones (lo que se guarda).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Known {
    /// Cuándo se revisó bien por última vez (milisegundos desde 1970; 0: nunca).
    pub checked: u64,
    pub repo: Vec<UpdItem>,
    pub aur: Vec<UpdItem>,
    /// Bytes para bajar de los repos oficiales.
    pub download: u64,
}

impl Known {
    /// Lo guardado en la carpeta de la persona, si hay.
    fn load(home: Option<&Path>) -> Known {
        home.and_then(|home| fs::read_to_string(home.join(SAVED)).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn save(&self, home: Option<&Path>) {
        if let Some(home) = home
            && let Ok(text) = serde_json::to_string(self)
        {
            // Si no se puede guardar, se sabe igual hasta cerrar la sesión.
            let _ = files::write_atomic(&home.join(SAVED), text.as_bytes());
        }
    }

    /// Sin lo que ya no está pendiente según `installed` (nombre → versión instalada): lo
    /// que se actualizó o se desinstaló por otro lado. Dice si cambió algo.
    fn forget_done(&mut self, installed: &HashMap<String, String>) -> bool {
        let before = (self.repo.len(), self.aur.len());
        let pending = |i: &UpdItem| installed.get(&i.name) == Some(&i.old);
        self.repo.retain(pending);
        self.aur.retain(pending);
        before != (self.repo.len(), self.aur.len())
    }
}

/// Los paquetes instalados y su versión (`pacman -Q`).
fn installed(t: &Tools) -> Option<HashMap<String, String>> {
    let out = t.pacman(&["-Q"]).ok().filter(|out| out.status.success())?;
    Some(
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(name, version)| (name.to_string(), version.trim().to_string()))
            .collect(),
    )
}

/// Si `item` sigue pendiente según `installed` (nombre → versión instalada): está
/// instalado en una versión anterior a la nueva, según `vercmp` (de pacman). Sin `vercmp`,
/// si sigue en la versión vieja.
fn still_pending(t: &Tools, item: &UpdItem, installed: &HashMap<String, String>) -> bool {
    let Some(version) = installed.get(&item.name) else {
        return false;
    };
    let compared = t.program(VERCMP).and_then(|vercmp| {
        let mut command = t.command(&vercmp);
        command.args([version, &item.new]);
        let out = pkg::collect(command, Duration::from_secs(5)).ok()?;
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<i32>()
            .ok()
    });
    match compared {
        Some(order) => order < 0,
        None => *version == item.old,
    }
}

/// Revisa las actualizaciones de los repos (con la copia de las bases en `db`) y, si hay
/// paru o yay, las de AUR. Si fallan los repos, el motivo en palabras de la persona; si
/// falla solo AUR, lo de los repos y, aparte, el motivo (la lista de AUR queda vacía).
pub fn check(t: &Tools, db: &Path) -> Result<(Known, Option<String>), String> {
    check_in(t, db, CHECK_TIMEOUT, AUR_TIMEOUT)
}

/// Como [`check`], con cuánto puede tardar cada parte.
fn check_in(
    t: &Tools,
    db: &Path,
    repo_timeout: Duration,
    aur_timeout: Duration,
) -> Result<(Known, Option<String>), String> {
    let prog = t.program(CHECKUPDATES).ok_or(NO_CHECKUPDATES)?;
    // La carpeta es solo de este trabajador, que revisa de a una vez: un candado ahí lo dejó
    // una revisión que se cortó.
    let _ = fs::remove_file(db.join("db.lck"));
    let mut command = t.command(&prog);
    command.env("CHECKUPDATES_DB", db);
    // En su propio grupo: si tarda demasiado, se cortan también fakeroot y `pacman -Sy`.
    let out = pkg::collect_group(command, repo_timeout).map_err(|_| CHECK_FAILED)?;
    // 0: hay; 2: no hay; otra cosa: no pudo.
    let repo = match out.status.code() {
        Some(0) => parse_updates(&String::from_utf8_lossy(&out.stdout), ""),
        Some(2) => Vec::new(),
        _ if String::from_utf8_lossy(&out.stderr).contains("fakeroot") => {
            return Err(NO_FAKEROOT.into());
        }
        _ => return Err(CHECK_FAILED.into()),
    };
    let mut known = Known {
        repo,
        ..Known::default()
    };
    if !known.repo.is_empty() {
        // El repo y lo que hay que bajar salen de la copia recién sincronizada. Sin eso, la
        // lista se muestra igual.
        let db = db.to_string_lossy();
        let mut args = vec!["--dbpath", db.as_ref(), "--color", "never", "-Si", "--"];
        args.extend(known.repo.iter().map(|i| i.name.as_str()));
        if let Ok(out) = t.pacman(&args) {
            let info = pkg::size_field(&String::from_utf8_lossy(&out.stdout), "Download Size");
            for item in &mut known.repo {
                if let Some((repo, _, size)) = info.iter().find(|(_, name, _)| *name == item.name) {
                    item.repo.clone_from(repo);
                    known.download += size;
                }
            }
        }
    }
    let helper = t.helper();
    let Some(prog) = t
        .program(&format!("/usr/bin/{helper}"))
        .filter(|_| !helper.is_empty())
    else {
        return Ok((known, None));
    };
    let mut command = t.command(&prog);
    command.arg("-Qua");
    let Ok(out) = pkg::collect_group(command, aur_timeout) else {
        return Ok((known, Some(AUR_FAILED.into())));
    };
    known.aur = parse_updates(&String::from_utf8_lossy(&out.stdout), "aur");
    // Sin nada para actualizar sale con 1 y no dice nada.
    let said_error = String::from_utf8_lossy(&out.stderr)
        .lines()
        .any(|line| pkg::clean(line).trim_start().starts_with("error"));
    if !out.status.success() && known.aur.is_empty() && said_error {
        return Ok((known, Some(AUR_FAILED.into())));
    }
    Ok((known, None))
}

/// La copia privada de las bases: `<runtime>/smooty/checkup-db`.
fn db_dir(t: &Tools) -> Result<PathBuf, String> {
    let runtime = t.runtime.as_ref().ok_or(NO_RUNTIME)?;
    files::my_uid()
        .and_then(|uid| files::private_dir_in(runtime, DB_DIR, uid))
        .map_err(|e| format!("No se pudieron revisar las actualizaciones: {e}"))
}

/// El que revisa: lo que se sabe, si la última revisión falló y cuándo, y cómo estaba la
/// base local la última vez que se miró.
struct Checker<'a> {
    t: &'a Tools,
    home: Option<&'a Path>,
    emit: &'a dyn Fn(Event),
    known: Known,
    /// Cuándo falló la última revisión, y por qué.
    failed: Option<(u64, String)>,
    local: Option<SystemTime>,
}

impl Checker<'_> {
    /// Cuándo toca revisar.
    fn next(&self, settings: &Settings) -> u64 {
        match &self.failed {
            Some((at, _)) => at + RETRY.min(settings.every),
            None if self.known.checked == 0 => 0,
            None => self.known.checked + settings.every,
        }
    }

    fn send(&self, settings: &Settings, checking: bool) {
        (self.emit)(Event::UpdList {
            checked: self.known.checked,
            next: self.next(settings),
            repo: self.known.repo.clone(),
            aur: self.known.aur.clone(),
            download: self.known.download,
            checking,
            error: self
                .failed
                .as_ref()
                .map(|(_, e)| e.clone())
                .unwrap_or_default(),
        });
    }

    /// La fecha de la base local, si se puede leer.
    fn local_db(&self) -> Option<SystemTime> {
        fs::metadata(self.t.fixed(LOCAL_DB))
            .and_then(|m| m.modified())
            .ok()
    }

    /// Si la base local cambió (se instaló o se actualizó algo por otro lado), saca de la
    /// lista lo que ya no está pendiente y lo guarda. Dice si cambió la lista.
    fn refresh(&mut self) -> bool {
        let local = self.local_db();
        if local == self.local {
            return false;
        }
        self.local = local;
        let changed = installed(self.t).is_some_and(|installed| self.known.forget_done(&installed));
        if changed {
            self.known.save(self.home);
        }
        changed
    }

    /// Revisa: avisa que está revisando (con la lista anterior, sin lo que ya se actualizó) y
    /// después lo que encontró. Si falla, la lista anterior queda como estaba, con el error.
    fn check(&mut self, settings: &Settings, now: u64) {
        // Recién actualizado (o instalado algo por otro lado), lo que ya no está pendiente sale
        // antes de avisar; si la revisión falla, no vuelve.
        self.refresh();
        self.send(settings, true);
        // Sin checkupdates, eso es lo que hay que decir (antes que la carpeta).
        let result = match self.t.program(CHECKUPDATES) {
            None => Err(NO_CHECKUPDATES.to_string()),
            Some(_) => db_dir(self.t).and_then(|db| check(self.t, &db)),
        };
        match result {
            Ok((mut known, aur_error)) => {
                known.checked = now;
                // Si AUR no contestó, queda lo que se sabía de AUR y se prueba de nuevo como
                // con cualquier revisión fallida.
                if aur_error.is_some() {
                    known.aur = std::mem::take(&mut self.known.aur);
                    if let Some(installed) = installed(self.t) {
                        known.aur.retain(|i| still_pending(self.t, i, &installed));
                    }
                }
                self.known = known;
                self.failed = aur_error.map(|e| (now, e));
                self.known.save(self.home);
            }
            Err(e) => self.failed = Some((now, e)),
        }
        self.send(settings, false);
    }
}

/// Revisa cuando toca y cuando llega un pedido por `rx`, hasta que se suelta el `Sender`.
/// Al empezar manda lo que se sabe (y revisa enseguida si ya tocaba). `now` da la hora en
/// milisegundos desde 1970; cada `poll` como mucho vuelve a mirar la configuración y la base
/// local.
pub fn watch(
    t: &Tools,
    home: Option<&Path>,
    rx: &Receiver<()>,
    emit: &dyn Fn(Event),
    now: &dyn Fn() -> u64,
    poll: Duration,
) {
    let mut c = Checker {
        t,
        home,
        emit,
        known: Known::load(home),
        failed: None,
        local: None,
    };
    c.refresh();
    let mut asked = false;
    let mut first = true;
    loop {
        let settings = Settings::load(home);
        let at = now();
        if asked || c.next(&settings) <= at {
            c.check(&settings, at);
            // Lo que se pidió mientras tanto ya está contestado.
            while rx.try_recv().is_ok() {}
        } else if c.refresh() || first {
            c.send(&settings, false);
        }
        first = false;
        let wait = c.next(&settings).saturating_sub(now());
        asked = match rx.recv_timeout(poll.min(Duration::from_millis(wait.max(1)))) {
            Ok(()) => true,
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => return,
        };
    }
}

/// «Actualizar todo» (el pedido `id`): `sudo -A pacman -Syu --noconfirm` y, con `aur` y
/// paru o yay, `<paru|yay> -Sua --noconfirm`. Cuenta cómo va como una instalación de
/// Paquetes; el `ok` dice si se actualizó el kernel (`reboot`). Devuelve si llegó a correr
/// algo (para volver a revisar). Si falla después de que pacman actualizó el kernel, el
/// error también trae `reboot: true`.
pub fn upgrade(t: &Tools, id: u64, password: Secret, aur: bool, emit: &dyn Fn(Event)) -> bool {
    let fail = |msg: &str| emit(pkg::failed(id, msg));
    let Some(sudo) = t.program(pkg::SUDO) else {
        fail(pkg::NO_SUDO);
        return false;
    };
    let Some(pacman) = t.program(pkg::PACMAN) else {
        fail(pkg::NO_PACMAN);
        return false;
    };
    let helper = if aur { t.helper() } else { "" };
    let helper_prog = t
        .program(&format!("/usr/bin/{helper}"))
        .filter(|_| !helper.is_empty());
    let Some(ready) = pkg::authorize(t, id, &sudo, password, helper_prog.is_some(), emit) else {
        return false;
    };

    let mut runner = Runner::start(id, emit);
    let mut reboot = false;
    let mut seen = |line: &str| {
        reboot |= upgraded(line).is_some_and(is_kernel);
    };
    let mut command = t.command(&sudo);
    command
        .arg("-A")
        .arg(&pacman)
        .args(["-Syu", "--noconfirm", "--color", "never"]);
    let mut result = runner.step(command, &ready.askpass, true, &mut seen);
    if let Some(prog) = &helper_prog
        && result.as_ref().is_ok_and(|status| status.success())
    {
        let args = ["-Sua", "--noconfirm", "--color", "never"];
        let command = pkg::aur_command(t, prog, helper, &ready.wrapper, &args);
        // El de pacman lo muestra la shell al empezar; este, el que se ve en la tarjeta.
        runner.show(&format!("{helper} -Sua --noconfirm"));
        result = runner.step(command, &ready.askpass, false, &mut seen);
    }
    // Ya no hace falta: se borra antes de avisar cómo terminó.
    drop(ready);
    let mut done = runner.finish(result, |phase| Event::PkgState {
        id,
        state: "ok".into(),
        phase: phase.into(),
        pct: 100,
        error: String::new(),
        apps: Vec::new(),
        reboot: Some(reboot),
    });
    // Si pacman ya actualizó el kernel y después falló AUR, el error también lo dice.
    if let Event::PkgState {
        reboot: shown @ None,
        ..
    } = &mut done
        && reboot
    {
        *shown = Some(true);
    }
    emit(done);
    true
}

/// Milisegundos desde 1970.
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Atiende los pedidos hasta que se suelta el `Sender`: las revisiones van a su hilo (ver
/// [`watch`]) y «Actualizar todo» al suyo, con el turno de `turn` (una instalación a la vez
/// con Paquetes). Al terminar de actualizar, vuelve a revisar.
pub fn run(
    tools: Tools,
    home: Option<PathBuf>,
    turn: OneAtATime,
    rx: Receiver<UpdMsg>,
    emit: Emit,
    now: fn() -> u64,
    poll: Duration,
) {
    let tools = Arc::new(tools);
    let home = home.map(Arc::new);
    let (check_tx, check_rx) = mpsc::channel::<()>();
    {
        let (tools, home, emit) = (tools.clone(), home.clone(), emit.clone());
        thread::spawn(move || {
            watch(
                &tools,
                home.as_deref().map(PathBuf::as_path),
                &check_rx,
                &*emit,
                &now,
                poll,
            );
        });
    }
    for msg in rx {
        match msg {
            UpdMsg::Check => {
                let _ = check_tx.send(());
            }
            UpdMsg::Run { id, password, aur } => {
                let Some(guard) = turn.take() else {
                    emit(pkg::failed(id, pkg::BUSY));
                    continue;
                };
                // Lo de AUR, solo si la tarjeta que se confirmó lo incluía y sigue incluido.
                let aur = aur && Settings::load(home.as_deref().map(PathBuf::as_path)).aur;
                let (tools, check_tx) = (tools.clone(), check_tx.clone());
                pkg::spawn_install(guard, id, emit.clone(), move |emit| {
                    if upgrade(&tools, id, password, aur, emit) {
                        let _ = check_tx.send(());
                    }
                });
            }
        }
    }
}

/// El trabajador de verdad. No se lo espera al cerrar: una actualización puede tardar.
pub fn worker(env: Env, turn: OneAtATime, rx: Receiver<UpdMsg>, emit: Emit) {
    let home = env
        .get("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from);
    run(Tools::from_env(&env), home, turn, rx, emit, now_ms, POLL);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys::cmd::write_program;
    use crate::sys::pkg::{Parent, PkgMsg};
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};

    const CHECKUPDATES_OUT: &str = include_str!("../../tests/fixtures/upd/checkupdates.txt");
    const PARU_QUA: &str = include_str!("../../tests/fixtures/upd/paru-Qua.txt");
    const SI: &str = include_str!("../../tests/fixtures/upd/pacman-Si-updates.txt");
    const SYU: &str = include_str!("../../tests/fixtures/upd/pacman-Syu.txt");

    /// Herramientas con los programas de mentira de `<dir>/root/usr/bin` (sudo, pacman,
    /// checkupdates, paru, yay: nunca los de verdad) y una carpeta privada en `<dir>/run`.
    fn tools(dir: &Path) -> Tools {
        for d in ["bin", "run", "root/usr/bin", "root/var/lib/pacman/local"] {
            let d = dir.join(d);
            fs::create_dir_all(&d).unwrap();
            fs::set_permissions(&d, fs::Permissions::from_mode(0o700)).unwrap();
        }
        Tools {
            path: Some(dir.join("bin").to_string_lossy().into_owned()),
            root: dir.join("root"),
            exe: PathBuf::from("/bin/true"),
            runtime: Some(dir.join("run")),
            parent: Parent::Root,
            get: Arc::new(|url| panic!("no tenía que pedir {url}")),
        }
    }

    /// Un programa de mentira bajo la raíz que anota sus argumentos (y `CHECKUPDATES_DB`) en
    /// `<dir>/<name>.log` y después hace `body`.
    fn fake(dir: &Path, name: &str, body: &str) {
        let log = dir.join(format!("{name}.log"));
        write_program(
            &dir.join("root/usr/bin").join(name),
            &format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\n[ -n \"$CHECKUPDATES_DB\" ] && printf 'db=%s\\n' \"$CHECKUPDATES_DB\" >> '{}'\n{body}\n",
                log.display(),
                log.display()
            ),
        );
    }

    fn log(dir: &Path, name: &str) -> String {
        fs::read_to_string(dir.join(format!("{name}.log"))).unwrap_or_default()
    }

    /// Un archivo con `text` para que lo escupa un programa de mentira.
    fn file(dir: &Path, name: &str, text: &str) -> String {
        let path = dir.join(name);
        fs::write(&path, text).unwrap();
        path.display().to_string()
    }

    fn sink() -> (
        Arc<Mutex<Vec<Event>>>,
        impl Fn(Event) + Send + Sync + 'static,
    ) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = events.clone();
        (events, move |e| sink.lock().unwrap().push(e))
    }

    fn item(name: &str, old: &str, new: &str, repo: &str) -> UpdItem {
        UpdItem {
            name: name.into(),
            old: old.into(),
            new: new.into(),
            repo: repo.into(),
        }
    }

    #[test]
    fn kernels_are_linux_and_its_flavours() {
        for yes in [
            "linux",
            "linux-lts",
            "linux-zen",
            "linux-hardened",
            "linux-rt",
            "linux-cachyos-bore",
            "linux-rt-lts",
        ] {
            assert!(is_kernel(yes), "{yes}");
        }
        // El firmware, los encabezados y la documentación no son el kernel.
        for no in [
            "linux-firmware",
            "linux-firmware-intel",
            "linux-headers",
            "linux-lts-headers",
            "linux-zen-docs",
            "linux-api-headers",
            "util-linux",
            "linuxx",
            "",
        ] {
            assert!(!is_kernel(no), "{no}");
        }
        assert_eq!(upgraded("upgrading linux..."), Some("linux"));
        assert_eq!(upgraded("installing linux-zen..."), Some("linux-zen"));
        assert_eq!(upgraded("(2/4) Updating module dependencies..."), None);
        assert_eq!(upgraded("checking keyring..."), None);
    }

    #[test]
    fn checkupdates_and_paru_output_parse() {
        assert_eq!(
            parse_updates(CHECKUPDATES_OUT, ""),
            [
                item("linux", "6.18.1.arch1-1", "6.18.2.arch1-1", ""),
                item("mesa", "1:25.3.1-1", "1:25.3.2-1", ""),
                item("firefox", "146.0-1", "146.0.1-1", ""),
                item("linux-firmware", "20261201.abc-1", "20261215.def-1", ""),
            ]
        );
        // Lo ignorado no cuenta; los colores y lo que no tiene la forma, tampoco.
        let paru = format!(
            "{PARU_QUA}\u{1b}[1mzoom\u{1b}[0m 6.3-1 -> 6.4-1\n:: Looking for devel upgrades...\n-rf 1 -> 2\n"
        );
        assert_eq!(
            parse_updates(&paru, "aur"),
            [
                item("visual-studio-code-bin", "1.151.1-2", "1.152.0-1", "aur"),
                item("paru", "2.0.4-1", "2.1.0-1", "aur"),
                item("zoom", "6.3-1", "6.4-1", "aur"),
            ]
        );
    }

    #[test]
    fn settings_come_from_the_config() {
        let parse = |json: &str| Settings::from_json(&serde_json::from_str(json).unwrap());
        assert_eq!(parse("{}"), Settings::default());
        assert_eq!(Settings::default().every, 6 * HOUR);
        assert_eq!(parse(r#"{"revisar":"1"}"#).every, HOUR);
        assert_eq!(parse(r#"{"revisar":"24"}"#).every, 24 * HOUR);
        assert_eq!(parse(r#"{"revisar":24}"#).every, 24 * HOUR);
        assert_eq!(parse(r#"{"revisar":"7"}"#).every, 6 * HOUR);
        assert!(parse(r#"{"incAur":"si"}"#).aur);
        assert!(!parse(r#"{"incAur":"no"}"#).aur);
        let home = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(Some(home.path())), Settings::default());
        assert_eq!(Settings::load(None), Settings::default());
        fs::create_dir_all(home.path().join(".config/smooty")).unwrap();
        fs::write(
            home.path().join(".config/smooty/config.json"),
            r#"{"revisar":"1","incAur":"no","otra":1}"#,
        )
        .unwrap();
        assert_eq!(
            Settings::load(Some(home.path())),
            Settings {
                every: HOUR,
                aur: false
            }
        );
    }

    #[test]
    fn check_uses_a_private_db_copy_and_no_sudo() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let t = tools(d);
        fake(d, "sudo", "exit 0");
        fake(
            d,
            "checkupdates",
            &format!("/bin/cat '{}'", file(d, "cu.txt", CHECKUPDATES_OUT)),
        );
        fake(
            d,
            "pacman",
            &format!(
                "case \"$*\" in *-Si*) /bin/cat '{}';; esac",
                file(d, "si.txt", SI)
            ),
        );
        fake(
            d,
            "paru",
            &format!("/bin/cat '{}'", file(d, "qua.txt", PARU_QUA)),
        );
        let db = db_dir(&t).unwrap();
        assert_eq!(db, d.join("run/smooty/checkup-db"));
        assert_eq!(
            fs::metadata(&db).unwrap().permissions().mode() & 0o777,
            0o700
        );
        // Un candado que dejó una revisión cortada no la traba.
        fs::write(db.join("db.lck"), "").unwrap();
        let (known, aur_error) = check(&t, &db).unwrap();
        assert_eq!(aur_error, None);
        assert!(!db.join("db.lck").exists());
        assert_eq!(
            known.repo,
            [
                item("linux", "6.18.1.arch1-1", "6.18.2.arch1-1", "core"),
                item("mesa", "1:25.3.1-1", "1:25.3.2-1", "extra"),
                item("firefox", "146.0-1", "146.0.1-1", "extra"),
                item("linux-firmware", "20261201.abc-1", "20261215.def-1", "core"),
            ]
        );
        assert_eq!(
            known.aur,
            [
                item("visual-studio-code-bin", "1.151.1-2", "1.152.0-1", "aur"),
                item("paru", "2.0.4-1", "2.1.0-1", "aur"),
            ]
        );
        // 140.25 + 9.80 + 78.45 MiB + 2 KiB.
        assert_eq!(known.download, 147_062_784 + 10_276_045 + 82_260_787 + 2048);
        assert_eq!(known.checked, 0);
        assert_eq!(log(d, "checkupdates"), format!("\ndb={}\n", db.display()));
        assert_eq!(
            log(d, "pacman"),
            format!(
                "--dbpath {} --color never -Si -- linux mesa firefox linux-firmware\n",
                db.display()
            )
        );
        assert_eq!(log(d, "paru"), "-Qua\n");
        assert_eq!(log(d, "sudo"), "");
    }

    #[test]
    fn check_says_what_went_wrong() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let t = tools(d);
        let db = db_dir(&t).unwrap();
        assert_eq!(check(&t, &db), Err(NO_CHECKUPDATES.into()));
        // Sin nada para actualizar sale con 2 (y paru, con 1 y nada que decir).
        fake(d, "checkupdates", "exit 2");
        fake(d, "yay", "exit 1");
        assert_eq!(check(&t, &db), Ok((Known::default(), None)));
        assert_eq!(log(d, "pacman"), "");
        fake(
            d,
            "checkupdates",
            "echo '==> ERROR: Cannot fetch updates' >&2; exit 1",
        );
        assert_eq!(check(&t, &db), Err(CHECK_FAILED.into()));
        fake(
            d,
            "checkupdates",
            "echo '==> ERROR: Cannot find the fakeroot binary.' >&2; exit 1",
        );
        assert_eq!(check(&t, &db), Err(NO_FAKEROOT.into()));
        fake(d, "checkupdates", "exit 2");
        fake(
            d,
            "yay",
            "echo ' -> error: failed to get current version: Could not resolve host' >&2; exit 1",
        );
        fake(
            d,
            "yay",
            "echo 'error: Could not resolve host: aur.archlinux.org' >&2; exit 1",
        );
        // Si falla AUR, lo de los repos se sabe igual.
        fake(d, "checkupdates", "echo 'linux 1-1 -> 2-1'");
        let fresh = Known {
            repo: vec![item("linux", "1-1", "2-1", "")],
            ..Known::default()
        };
        assert_eq!(check(&t, &db), Ok((fresh.clone(), Some(AUR_FAILED.into()))));
        // Si AUR no contesta a tiempo, también.
        fake(d, "yay", "exec /bin/sleep 5");
        let start = std::time::Instant::now();
        assert_eq!(
            check_in(&t, &db, Duration::from_secs(5), Duration::from_millis(200)),
            Ok((fresh, Some(AUR_FAILED.into())))
        );
        assert!(start.elapsed() < Duration::from_secs(4));
    }

    /// Si falla AUR, de la lista de AUR anterior sale lo que ya está instalado en la versión
    /// nueva (o en una más nueva) y lo que se desinstaló.
    #[test]
    fn the_previous_aur_list_drops_what_got_updated() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().to_path_buf();
        let t = tools(&d);
        // Sin base local al arrancar: lo que filtra es la revisión, no el arranque.
        fs::remove_dir(t.fixed(LOCAL_DB)).unwrap();
        let home = d.join("home");
        let start = 1_000 * HOUR;
        Known {
            checked: start - 7 * HOUR,
            repo: vec![],
            aur: vec![
                item("paru", "1-1", "2-1", "aur"),
                item("zoom", "6.3-1", "6.4-1", "aur"),
                item("yay", "1-1", "2-1", "aur"),
                item("spotify", "1-1", "2-1", "aur"),
                item("ido", "1-1", "2-1", "aur"),
            ],
            download: 0,
        }
        .save(Some(&home));
        fake(&d, "checkupdates", "exit 2");
        fake(
            &d,
            "pacman",
            "printf 'paru 2-1\\nzoom 6.3-1\\nyay 3-1\\nspotify 1-5\\n'",
        );
        // Como el de pacman: -1, 0 o 1 (para estas versiones alcanza con `sort -V`).
        fake(
            &d,
            "vercmp",
            "if [ \"$1\" = \"$2\" ]; then echo 0; elif [ \"$(printf '%s\\n%s\\n' \"$1\" \"$2\" | /usr/bin/sort -V | /usr/bin/head -n1)\" = \"$1\" ]; then echo -1; else echo 1; fi",
        );
        fake(
            &d,
            "paru",
            "echo 'error: Could not resolve host' >&2; exit 1",
        );
        let (_, read) = clock();
        let (events, emit) = sink();
        let (tx, rx) = mpsc::channel();
        let worker = {
            let (t, home) = (t.clone(), home.clone());
            thread::spawn(move || {
                watch(
                    &t,
                    Some(&home),
                    &rx,
                    &emit,
                    &read,
                    Duration::from_millis(10),
                );
            })
        };
        wait_for(&events, 2);
        drop(tx);
        worker.join().unwrap();
        match &events.lock().unwrap()[1] {
            Event::UpdList { aur, error, .. } => {
                assert_eq!(
                    aur,
                    &[
                        item("zoom", "6.3-1", "6.4-1", "aur"),
                        item("spotify", "1-1", "2-1", "aur"),
                    ]
                );
                assert_eq!(error, AUR_FAILED);
            }
            other => panic!("{other:?}"),
        }
    }

    /// Si `checkupdates` no termina a tiempo se corta con todo lo que lanzó (fakeroot,
    /// `pacman -Sy`): nada queda sincronizando la copia con su candado puesto.
    #[test]
    fn a_slow_check_is_cut_with_everything_it_started() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let t = tools(d);
        let db = db_dir(&t).unwrap();
        let pid = d.join("hijo.pid");
        fake(
            d,
            "checkupdates",
            &format!(
                "/bin/sleep 30 &\necho $! > '{}'\n/bin/sleep 30",
                pid.display()
            ),
        );
        let start = std::time::Instant::now();
        assert_eq!(
            check_in(&t, &db, Duration::from_millis(300), Duration::from_secs(5)),
            Err(CHECK_FAILED.into())
        );
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{:?}",
            start.elapsed()
        );
        let child = fs::read_to_string(&pid).unwrap().trim().to_string();
        // Ya no está (o quedó como zombi): la señal tarda un instante en llegar.
        let alive = || {
            fs::read_to_string(format!("/proc/{child}/stat"))
                .is_ok_and(|stat| !stat.contains(") Z "))
        };
        let until = std::time::Instant::now() + Duration::from_secs(2);
        while alive() && std::time::Instant::now() < until {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(!alive(), "el hijo {child} de checkupdates sigue corriendo");
    }

    #[test]
    fn a_failed_aur_check_keeps_the_fresh_repos_and_the_previous_aur() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().to_path_buf();
        let t = tools(&d);
        let home = d.join("home");
        let start = 1_000 * HOUR;
        Known {
            checked: start - 7 * HOUR,
            repo: vec![item("mesa", "1-1", "2-1", "extra")],
            aur: vec![item("paru", "1-1", "2-1", "aur")],
            download: 10,
        }
        .save(Some(&home));
        fake(&d, "checkupdates", "echo 'linux 1-1 -> 2-1'");
        fake(
            &d,
            "pacman",
            "case \"$*\" in *-Si*) printf 'Repository : core\\nName : linux\\nDownload Size : 1.00 KiB\\n';; *) exit 1;; esac",
        );
        fake(
            &d,
            "paru",
            "echo 'error: Could not resolve host' >&2; exit 1",
        );
        let (_, read) = clock();
        let (events, emit) = sink();
        let (tx, rx) = mpsc::channel();
        let worker = {
            let (t, home) = (t.clone(), home.clone());
            thread::spawn(move || {
                watch(
                    &t,
                    Some(&home),
                    &rx,
                    &emit,
                    &read,
                    Duration::from_millis(10),
                );
            })
        };
        wait_for(&events, 2);
        drop(tx);
        worker.join().unwrap();
        match &events.lock().unwrap()[1] {
            Event::UpdList {
                checked,
                next,
                repo,
                aur,
                download,
                checking,
                error,
            } => {
                assert_eq!((*checked, *next), (start, start + RETRY));
                assert_eq!(repo, &[item("linux", "1-1", "2-1", "core")]);
                assert_eq!(aur, &[item("paru", "1-1", "2-1", "aur")]);
                assert_eq!((*download, *checking), (1024, false));
                assert_eq!(error, AUR_FAILED);
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(Known::load(Some(&home)).aur.len(), 1);
    }

    /// Un reloj que avanza a mano.
    fn clock() -> (Arc<AtomicU64>, impl Fn() -> u64) {
        let now = Arc::new(AtomicU64::new(1_000 * HOUR));
        let read = now.clone();
        (now, move || read.load(Ordering::SeqCst))
    }

    fn list(e: &Event) -> (u64, u64, usize, bool, String) {
        match e {
            Event::UpdList {
                checked,
                next,
                repo,
                aur,
                checking,
                error,
                ..
            } => (
                *checked,
                *next,
                repo.len() + aur.len(),
                *checking,
                error.clone(),
            ),
            other => panic!("{other:?}"),
        }
    }

    fn wait_for(events: &Mutex<Vec<Event>>, n: usize) {
        let start = std::time::Instant::now();
        while events.lock().unwrap().len() < n {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "{:?}",
                events.lock().unwrap()
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn checks_when_due_on_request_and_keeps_the_list_on_errors() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().to_path_buf();
        let t = tools(&d);
        let home = d.join("home");
        let out = file(&d, "cu.txt", "linux 1-1 -> 2-1\n");
        fake(&d, "checkupdates", &format!("/bin/cat '{out}'"));
        let (now, read) = clock();
        let (events, emit) = sink();
        let (tx, rx) = mpsc::channel();
        let worker = {
            let (t, home) = (t.clone(), home.clone());
            thread::spawn(move || {
                watch(
                    &t,
                    Some(&home),
                    &rx,
                    &emit,
                    &read,
                    Duration::from_millis(10),
                );
            })
        };
        let start = 1_000 * HOUR;
        // Nunca se revisó: revisa enseguida, avisando antes con lo que sabe (nada).
        wait_for(&events, 2);
        {
            let e = events.lock().unwrap();
            assert_eq!(list(&e[0]), (0, 0, 0, true, String::new()));
            assert_eq!(
                list(&e[1]),
                (start, start + 6 * HOUR, 1, false, String::new())
            );
        }
        assert_eq!(log(&d, "checkupdates").matches("db=").count(), 1);
        // Antes de las 6 h no vuelve a revisar.
        now.store(start + 6 * HOUR - 1, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(60));
        assert_eq!(events.lock().unwrap().len(), 2);
        // Sin red: avisa, pero la lista de antes queda; prueba de nuevo en 15 min.
        fake(
            &d,
            "checkupdates",
            "echo '==> ERROR: Cannot fetch updates' >&2; exit 1",
        );
        now.store(start + 6 * HOUR, Ordering::SeqCst);
        wait_for(&events, 4);
        {
            let e = events.lock().unwrap();
            assert_eq!(
                list(&e[2]),
                (start, start + 6 * HOUR, 1, true, String::new())
            );
            assert_eq!(
                list(&e[3]),
                (
                    start,
                    start + 6 * HOUR + RETRY,
                    1,
                    false,
                    CHECK_FAILED.into()
                )
            );
        }
        // Con red de nuevo, ↻ revisa ya.
        fake(&d, "checkupdates", "exit 2");
        now.store(start + 6 * HOUR + 60_000, Ordering::SeqCst);
        tx.send(()).unwrap();
        wait_for(&events, 6);
        let at = start + 6 * HOUR + 60_000;
        assert_eq!(
            list(&events.lock().unwrap()[5]),
            (at, at + 6 * HOUR, 0, false, String::new())
        );
        // Revisar cada 1 h: cambia cuándo toca.
        fs::write(
            home.join(".config/smooty/config.json"),
            r#"{"revisar":"1"}"#,
        )
        .unwrap();
        now.store(at + HOUR, Ordering::SeqCst);
        wait_for(&events, 8);
        drop(tx);
        worker.join().unwrap();
        // Lo último quedó guardado.
        let saved = Known::load(Some(&home));
        assert_eq!((saved.checked, saved.repo.len()), (at + HOUR, 0));
    }

    #[test]
    fn starts_with_what_it_knew_minus_what_got_updated_elsewhere() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().to_path_buf();
        let t = tools(&d);
        let home = d.join("home");
        let start = 1_000 * HOUR;
        Known {
            checked: start - HOUR,
            repo: vec![
                item("linux", "1-1", "2-1", "core"),
                item("mesa", "1-1", "2-1", "extra"),
            ],
            aur: vec![item("paru", "1-1", "2-1", "aur")],
            download: 10,
        }
        .save(Some(&home));
        // mesa ya se actualizó en una terminal.
        fake(&d, "pacman", "printf 'linux 1-1\\nmesa 2-1\\nparu 1-1\\n'");
        fake(&d, "checkupdates", "exit 2");
        let (now, read) = clock();
        let (events, emit) = sink();
        let (tx, rx) = mpsc::channel();
        let worker = {
            let (t, home) = (t.clone(), home.clone());
            thread::spawn(move || {
                watch(
                    &t,
                    Some(&home),
                    &rx,
                    &emit,
                    &read,
                    Duration::from_millis(10),
                );
            })
        };
        wait_for(&events, 1);
        thread::sleep(Duration::from_millis(50));
        {
            let e = events.lock().unwrap();
            assert_eq!(e.len(), 1, "{e:?}");
            assert_eq!(
                list(&e[0]),
                (start - HOUR, start + 5 * HOUR, 2, false, String::new())
            );
            assert_eq!(log(&d, "checkupdates"), "", "todavía no tocaba revisar");
        }
        // Se actualizó todo por otro lado: la base local cambió y la lista se achica sola.
        fake(&d, "pacman", "printf 'linux 2-1\\nmesa 2-1\\nparu 2-1\\n'");
        let local = t.fixed(LOCAL_DB);
        fs::remove_dir(&local).unwrap();
        thread::sleep(Duration::from_millis(20));
        fs::create_dir(&local).unwrap();
        wait_for(&events, 2);
        assert_eq!(list(&events.lock().unwrap()[1]).2, 0);
        now.store(start, Ordering::SeqCst);
        drop(tx);
        worker.join().unwrap();
    }

    /// Recién actualizado (la base local cambió) se pide revisar antes de que pase la vuelta
    /// que mira la base: el aviso de «revisando» ya sale sin lo que se actualizó, y si la
    /// revisión falla, lo actualizado igual no vuelve.
    #[test]
    fn a_check_right_after_updating_forgets_what_got_updated_first() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().to_path_buf();
        let t = tools(&d);
        let home = d.join("home");
        let start = 1_000 * HOUR;
        Known {
            checked: start - HOUR,
            repo: vec![item("linux", "1-1", "2-1", "core")],
            aur: vec![],
            download: 10,
        }
        .save(Some(&home));
        fake(&d, "pacman", "printf 'linux 1-1\\n'");
        let (_, read) = clock();
        let (events, emit) = sink();
        let (tx, rx) = mpsc::channel();
        let worker = {
            let (t, home) = (t.clone(), home.clone());
            // Una vuelta larga: solo el pedido la despierta.
            thread::spawn(move || {
                watch(&t, Some(&home), &rx, &emit, &read, Duration::from_secs(60));
            })
        };
        wait_for(&events, 1);
        assert_eq!(list(&events.lock().unwrap()[0]).2, 1);
        // «Actualizar todo» actualizó linux y la revisión de después falla (sin red).
        fake(&d, "pacman", "printf 'linux 2-1\\n'");
        let local = t.fixed(LOCAL_DB);
        fs::remove_dir(&local).unwrap();
        thread::sleep(Duration::from_millis(20));
        fs::create_dir(&local).unwrap();
        fake(&d, "checkupdates", "exit 1");
        tx.send(()).unwrap();
        wait_for(&events, 3);
        {
            let e = events.lock().unwrap();
            assert_eq!(e.len(), 3, "{e:?}");
            assert_eq!(
                list(&e[1]),
                (start - HOUR, start + 5 * HOUR, 0, true, String::new())
            );
            assert_eq!(
                list(&e[2]),
                (start - HOUR, start + RETRY, 0, false, CHECK_FAILED.into())
            );
        }
        // Y queda guardado sin linux.
        assert!(Known::load(Some(&home)).repo.is_empty());
        drop(tx);
        worker.join().unwrap();
    }

    #[test]
    fn upgrade_runs_pacman_then_aur_and_says_if_the_kernel_changed() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let t = tools(d);
        let syu = file(d, "syu.txt", SYU);
        // sudo valida y después corre lo que le piden.
        fake(d, "sudo", "[ \"$1\" = -k ] && exit 0; shift; exec \"$@\"");
        fake(d, "pacman", &format!("/bin/cat '{syu}'"));
        fake(d, "paru", "echo 'upgrading paru...'");
        fake(d, "makepkg", "exit 0");
        let (events, emit) = sink();
        assert!(upgrade(&t, 4, Secret("clave".into()), true, &emit));
        let events = events.lock().unwrap();
        let pacman = d.join("root/usr/bin/pacman");
        assert_eq!(
            log(d, "sudo"),
            format!(
                "-k -A -v\n-A {} -Syu --noconfirm --color never\n",
                pacman.display()
            )
        );
        assert_eq!(log(d, "pacman"), "-Syu --noconfirm --color never\n");
        let wrapper = d.join(format!(
            "run/smooty/pkg-{}/smooty-makepkg",
            std::process::id()
        ));
        assert_eq!(
            log(d, "paru"),
            format!(
                "-Sua --noconfirm --color never --skipreview --makepkg {} --sudoflags -A\n",
                wrapper.display()
            )
        );
        let states: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                Event::PkgState { id: 4, state, .. } => Some(state.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(states.first(), Some(&"validando"));
        assert_eq!(
            events.last(),
            Some(&Event::PkgState {
                id: 4,
                state: "ok".into(),
                phase: "instalando".into(),
                pct: 100,
                error: String::new(),
                apps: vec![],
                reboot: Some(true),
            })
        );
        let lines: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                Event::PkgOut { id: 4, line } => Some(line.as_str()),
                _ => None,
            })
            .collect();
        assert!(lines.contains(&"upgrading linux..."));
        // El comando de AUR, justo antes de lo que dice paru (el de pacman lo pone la shell
        // al empezar).
        assert_eq!(
            lines
                .iter()
                .filter(|l| l.starts_with("$ "))
                .collect::<Vec<_>>(),
            [&"$ paru -Sua --noconfirm"]
        );
        assert_eq!(
            lines[lines.len() - 2..],
            ["$ paru -Sua --noconfirm", "upgrading paru..."]
        );
        // No quedó nada de la instalación.
        let left: Vec<_> = fs::read_dir(t.runtime.as_ref().unwrap().join("smooty"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn upgrade_without_aur_without_kernel_and_when_pacman_fails() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let t = tools(d);
        fake(d, "sudo", "[ \"$1\" = -k ] && exit 0; shift; exec \"$@\"");
        fake(d, "pacman", "echo 'upgrading mesa...'");
        fake(d, "paru", "exit 0");
        // El último evento; el comando de AUR sale en la salida solo si AUR se corrió.
        let last = |aur: bool, cmd: &[&str]| {
            let (events, emit) = sink();
            upgrade(&t, 4, Secret("clave".into()), aur, &emit);
            let events = events.lock().unwrap();
            let shown: Vec<&str> = events
                .iter()
                .filter_map(|e| match e {
                    Event::PkgOut { line, .. } if line.starts_with("$ ") => Some(line.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(shown, cmd);
            events.last().unwrap().clone()
        };
        // Sin «Incluir AUR», solo pacman; sin linux, no hace falta reiniciar.
        match last(false, &[]) {
            Event::PkgState { state, reboot, .. } => {
                assert_eq!((state.as_str(), reboot), ("ok", Some(false)));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(log(d, "paru"), "");
        // pacman ocupado, sin red o con un conflicto: un error claro y AUR no se toca.
        for (said, msg) in [
            (
                "error: failed to init transaction (unable to lock database)",
                "Otro programa está instalando: probá en un rato.",
            ),
            (
                "error: failed to synchronize all databases (download library error)",
                "No se pudo bajar lo necesario: revisá la conexión y probá de nuevo.",
            ),
            (
                "error: failed to commit transaction (conflicting files)",
                "Hay archivos en conflicto y pacman no cambió nada: la salida dice cuáles.",
            ),
        ] {
            fake(d, "pacman", &format!("echo '{said}'; exit 1"));
            match last(true, &[]) {
                Event::PkgState {
                    state,
                    error,
                    reboot,
                    ..
                } => assert_eq!(
                    (state.as_str(), error.as_str(), reboot),
                    ("error", msg, None)
                ),
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(log(d, "paru"), "");
        // El kernel ya se actualizó y AUR falló: el error también dice que conviene reiniciar.
        fake(d, "pacman", "echo 'upgrading linux...'");
        fake(d, "paru", "echo 'error: failed to build zoom'; exit 1");
        match last(true, &["$ paru -Sua --noconfirm"]) {
            Event::PkgState {
                state,
                error,
                reboot,
                ..
            } => assert_eq!(
                (state.as_str(), error.as_str(), reboot),
                ("error", "failed to build zoom", Some(true))
            ),
            other => panic!("{other:?}"),
        }
        // Con el candado de pacman, ni se valida la contraseña.
        fs::write(t.fixed(pkg::LOCK), "").unwrap();
        let sudo_before = log(d, "sudo");
        let (events, emit) = sink();
        assert!(!upgrade(&t, 4, Secret("clave".into()), true, &emit));
        assert_eq!(
            *events.lock().unwrap(),
            [pkg::failed(
                4,
                "Otro programa está instalando: probá en un rato."
            )]
        );
        assert_eq!(log(d, "sudo"), sudo_before);
    }

    #[test]
    fn wrong_password_or_missing_tools_run_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let t = tools(d);
        let (events, emit) = sink();
        assert!(!upgrade(&t, 4, Secret("x".into()), true, &emit));
        fake(d, "sudo", "echo 'Sorry, try again.' >&2; exit 1");
        assert!(!upgrade(&t, 4, Secret("x".into()), true, &emit));
        fake(d, "pacman", "exit 0");
        assert!(!upgrade(&t, 4, Secret("mala".into()), true, &emit));
        assert!(!upgrade(&t, 4, Secret(String::new()), true, &emit));
        let states: Vec<(String, String)> = events
            .lock()
            .unwrap()
            .iter()
            .map(|e| match e {
                Event::PkgState { state, error, .. } => (state.clone(), error.clone()),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            states,
            [
                ("error".into(), pkg::NO_SUDO.into()),
                ("error".into(), pkg::NO_PACMAN.into()),
                ("validando".into(), String::new()),
                ("mal".into(), String::new()),
                ("mal".into(), String::new()),
            ]
        );
        assert_eq!(log(d, "sudo"), "-k -A -v\n");
        assert_eq!(log(d, "pacman"), "");
    }

    #[test]
    fn one_install_at_a_time_with_packages_and_checks_again_after() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().to_path_buf();
        let t = tools(&d);
        let gate = d.join("gate");
        // Un sudo que tarda en validar: mientras, Paquetes no puede instalar.
        fake(
            &d,
            "sudo",
            &format!(
                "if [ \"$1\" = -k ]; then while [ ! -e '{}' ]; do /bin/sleep 0.02; done; exit 0; fi; shift; exec \"$@\"",
                gate.display()
            ),
        );
        fake(&d, "pacman", "echo 'upgrading linux...'");
        fake(&d, "checkupdates", "exit 2");
        let turn = OneAtATime::default();
        let (events, emit) = sink();
        let emit: Emit = Arc::new(emit);
        let (tx, rx) = mpsc::channel();
        let (pkg_tx, pkg_rx) = mpsc::channel();
        let worker = {
            let (t, turn, emit) = (t.clone(), turn.clone(), emit.clone());
            thread::spawn(move || {
                run(
                    t,
                    None,
                    turn,
                    rx,
                    emit,
                    || 1_000 * HOUR,
                    Duration::from_millis(10),
                )
            })
        };
        let pkgs = {
            let (t, emit) = (t.clone(), emit.clone());
            thread::spawn(move || pkg::run(t, turn, pkg_rx, emit))
        };
        let count =
            |f: &dyn Fn(&Event) -> bool| events.lock().unwrap().iter().filter(|e| f(e)).count();
        let has = |f: &dyn Fn(&Event) -> bool, n: usize| {
            let start = std::time::Instant::now();
            while count(f) < n {
                assert!(
                    start.elapsed() < Duration::from_secs(5),
                    "{:?}",
                    events.lock().unwrap()
                );
                thread::sleep(Duration::from_millis(5));
            }
        };
        let is_list = |e: &Event| {
            matches!(
                e,
                Event::UpdList {
                    checking: false,
                    ..
                }
            )
        };
        has(&is_list, 1);
        tx.send(UpdMsg::Run {
            id: 1,
            password: Secret("clave".into()),
            aur: false,
        })
        .unwrap();
        has(
            &|e| matches!(e, Event::PkgState { id: 1, state, .. } if state == "validando"),
            1,
        );
        pkg_tx
            .send(PkgMsg::Install(pkg::Job {
                id: 2,
                name: "btop".into(),
                origin: "repo".into(),
                password: Secret("clave".into()),
            }))
            .unwrap();
        tx.send(UpdMsg::Run {
            id: 3,
            password: Secret("clave".into()),
            aur: false,
        })
        .unwrap();
        has(&|e| *e == pkg::failed(2, pkg::BUSY), 1);
        has(&|e| *e == pkg::failed(3, pkg::BUSY), 1);
        fs::write(&gate, "").unwrap();
        has(
            &|e| matches!(e, Event::PkgState { id: 1, state, reboot: Some(true), .. } if state == "ok"),
            1,
        );
        // Al terminar vuelve a revisar.
        has(&is_list, 2);
        drop((tx, pkg_tx));
        worker.join().unwrap();
        pkgs.join().unwrap();
    }

    /// Lo de AUR corre solo si la tarjeta que se confirmó lo mostraba (`aur`), «Incluir AUR»
    /// sigue prendido y hay paru o yay.
    #[test]
    fn aur_runs_only_when_the_confirmed_card_said_so() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().to_path_buf();
        let t = tools(&d);
        let home = d.join("home");
        fake(&d, "sudo", "[ \"$1\" = -k ] && exit 0; shift; exec \"$@\"");
        fake(&d, "pacman", "echo 'upgrading mesa...'");
        fake(&d, "paru", "echo 'upgrading zoom...'");
        fake(&d, "makepkg", "exit 0");
        fake(&d, "checkupdates", "exit 2");
        let (events, emit) = sink();
        let emit: Emit = Arc::new(emit);
        let (tx, rx) = mpsc::channel();
        let worker = {
            let (t, home) = (t.clone(), home.clone());
            thread::spawn(move || {
                run(
                    t,
                    Some(home),
                    OneAtATime::default(),
                    rx,
                    emit,
                    || 1_000 * HOUR,
                    Duration::from_millis(10),
                )
            })
        };
        // Las veces que se corrió `paru -Sua` (el que revisa también corre `paru -Qua`).
        let sua = || {
            log(&d, "paru")
                .lines()
                .filter(|l| l.starts_with("-Sua"))
                .count()
        };
        // Corre `id` y espera a que termine; dice qué comandos de AUR mostró.
        let upgrade = |id: u64, aur: bool| {
            tx.send(UpdMsg::Run {
                id,
                password: Secret("clave".into()),
                aur,
            })
            .unwrap();
            let start = std::time::Instant::now();
            loop {
                let e = events.lock().unwrap();
                if e.iter()
                    .any(|e| matches!(e, Event::PkgState { id: i, state, .. } if *i == id && state == "ok"))
                {
                    return e
                        .iter()
                        .filter_map(|e| match e {
                            Event::PkgOut { id: i, line } if *i == id && line.starts_with("$ ") => {
                                Some(line.clone())
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                }
                assert!(start.elapsed() < Duration::from_secs(5), "{e:?}");
                drop(e);
                thread::sleep(Duration::from_millis(5));
            }
        };
        // La tarjeta no tenía nada de AUR: no se corre aunque «Incluir AUR» esté prendido.
        assert!(upgrade(1, false).is_empty());
        assert_eq!(sua(), 0);
        // La tarjeta lo mostraba: se corre.
        assert_eq!(upgrade(2, true), ["$ paru -Sua --noconfirm"]);
        assert_eq!(sua(), 1);
        // Se apagó «Incluir AUR» después de confirmar: tampoco.
        fs::write(
            home.join(".config/smooty/config.json"),
            r#"{"incAur":"no"}"#,
        )
        .unwrap();
        assert!(upgrade(3, true).is_empty());
        assert_eq!(sua(), 1);
        drop(tx);
        worker.join().unwrap();
    }
}
