//! El perfil de energía de power-profiles-daemon, por D-Bus.
//!
//! Se lee y se cambia con `busctl` (de systemd): con `--json` su salida se lee sin adivinar,
//! y anda igual con tuned-ppd, que da el mismo servicio sin `powerprofilesctl`. Los cambios
//! (de otro programa, o de la batería) se escuchan con `gdbus monitor` (de glib2):
//! `busctl monitor` pide ser root en el bus del sistema, como en logind. Si `gdbus` no está o
//! se cae, se vuelve a leer cada `POLL`: es una llamada corta.
//!
//! Corre un solo `gdbus`: con el servicio, el que lo escucha a él; sin servicio (con tlp, por
//! ejemplo, no aparece nunca), el que escucha al bus, que avisa cuando uno de los dos nombres
//! cambia de dueño. Al aparecer o irse el servicio se pasa de uno al otro.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::compositor::Env;
use crate::proto::Event;
use crate::sys::cmd;
use crate::sys::pidfile::{self, Tracked};

/// El nombre de ahora (power-profiles-daemon 0.20 o más nuevo) y el de antes, con su ruta.
/// La interfaz se llama como el servicio.
const SERVICES: [(&str, &str); 2] = [
    (
        "org.freedesktop.UPower.PowerProfiles",
        "/org/freedesktop/UPower/PowerProfiles",
    ),
    ("net.hadess.PowerProfiles", "/net/hadess/PowerProfiles"),
];

/// El bus mismo: avisa (`NameOwnerChanged`) cuando un nombre aparece o se va.
const BUS: &str = "org.freedesktop.DBus";

/// Los perfiles que se pueden pedir.
pub const PROFILES: [&str; 3] = ["power-saver", "balanced", "performance"];

/// Lo que se avisa si no contesta el servicio.
pub const MISSING: &str = "Falta power-profiles-daemon.";

/// Cuánto se espera a `busctl`.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Cada cuánto se vuelve a leer si no se puede escuchar.
const POLL: Duration = Duration::from_secs(10);

/// La primera espera para volver a arrancar `gdbus` si se cae; se duplica hasta `MAX_RETRY`.
const RETRY: Duration = Duration::from_secs(1);
const MAX_RETRY: Duration = Duration::from_secs(60);

/// Las esperas del trabajador.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// Cada cuánto se vuelve a leer mientras no se escucha.
    pub poll: Duration,
    /// La primera espera para volver a escuchar.
    pub retry: Duration,
}

/// Pedidos para el trabajador del perfil de energía.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PowerMsg {
    /// Pasar a este perfil.
    Set(String),
}

/// Los programas que se usan, con su ruta fija.
pub struct Tools {
    pub busctl: PathBuf,
    pub gdbus: PathBuf,
}

impl Tools {
    /// `/usr/bin/busctl` y `/usr/bin/gdbus`; con `SMOOTY_ROOT` (no vacío), colgando de esa
    /// carpeta, como las demás rutas fijas.
    pub fn from_env(env: &Env) -> Tools {
        let root = env
            .get("SMOOTY_ROOT")
            .filter(|root| !root.is_empty())
            .map_or("/", String::as_str);
        let root = PathBuf::from(root);
        Tools {
            busctl: root.join("usr/bin/busctl"),
            gdbus: root.join("usr/bin/gdbus"),
        }
    }
}

/// El perfil en uso y los que hay, de la salida de `busctl --json=short get-property …
/// ActiveProfile Profiles`: una línea por propiedad.
pub fn parse(out: &str) -> Option<(String, Vec<String>)> {
    let mut lines = out
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(serde_json::from_str::<Value>);
    let active = lines.next()?.ok()?;
    let profiles = lines.next()?.ok()?;
    let current = active["data"].as_str()?.to_string();
    let available = profiles["data"]
        .as_array()?
        .iter()
        .filter_map(|p| p["Profile"]["data"].as_str().map(String::from))
        .collect();
    Some((current, available))
}

/// Lee el perfil del servicio `first` o, si no contesta, del otro. Devuelve también cuál
/// contestó.
fn read(tools: &Tools, first: usize) -> Option<(String, Vec<String>, usize)> {
    [first, 1 - first].into_iter().find_map(|i| {
        let (service, path) = SERVICES[i];
        let args = [
            "--system",
            "--json=short",
            "get-property",
            service,
            path,
            service,
            "ActiveProfile",
            "Profiles",
        ];
        let out = cmd::run(&tools.busctl, &args, TIMEOUT).ok()?;
        let (current, available) = parse(&out)?;
        Some((current, available, i))
    })
}

/// Pide el perfil `profile` al servicio `i`.
fn set(tools: &Tools, i: usize, profile: &str) -> Result<(), String> {
    if !PROFILES.contains(&profile) {
        return Err(format!("perfil desconocido: {profile}"));
    }
    let (service, path) = SERVICES[i];
    // Sin preguntar: un pedido de polkit sin agente esperaría hasta el tiempo límite.
    let args = [
        "--system",
        "--allow-interactive-authorization=no",
        "set-property",
        service,
        path,
        service,
        "ActiveProfile",
        "s",
        profile,
    ];
    cmd::run(&tools.busctl, &args, TIMEOUT)
        .map(drop)
        .map_err(|e| e.to_string())
}

/// El evento con lo que se lee ahora (del servicio `service`, o del otro, que pasa a ser
/// `service`) y `error`, si falló un cambio. Sin servicio, el error es que falta.
fn state(tools: &Tools, service: &mut usize, error: Option<String>) -> Event {
    match read(tools, *service) {
        Some((current, available, i)) => {
            *service = i;
            Event::PowerProfile {
                current,
                available,
                error: error.unwrap_or_default(),
            }
        }
        None => Event::PowerProfile {
            current: String::new(),
            available: Vec::new(),
            error: MISSING.into(),
        },
    }
}

/// Lo que le llega al trabajador.
enum Input {
    Msg(PowerMsg),
    /// `gdbus` dijo algo: puede haber cambiado el perfil, o aparecido o desaparecido el
    /// servicio.
    Changed,
    /// El `gdbus` con este pid cerró su salida.
    Deaf(u32),
    /// Se soltó el `Sender` de los pedidos.
    Closed,
}

/// Qué escucha `gdbus`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Watch {
    /// El servicio que contestó (índice de `SERVICES`).
    Service(usize),
    /// El bus, hasta que aparezca uno de los dos nombres (no se sabe cuál).
    Bus,
}

/// A quién escuchar después de leer `last` del servicio `service`.
fn watch(last: &Event, service: usize) -> Watch {
    match last {
        Event::PowerProfile { available, .. } if !available.is_empty() => Watch::Service(service),
        _ => Watch::Bus,
    }
}

/// `gdbus` escuchando lo que dice `watch`; lo que imprima llega como `Changed` (del bus, solo
/// lo que importa, ver `ours`: el resto son otros programas que se conectan).
/// `None` si no arranca.
fn listen(tools: &Tools, env: &Env, watch: Watch, tx: &Sender<Input>) -> Option<Tracked> {
    // Uno que haya quedado de un núcleo anterior, escuchara lo que escuchara.
    for name in ["power-0", "power-1", "power-bus"] {
        if let Some(file) = pidfile::path(env, name) {
            pidfile::reap(&file, &["gdbus"], "TERM", Duration::from_secs(1));
        }
    }
    let (dest, name) = match watch {
        Watch::Service(i) => (SERVICES[i].0, format!("power-{i}")),
        Watch::Bus => (BUS, "power-bus".to_string()),
    };
    let mut command = Command::new(&tools.gdbus);
    command
        .args(["monitor", "--system", "--dest", dest])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = Tracked::spawn(&mut command, pidfile::path(env, &name)).ok()?;
    let only_ours = watch == Watch::Bus;
    forward_lines(
        child.id(),
        child.child().stdout.take(),
        only_ours,
        tx.clone(),
    );
    Some(child)
}

/// Si una línea de `gdbus` escuchando al bus importa: nombra a uno de los servicios, o es la
/// de cuando empieza a escuchar (dice quién es el dueño del bus). Esa hace leer una vez más, por
/// si el servicio apareció entre la primera lectura y la suscripción.
fn ours(line: &str) -> bool {
    SERVICES.iter().any(|(name, _)| line.contains(name))
        || line.starts_with(&format!("The name {BUS} is owned by"))
}

/// Manda un `Changed` por línea de `out` (con `only_ours`, solo por las que nombran a uno de
/// los servicios) y, al cerrarse, `Deaf(pid)`.
fn forward_lines(pid: u32, out: Option<ChildStdout>, only_ours: bool, tx: Sender<Input>) {
    thread::spawn(move || {
        if let Some(out) = out {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if only_ours && !ours(&line) {
                    continue;
                }
                if tx.send(Input::Changed).is_err() {
                    return;
                }
            }
        }
        let _ = tx.send(Input::Deaf(pid));
    });
}

/// Atiende los pedidos hasta que se suelta el `Sender`.
pub fn worker(env: Env, rx: Receiver<PowerMsg>, emit: &dyn Fn(Event)) {
    let timing = Timing {
        poll: POLL,
        retry: RETRY,
    };
    run(&env, rx, emit, timing);
}

/// Como `worker`, con otras esperas.
pub fn run(env: &Env, rx: Receiver<PowerMsg>, emit: &dyn Fn(Event), timing: Timing) {
    let tools = Tools::from_env(env);
    // El servicio que contestó la última vez.
    let mut service = 0;
    let mut last = state(&tools, &mut service, None);
    emit(last.clone());

    let (tx, inputs) = mpsc::channel();
    let mut watching = watch(&last, service);
    let mut monitor = listen(&tools, env, watching, &tx);
    // Si no hay `gdbus`, cuándo probar de nuevo y cuánto esperar la próxima vez.
    let mut backoff = timing.retry;
    let mut retry_at = monitor.is_none().then(|| Instant::now() + backoff);
    {
        let tx = tx.clone();
        thread::spawn(move || {
            for msg in rx {
                let _ = tx.send(Input::Msg(msg));
            }
            let _ = tx.send(Input::Closed);
        });
    }
    // Lo que llegó mientras se juntaba una ráfaga y queda por atender.
    let mut pending: VecDeque<Input> = VecDeque::new();
    loop {
        let input = match pending.pop_front() {
            Some(input) => Ok(input),
            // Escuchando, se espera sin límite; si no, se vuelve a leer cada tanto.
            None => match retry_at {
                None => inputs.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(at) => {
                    let until = at.saturating_duration_since(Instant::now());
                    inputs.recv_timeout(until.min(timing.poll))
                }
            },
        };
        match input {
            // Siempre se contesta, para que la shell no se quede esperando.
            Ok(Input::Msg(PowerMsg::Set(profile))) => {
                let error = set(&tools, service, &profile)
                    .err()
                    .map(|e| format!("No se pudo cambiar el perfil de energía: {e}"));
                last = state(&tools, &mut service, error);
                emit(last.clone());
            }
            Ok(Input::Changed) | Err(RecvTimeoutError::Timeout) => {
                if matches!(input, Ok(Input::Changed)) {
                    backoff = timing.retry;
                }
                // Una ráfaga de señales se atiende con una sola lectura.
                while let Ok(more) = inputs.try_recv() {
                    if !matches!(more, Input::Changed) {
                        pending.push_back(more);
                    }
                }
                let now = state(&tools, &mut service, None);
                if now != last {
                    emit(now.clone());
                    last = now;
                }
                if retry_at.is_some_and(|at| Instant::now() >= at) {
                    watching = watch(&last, service);
                    monitor = listen(&tools, env, watching, &tx);
                    backoff = (backoff * 2).min(MAX_RETRY);
                    retry_at = monitor.is_none().then(|| Instant::now() + backoff);
                }
            }
            Ok(Input::Deaf(pid)) => {
                if monitor.as_ref().is_some_and(|m| m.id() == pid) {
                    monitor = None;
                    if retry_at.is_none() {
                        retry_at = Some(Instant::now() + backoff);
                    }
                }
            }
            Ok(Input::Closed) | Err(RecvTimeoutError::Disconnected) => break,
        }
        // Apareció o se fue el servicio: se escucha lo otro (antes se suelta el de ahora).
        let want = watch(&last, service);
        if monitor.is_some() && want != watching {
            drop(monitor.take());
            watching = want;
            monitor = listen(&tools, env, watching, &tx);
            retry_at = monitor.is_none().then(|| Instant::now() + backoff);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;
    use std::time::Instant;

    const GET: &str = include_str!("../../tests/fixtures/power/get-property.jsonl");
    const MISSING_SERVICE: &str = include_str!("../../tests/fixtures/power/missing.txt");
    const MONITOR: &str = include_str!("../../tests/fixtures/power/gdbus-monitor.txt");

    fn all() -> Vec<String> {
        PROFILES.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn parse_busctl_json() {
        assert_eq!(parse(GET), Some(("balanced".into(), all())));
        // Sin ventilador ni plataforma, solo dos perfiles.
        let two = r#"{"type":"s","data":"power-saver"}
{"type":"aa{sv}","data":[{"Profile":{"type":"s","data":"power-saver"},"Driver":{"type":"s","data":"placeholder"}},{"Profile":{"type":"s","data":"balanced"},"Driver":{"type":"s","data":"placeholder"}}]}
"#;
        assert_eq!(
            parse(two),
            Some((
                "power-saver".into(),
                vec!["power-saver".into(), "balanced".into()]
            ))
        );
        for bad in ["", MISSING_SERVICE, r#"{"type":"s","data":"balanced"}"#] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    /// El trabajador con un `busctl` y un `gdbus` de mentira. `busctl` contesta desde
    /// `service` (el nombre que da el servicio; sin el archivo, ninguno), `active` y
    /// `profiles`, cambia `active` (salvo con `deny`) y anota sus argumentos en `args`.
    /// `gdbus` imprime lo que se deje en `say`.
    struct Fake {
        dir: tempfile::TempDir,
        tx: Option<Sender<PowerMsg>>,
        events: Receiver<Event>,
        worker: Option<thread::JoinHandle<()>>,
    }

    impl Fake {
        fn start(service: Option<&str>, gdbus: Gdbus, poll: Duration) -> Fake {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().display().to_string();
            let profiles = GET.lines().nth(1).unwrap();
            fs::write(dir.path().join("profiles"), format!("{profiles}\n")).unwrap();
            fs::write(dir.path().join("active"), "balanced").unwrap();
            if let Some(service) = service {
                fs::write(dir.path().join("service"), service).unwrap();
            }
            let missing = MISSING_SERVICE.trim().replace("'", "");
            cmd::write_program(
                &dir.path().join("busctl"),
                &format!(
                    "#!/bin/sh\n\
                     echo \"$*\" >> {root}/args\n\
                     verb=; svc=; last=\n\
                     for a; do case $a in --*) ;; *)\n\
                     if [ -z \"$verb\" ]; then verb=$a; elif [ -z \"$svc\" ]; then svc=$a; fi; last=$a;;\n\
                     esac; done\n\
                     if [ \"$svc\" != \"$(cat {root}/service 2>/dev/null)\" ]; then\n\
                     echo '{missing}' >&2; exit 1; fi\n\
                     if [ \"$verb\" = set-property ]; then\n\
                     if [ -e {root}/deny ]; then echo 'Access denied' >&2; exit 1; fi\n\
                     printf %s \"$last\" > {root}/active; exit 0; fi\n\
                     printf '{{\"type\":\"s\",\"data\":\"%s\"}}\\n' \"$(cat {root}/active)\"\n\
                     cat {root}/profiles\n"
                ),
            );
            if gdbus != Gdbus::Missing {
                // El que se cae termina enseguida, salvo que exista `stay`.
                let falls = if gdbus == Gdbus::Falls {
                    format!("[ -e {root}/stay ] || exit 0\n")
                } else {
                    String::new()
                };
                cmd::write_program(
                    &dir.path().join("gdbus"),
                    &format!(
                        "#!/bin/sh\n\
                         echo \"$*\" >> {root}/monitor-args\n\
                         {falls}\
                         while [ -d {root} ]; do\n\
                         if mv {root}/say {root}/said 2>/dev/null; then cat {root}/said; fi\n\
                         sleep 0.02\n\
                         done\n"
                    ),
                );
            }
            // Con `SMOOTY_ROOT`, las rutas fijas cuelgan de la carpeta de la prueba.
            let usr = dir.path().join("usr/bin");
            fs::create_dir_all(&usr).unwrap();
            for name in ["busctl", "gdbus"] {
                if dir.path().join(name).exists() {
                    std::os::unix::fs::symlink(dir.path().join(name), usr.join(name)).unwrap();
                }
            }
            let env = Env::from([
                ("XDG_RUNTIME_DIR".to_string(), root.clone()),
                ("SMOOTY_ROOT".to_string(), root.clone()),
            ]);
            let (tx, rx) = mpsc::channel();
            let (emit, events) = mpsc::channel();
            let worker = thread::spawn(move || {
                let timing = Timing {
                    poll,
                    retry: Duration::from_millis(50),
                };
                run(
                    &env,
                    rx,
                    &|e| {
                        let _ = emit.send(e);
                    },
                    timing,
                );
            });
            Fake {
                dir,
                tx: Some(tx),
                events,
                worker: Some(worker),
            }
        }

        fn path(&self, name: &str) -> std::path::PathBuf {
            self.dir.path().join(name)
        }

        fn send(&self, msg: PowerMsg) {
            self.tx.as_ref().unwrap().send(msg).unwrap();
        }

        fn event(&self) -> Event {
            self.events.recv_timeout(Duration::from_secs(3)).unwrap()
        }

        fn quiet(&self) {
            let extra = self.events.recv_timeout(Duration::from_millis(200));
            assert!(extra.is_err(), "no se esperaba {extra:?}");
        }

        /// Lo que imprime `gdbus` cuando cambia algo (después de que arrancó).
        fn say(&self, text: &str) {
            wait_for(&self.path("monitor-args"));
            let tmp = self.path("say.tmp");
            fs::write(&tmp, text).unwrap();
            fs::rename(tmp, self.path("say")).unwrap();
        }

        fn monitors(&self) -> Vec<String> {
            fs::read_to_string(self.path("monitor-args"))
                .unwrap_or_default()
                .lines()
                .map(String::from)
                .collect()
        }

        fn args(&self) -> Vec<String> {
            fs::read_to_string(self.path("args"))
                .unwrap_or_default()
                .lines()
                .map(String::from)
                .collect()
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

    #[derive(Clone, Copy, PartialEq)]
    enum Gdbus {
        /// Escucha hasta que termina la prueba.
        Stays,
        /// Termina enseguida (hasta que aparece `stay`).
        Falls,
        Missing,
    }

    fn wait_for(path: &Path) {
        let limit = Instant::now() + Duration::from_secs(3);
        while !path.exists() {
            assert!(Instant::now() < limit, "no apareció {}", path.display());
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn profile(current: &str, available: Vec<String>, error: &str) -> Event {
        Event::PowerProfile {
            current: current.into(),
            available,
            error: error.into(),
        }
    }

    const NEW: &str = "org.freedesktop.UPower.PowerProfiles";
    const OLD: &str = "net.hadess.PowerProfiles";

    #[test]
    fn emits_at_start_and_sets_a_profile() {
        let mut fake = Fake::start(Some(NEW), Gdbus::Stays, Duration::from_secs(60));
        assert_eq!(fake.event(), profile("balanced", all(), ""));
        fake.send(PowerMsg::Set("performance".into()));
        assert_eq!(fake.event(), profile("performance", all(), ""));
        fake.close();
        assert_eq!(
            fake.args(),
            [
                format!(
                    "--system --json=short get-property {NEW} /org/freedesktop/UPower/PowerProfiles {NEW} ActiveProfile Profiles"
                ),
                format!(
                    "--system --allow-interactive-authorization=no set-property {NEW} /org/freedesktop/UPower/PowerProfiles {NEW} ActiveProfile s performance"
                ),
                format!(
                    "--system --json=short get-property {NEW} /org/freedesktop/UPower/PowerProfiles {NEW} ActiveProfile Profiles"
                ),
            ]
        );
        assert_eq!(fake.monitors(), [format!("monitor --system --dest {NEW}")]);
    }

    #[test]
    fn follows_changes_made_elsewhere() {
        let fake = Fake::start(Some(NEW), Gdbus::Stays, Duration::from_secs(60));
        assert_eq!(fake.event(), profile("balanced", all(), ""));
        // Otro programa lo cambia: llega la señal y se vuelve a leer, una vez por cambio.
        fs::write(fake.path("active"), "power-saver").unwrap();
        fake.say(MONITOR);
        assert_eq!(fake.event(), profile("power-saver", all(), ""));
        fake.quiet();
    }

    #[test]
    fn falls_back_to_the_old_name() {
        let mut fake = Fake::start(Some(OLD), Gdbus::Stays, Duration::from_secs(60));
        assert_eq!(fake.event(), profile("balanced", all(), ""));
        fake.send(PowerMsg::Set("power-saver".into()));
        assert_eq!(fake.event(), profile("power-saver", all(), ""));
        fake.close();
        assert!(
            fake.args()
                .contains(&format!("--system --allow-interactive-authorization=no set-property {OLD} /net/hadess/PowerProfiles {OLD} ActiveProfile s power-saver")),
            "{:?}",
            fake.args()
        );
        assert_eq!(fake.monitors(), [format!("monitor --system --dest {OLD}")]);
    }

    #[test]
    fn without_the_daemon_says_so() {
        let fake = Fake::start(None, Gdbus::Stays, Duration::from_secs(60));
        assert_eq!(fake.event(), profile("", vec![], MISSING));
        // Pedir un cambio contesta igual, para que la shell no se quede esperando.
        fake.send(PowerMsg::Set("performance".into()));
        assert_eq!(fake.event(), profile("", vec![], MISSING));
        // Sin saber cuál va a aparecer, un solo `gdbus` escucha al bus, que avisa cuando
        // cualquiera de los dos nombres cambia de dueño (con tlp no aparece nunca).
        wait_until(|| !fake.monitors().is_empty());
        thread::sleep(Duration::from_millis(100));
        assert_eq!(
            fake.monitors(),
            ["monitor --system --dest org.freedesktop.DBus"]
        );
        // Lo que dice el bus de otros nombres no hace leer nada.
        let reads = || {
            fake.args()
                .iter()
                .filter(|a| a.contains("get-property"))
                .count()
        };
        let before = reads();
        fake.say(
            "/org/freedesktop/DBus: org.freedesktop.DBus.NameOwnerChanged (':1.99', '', ':1.99')\n",
        );
        wait_until(|| !fake.path("say").exists());
        fake.quiet();
        assert_eq!(reads(), before);
        // Si después aparece el servicio, el bus lo cuenta y se pasa a escucharlo a él.
        fs::write(fake.path("service"), NEW).unwrap();
        fake.say(
            "/org/freedesktop/DBus: org.freedesktop.DBus.NameOwnerChanged ('org.freedesktop.UPower.PowerProfiles', '', ':1.42')\n",
        );
        assert_eq!(fake.event(), profile("balanced", all(), ""));
        wait_until(|| fake.monitors().len() == 2);
        assert_eq!(fake.monitors()[1], format!("monitor --system --dest {NEW}"));
        // Y sigue sus cambios.
        fs::write(fake.path("active"), "performance").unwrap();
        fake.say(MONITOR);
        assert_eq!(fake.event(), profile("performance", all(), ""));
    }

    #[test]
    fn reads_again_once_listening_to_the_bus() {
        // El servicio aparece entre la primera lectura y que `gdbus` empieza a escuchar: el
        // aviso de que ya escucha (el dueño del bus) hace leer una vez más.
        let fake = Fake::start(None, Gdbus::Stays, Duration::from_secs(60));
        assert_eq!(fake.event(), profile("", vec![], MISSING));
        fs::write(fake.path("service"), NEW).unwrap();
        fake.say(
            "Monitoring signals from all objects owned by org.freedesktop.DBus\n\
             The name org.freedesktop.DBus is owned by org.freedesktop.DBus\n",
        );
        assert_eq!(fake.event(), profile("balanced", all(), ""));
    }

    #[test]
    fn when_the_daemon_stops_listens_to_the_bus_again() {
        let fake = Fake::start(Some(NEW), Gdbus::Stays, Duration::from_secs(60));
        assert_eq!(fake.event(), profile("balanced", all(), ""));
        fs::remove_file(fake.path("service")).unwrap();
        fake.say("The name org.freedesktop.UPower.PowerProfiles does not have an owner\n");
        assert_eq!(fake.event(), profile("", vec![], MISSING));
        wait_until(|| fake.monitors().len() == 2);
        assert_eq!(
            fake.monitors(),
            [
                format!("monitor --system --dest {NEW}"),
                "monitor --system --dest org.freedesktop.DBus".to_string(),
            ]
        );
        // El de antes ya no corre: queda anotado uno solo, el del bus.
        let pidfiles = || {
            ["power-0", "power-1", "power-bus"]
                .into_iter()
                .filter(|n| fake.path(&format!("smooty/{n}.pid")).exists())
                .collect::<Vec<_>>()
        };
        wait_until(|| pidfiles() == ["power-bus"]);
    }

    #[test]
    fn a_refused_change_is_reported() {
        let fake = Fake::start(Some(NEW), Gdbus::Stays, Duration::from_secs(60));
        assert_eq!(fake.event(), profile("balanced", all(), ""));
        fs::write(fake.path("deny"), "").unwrap();
        fake.send(PowerMsg::Set("performance".into()));
        assert_eq!(
            fake.event(),
            profile(
                "balanced",
                all(),
                "No se pudo cambiar el perfil de energía: Access denied"
            )
        );
        // Un perfil que no existe no llega a `busctl`.
        fake.send(PowerMsg::Set("turbo".into()));
        assert_eq!(
            fake.event(),
            profile(
                "balanced",
                all(),
                "No se pudo cambiar el perfil de energía: perfil desconocido: turbo"
            )
        );
        assert!(!fake.args().iter().any(|a| a.contains("turbo")));
    }

    #[test]
    fn polls_without_gdbus() {
        let fake = Fake::start(Some(NEW), Gdbus::Missing, Duration::from_millis(50));
        assert_eq!(fake.event(), profile("balanced", all(), ""));
        fs::write(fake.path("active"), "performance").unwrap();
        assert_eq!(fake.event(), profile("performance", all(), ""));
        fake.quiet();
    }

    fn wait_until(mut ok: impl FnMut() -> bool) {
        let limit = Instant::now() + Duration::from_secs(3);
        while !ok() {
            assert!(Instant::now() < limit, "no pasó a tiempo");
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_burst_of_signals_is_one_read() {
        let fake = Fake::start(Some(NEW), Gdbus::Stays, Duration::from_secs(60));
        assert_eq!(fake.event(), profile("balanced", all(), ""));
        fs::write(fake.path("active"), "power-saver").unwrap();
        // Cuatro líneas juntas: se lee una vez (o dos, si llegan mientras se lee), no cuatro.
        fake.say(MONITOR);
        assert_eq!(fake.event(), profile("power-saver", all(), ""));
        thread::sleep(Duration::from_millis(200));
        let reads = fake
            .args()
            .iter()
            .filter(|a| a.contains("get-property"))
            .count();
        assert!((2..=3).contains(&reads), "{reads} lecturas");
    }

    #[test]
    fn restarts_gdbus_when_it_falls() {
        let fake = Fake::start(Some(NEW), Gdbus::Falls, Duration::from_secs(60));
        assert_eq!(fake.event(), profile("balanced", all(), ""));
        // Se cae enseguida: vuelve a arrancar, esperando cada vez un poco más.
        wait_until(|| fake.monitors().len() >= 3);
        fs::write(fake.path("stay"), "").unwrap();
        let started = fake.monitors().len();
        fs::write(fake.path("active"), "performance").unwrap();
        fake.say(MONITOR);
        assert_eq!(fake.event(), profile("performance", all(), ""));
        assert!(fake.monitors().len() >= started);
    }
}
