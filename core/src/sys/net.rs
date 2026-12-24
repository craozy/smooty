//! Red con `nmcli`.

use std::io::{self, BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use super::cmd;
use super::pidfile::{self, Tracked};
use crate::compositor::Env;
use crate::proto::{Ap, Event, Secret};

/// Tiempo límite de un pedido común a `nmcli`.
const TIMEOUT: Duration = Duration::from_secs(10);
/// Tiempo límite para conectarse a una red.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// Cada cuánto la fuente mira `stop`.
const TICK: Duration = Duration::from_millis(250);
/// Silencio que cierra una ráfaga de cambios de `nmcli monitor`.
const QUIET: Duration = Duration::from_millis(300);

/// Corre `nmcli -t` para una acción y devuelve su salida.
type Action<'a> = &'a dyn Fn(&[&str], Duration) -> io::Result<String>;
/// Como `Action`, con algo para su entrada.
type Ask<'a> = &'a dyn Fn(&[&str], &[u8], Duration) -> io::Result<String>;

/// `nmcli` en modo terso y sin traducir: lo que se lee tiene que decir `yes` y
/// `connected` en cualquier idioma, sin romper los nombres con acentos.
const QUERY_ENV: [&str; 3] = ["LC_ALL=C.UTF-8", "LANGUAGE=C", "nmcli"];

fn query(args: &[&str]) -> io::Result<String> {
    cmd::run("env", &[&QUERY_ENV[..], &["-t"], args].concat(), TIMEOUT)
}

/// Las acciones van con el idioma de la persona, para que sus errores lleguen así.
fn action(args: &[&str], timeout: Duration) -> io::Result<String> {
    action_with_input(args, b"", timeout)
}

fn action_with_input(args: &[&str], input: &[u8], timeout: Duration) -> io::Result<String> {
    cmd::pipe("nmcli", &[&["-t"], args].concat(), input, timeout)
        .map(|out| String::from_utf8_lossy(&out).into_owned())
}

/// Dónde se anota el pid de `nmcli monitor`, para cerrarlo al arrancar si un núcleo
/// anterior murió sin hacerlo.
const PID_NAME: &str = "net";

/// Cierra el `nmcli monitor` que haya dejado un núcleo anterior. No se espera a que
/// termine: no molesta a nadie mientras tanto.
pub fn reap_stale(env: &Env) {
    if let Some(file) = pidfile::path(env, PID_NAME) {
        pidfile::reap(&file, &["nmcli"], "TERM", Duration::ZERO);
    }
}

/// Fuente `net`.
pub fn run(stop: &AtomicBool, emit: &dyn Fn(Event)) {
    let mut monitor = Command::new("nmcli");
    monitor.arg("monitor");
    watch(
        stop,
        emit,
        monitor,
        &snapshot,
        pidfile::path_from_process(PID_NAME),
    );
}

/// Emite `snap()` y lo vuelve a emitir cada vez que cambia después de que `monitor`
/// escribe algo, hasta que se levanta `stop`. Mientras corre, el pid de `monitor`
/// queda anotado en `pid_file`.
fn watch(
    stop: &AtomicBool,
    emit: &dyn Fn(Event),
    mut monitor: Command,
    snap: &dyn Fn() -> Event,
    pid_file: Option<PathBuf>,
) {
    let mut last = snap();
    emit(last.clone());

    let (tx, rx) = mpsc::channel();
    // Si `snap` entra en pánico más abajo, al soltarse `child` se cierra el monitor.
    let mut child = Tracked::spawn(
        monitor
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
        pid_file,
    )
    .ok();
    if let Some(stdout) = child.as_mut().and_then(|c| c.child().stdout.take()) {
        thread::spawn(move || {
            for line in BufReader::new(stdout).split(b'\n') {
                if line.is_err() || tx.send(()).is_err() {
                    break;
                }
            }
        });
    }

    let mut changed: Option<Instant> = None;
    while !stop.load(Ordering::Relaxed) {
        let wait = changed.map_or(TICK, |at| QUIET.saturating_sub(at.elapsed()).min(TICK));
        match rx.recv_timeout(wait) {
            Ok(()) => {
                changed = Some(Instant::now());
                continue;
            }
            Err(RecvTimeoutError::Timeout) => {}
            // Sin monitor (no está `nmcli`, o se cerró) solo queda esperar a `stop`.
            Err(RecvTimeoutError::Disconnected) => thread::sleep(wait),
        }
        if changed.is_some_and(|at| at.elapsed() >= QUIET) {
            changed = None;
            let now = snap();
            if now != last {
                last = now;
                emit(last.clone());
            }
        }
    }

    // Al soltarse, el monitor se cierra y se borra su pid.
    drop(child);
}

/// Corta una línea de `nmcli -t` en sus campos: `:` separa, y `\:` y `\\` son
/// esos caracteres dentro de un campo.
pub fn split_terse(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            ':' => fields.push(String::new()),
            c => {
                let c = if c == '\\' {
                    chars.next().unwrap_or(c)
                } else {
                    c
                };
                fields.last_mut().expect("nunca está vacío").push(c);
            }
        }
    }
    fields
}

/// Las redes de `-f ACTIVE,SSID,SIGNAL,SECURITY device wifi list`, una por nombre:
/// primero la que está en uso y después por señal.
pub fn parse_aps(out: &str) -> Vec<Ap> {
    let mut aps: Vec<Ap> = Vec::new();
    for line in out.lines() {
        let Ok([active, ssid, signal, security]) = <[String; 4]>::try_from(split_terse(line))
        else {
            continue;
        };
        if ssid.is_empty() {
            continue;
        }
        let ap = Ap {
            active: active == "yes",
            signal: signal.parse().unwrap_or(0),
            secure: !matches!(security.as_str(), "" | "--"),
            ssid,
        };
        match aps.iter_mut().find(|known| known.ssid == ap.ssid) {
            Some(known) if (ap.active, ap.signal) > (known.active, known.signal) => *known = ap,
            Some(_) => {}
            None => aps.push(ap),
        }
    }
    aps.sort_by(|a, b| (b.active, b.signal, &a.ssid).cmp(&(a.active, a.signal, &b.ssid)));
    aps
}

/// Por dónde hay conexión según `-f TYPE,STATE,CONNECTION device`. El cable gana.
pub fn parse_kind(devices: &str) -> &'static str {
    let connected = |kind: &str| {
        devices.lines().any(|line| {
            let fields = split_terse(line);
            fields[0] == kind && fields.get(1).is_some_and(|s| s.starts_with("connected"))
        })
    };
    if connected("ethernet") {
        "ethernet"
    } else if connected("wifi") {
        "wifi"
    } else {
        "none"
    }
}

/// El evento de red que sale de las tres lecturas.
pub fn build(radio: &str, devices: &str, aps: &str) -> Event {
    let networks = parse_aps(aps);
    let current = networks.iter().find(|ap| ap.active);
    Event::Network {
        available: true,
        wifi: radio.trim() == "enabled",
        kind: parse_kind(devices).into(),
        ssid: current.map(|ap| ap.ssid.clone()).unwrap_or_default(),
        signal: current.map_or(0, |ap| ap.signal),
        networks,
    }
}

/// Como `snapshot`, pero le pide las lecturas a `run`.
pub fn snapshot_with(run: &dyn Fn(&[&str]) -> io::Result<String>) -> Event {
    let unavailable = Event::Network {
        available: false,
        wifi: false,
        kind: "none".into(),
        ssid: String::new(),
        signal: 0,
        networks: Vec::new(),
    };
    let Ok(radio) = run(&["-f", "WIFI", "general"]) else {
        return unavailable;
    };
    let Ok(devices) = run(&["-f", "TYPE,STATE,CONNECTION", "device"]) else {
        return unavailable;
    };
    // Sin la lista de redes igual se sabe cómo está la conexión.
    let aps = run(&[
        "-f",
        "ACTIVE,SSID,SIGNAL,SECURITY",
        "device",
        "wifi",
        "list",
        "--rescan",
        "no",
    ])
    .unwrap_or_default();
    build(&radio, &devices, &aps)
}

/// Estado de la red en este momento.
pub fn snapshot() -> Event {
    snapshot_with(&query)
}

/// Prende o apaga el wifi.
pub fn radio(on: bool) -> Result<(), String> {
    let (state, verb) = if on {
        ("on", "prender")
    } else {
        ("off", "apagar")
    };
    action(&["radio", "wifi", state], TIMEOUT)
        .map(drop)
        .map_err(|e| format!("no se pudo {verb} el wifi: {e}"))
}

/// Se conecta a la red `ssid`.
pub fn connect(ssid: &str, password: Option<&Secret>) -> Result<(), String> {
    connect_with(&action_with_input, ssid, password)
}

/// Lo que se contesta a una red con usuario y contraseña (802.1X, "empresarial").
const ENTERPRISE: &str =
    "Esta red necesita usuario y contraseña: conectala desde la configuración de la red.";

/// La clave nunca va en los argumentos (mientras conecta, cualquiera la vería con `ps`):
/// con `--ask`, `nmcli` levanta su agente de secretos y, cuando NetworkManager le pide la
/// clave de la red, la lee de su entrada (`get_secrets_from_user` → `nmc_readline_echo`
/// sobre `STDIN_FILENO`, `src/nmcli/common.c`; el agente se prende para toda red con
/// seguridad en `do_device_wifi_connect`, `src/nmcli/devices.c`).
///
/// Antes:
/// - una red 802.1X (usuario y contraseña) no se intenta: `--ask` le preguntaría también
///   el usuario y la clave iría en la respuesta equivocada;
/// - se borra la clave guardada en el perfil de esa red, si lo hay. Si no, NetworkManager
///   prueba primero la vieja (una que se escribió mal la vez anterior, por ejemplo) y, al
///   volver a pedirla, `nmcli` rellena la respuesta con la guardada y le suma lo de la
///   entrada: la clave correcta nunca llegaría sola.
fn connect_with(run: Ask, ssid: &str, password: Option<&Secret>) -> Result<(), String> {
    let fail = |e: io::Error| format!("no se pudo conectar a {ssid}: {e}");
    let Some(password) = password.filter(|p| !p.0.is_empty()) else {
        return run(&["device", "wifi", "connect", ssid], b"", CONNECT_TIMEOUT)
            .map(drop)
            .map_err(fail);
    };
    if is_enterprise(run, ssid) {
        return Err(ENTERPRISE.into());
    }
    forget_saved_key(run, ssid);
    let mut input = Vec::with_capacity(password.0.len() + 1);
    input.extend_from_slice(password.0.as_bytes());
    input.push(b'\n');
    let done = run(
        &["--ask", "device", "wifi", "connect", ssid],
        &input,
        CONNECT_TIMEOUT,
    );
    cmd::wipe(&mut input);
    done.map(drop).map_err(fail)
}

/// Si alguna red a la vista con ese nombre usa 802.1X (o EAP, como WPA3 EAP-SUITE-B-192). Si no se pueden leer las redes, no
/// (que `nmcli` diga lo que pase).
fn is_enterprise(run: Ask, ssid: &str) -> bool {
    let Ok(aps) = run(
        &[
            "-f",
            "SSID,SECURITY",
            "device",
            "wifi",
            "list",
            "--rescan",
            "no",
        ],
        b"",
        TIMEOUT,
    ) else {
        return false;
    };
    aps.lines().map(split_terse).any(|fields| {
        fields.first().is_some_and(|name| name == ssid)
            && fields
                .get(1)
                .is_some_and(|security| security.contains("802.1X") || security.contains("EAP"))
    })
}

/// Borra la clave guardada de cada perfil wifi de `ssid` con clave propia (WPA personal o
/// SAE), sin ponerla en ningún argumento. Lo que falle se deja: la conexión igual se intenta.
fn forget_saved_key(run: Ask, ssid: &str) {
    let Ok(profiles) = run(&["-f", "UUID,TYPE", "connection", "show"], b"", TIMEOUT) else {
        return;
    };
    for fields in profiles.lines().map(split_terse) {
        let [uuid, kind] = fields.as_slice() else {
            continue;
        };
        if kind != "802-11-wireless" {
            continue;
        }
        let Ok(detail) = run(
            &[
                "-f",
                "802-11-wireless.ssid,802-11-wireless-security.key-mgmt",
                "connection",
                "show",
                "uuid",
                uuid,
            ],
            b"",
            TIMEOUT,
        ) else {
            continue;
        };
        // El detalle de un perfil sale en varias líneas, `<campo>:<valor>`, y ahí `nmcli`
        // no escapa nada (`src/nmcli/utils.c`): el valor es todo lo que sigue al campo.
        let value = |name: &str| {
            let prefix = format!("{name}:");
            detail
                .lines()
                .find_map(|line| line.strip_prefix(&prefix))
                .unwrap_or_default()
                .to_string()
        };
        let own_key = matches!(
            value("802-11-wireless-security.key-mgmt").as_str(),
            "wpa-psk" | "sae"
        );
        if value("802-11-wireless.ssid") == ssid && own_key {
            let _ = run(
                &[
                    "connection",
                    "modify",
                    "uuid",
                    uuid,
                    "802-11-wireless-security.psk",
                    "",
                ],
                b"",
                TIMEOUT,
            );
        }
    }
}

/// Se desconecta del wifi.
pub fn disconnect() -> Result<(), String> {
    disconnect_with(&action)
}

fn disconnect_with(run: Action) -> Result<(), String> {
    let fail = |e: io::Error| format!("no se pudo desconectar el wifi: {e}");
    let active = run(
        &["-f", "NAME,TYPE", "connection", "show", "--active"],
        TIMEOUT,
    )
    .map_err(fail)?;
    let wifi = active
        .lines()
        .map(split_terse)
        .find(|f| f.get(1).is_some_and(|t| t == "802-11-wireless"));
    if let Some(fields) = wifi {
        run(&["connection", "down", "id", &fields[0]], TIMEOUT).map_err(fail)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::sync::Mutex;
    use std::sync::atomic::Ordering;

    const DEVICES: &str =
        "wifi:connected:Casa\nethernet:unavailable:\nloopback:connected (externally):lo\n";
    const APS: &str = "no:Café:40:\nyes:Casa:72:WPA2\nno::90:WPA2\nno:Café:55:--\n";

    fn ap(ssid: &str, signal: u8, secure: bool, active: bool) -> Ap {
        Ap {
            ssid: ssid.into(),
            signal,
            secure,
            active,
        }
    }

    /// Un `nmcli` de mentira: anota lo que le piden y contesta con `answer`.
    fn fake(
        calls: &RefCell<Vec<Vec<String>>>,
        answer: &'static str,
    ) -> impl Fn(&[&str], Duration) -> io::Result<String> {
        move |args, _| {
            calls
                .borrow_mut()
                .push(args.iter().map(|a| a.to_string()).collect());
            Ok(answer.to_string())
        }
    }

    #[test]
    fn split_terse_escapes() {
        assert_eq!(
            split_terse(r"yes:Casa\:5G:72:WPA2"),
            ["yes", "Casa:5G", "72", "WPA2"]
        );
        assert_eq!(split_terse(r"no:a\\:"), ["no", r"a\", ""]);
    }

    #[test]
    fn aps_dedupe_and_order() {
        assert_eq!(
            parse_aps(APS),
            [ap("Casa", 72, true, true), ap("Café", 55, false, false)]
        );
        // La señal es la del punto de acceso en uso, aunque otro se oiga más fuerte.
        assert_eq!(
            parse_aps("no:Casa:90:WPA2\nyes:Casa:60:WPA2\nno:Casa:80:WPA2\n"),
            [ap("Casa", 60, true, true)]
        );
    }

    #[test]
    fn kind_from_devices() {
        assert_eq!(parse_kind(DEVICES), "wifi");
        assert_eq!(
            parse_kind("wifi:connected:Casa\nethernet:connected:Cable\n"),
            "ethernet"
        );
        assert_eq!(
            parse_kind("wifi:disconnected:\nloopback:connected (externally):lo\n"),
            "none"
        );
        assert_eq!(parse_kind("wifi:connecting (configuring):Casa\n"), "none");
    }

    #[test]
    fn build_wifi() {
        assert_eq!(
            build("enabled\n", DEVICES, APS),
            Event::Network {
                available: true,
                wifi: true,
                kind: "wifi".into(),
                ssid: "Casa".into(),
                signal: 72,
                networks: parse_aps(APS),
            }
        );
        assert!(matches!(
            build("disabled\n", "", ""),
            Event::Network {
                wifi: false,
                signal: 0,
                ..
            }
        ));
    }

    #[test]
    fn snapshot_without_nmcli_is_unavailable() {
        let event = snapshot_with(&|_| Err(io::ErrorKind::NotFound.into()));
        assert_eq!(
            event,
            Event::Network {
                available: false,
                wifi: false,
                kind: "none".into(),
                ssid: String::new(),
                signal: 0,
                networks: Vec::new(),
            }
        );
    }

    /// Un `nmcli` de mentira para conectarse: anota los argumentos y la entrada.
    fn fake_ask(
        calls: &RefCell<Vec<(Vec<String>, Vec<u8>)>>,
    ) -> impl Fn(&[&str], &[u8], Duration) -> io::Result<String> {
        move |args, input, _| {
            calls
                .borrow_mut()
                .push((args.iter().map(|a| a.to_string()).collect(), input.to_vec()));
            Ok(String::new())
        }
    }

    #[test]
    fn connect_sends_the_password_on_stdin_not_in_argv() {
        // En argv la vería cualquiera con `ps` mientras conecta: va por la entrada, que
        // `nmcli --ask` lee cuando su agente pide la clave.
        let calls = RefCell::default();
        let run = fake_ask(&calls);
        connect_with(&run, "Mi red", Some(&Secret("a b;$(x)".into()))).unwrap();
        connect_with(&run, "Abierta", None).unwrap();
        connect_with(&run, "Vacía", Some(&Secret(String::new()))).unwrap();
        drop(run);
        // Solo las conexiones (antes se consultan la seguridad y los perfiles guardados).
        let calls: Vec<_> = calls
            .into_inner()
            .into_iter()
            .filter(|(args, _)| args.iter().any(|a| a == "connect"))
            .collect();
        assert_eq!(
            calls,
            [
                (
                    ["--ask", "device", "wifi", "connect", "Mi red"]
                        .map(String::from)
                        .to_vec(),
                    b"a b;$(x)\n".to_vec()
                ),
                (
                    ["device", "wifi", "connect", "Abierta"]
                        .map(String::from)
                        .to_vec(),
                    Vec::new()
                ),
                (
                    ["device", "wifi", "connect", "Vacía"]
                        .map(String::from)
                        .to_vec(),
                    Vec::new()
                ),
            ]
        );
        for (args, _) in &calls {
            assert!(!args.iter().any(|a| a.contains("a b")), "{args:?}");
            assert!(!args.iter().any(|a| a == "password"), "{args:?}");
        }
    }

    /// Un NetworkManager de mentira con perfiles guardados. Como el de verdad: al conectarse
    /// a una red con perfil, prueba primero la clave guardada; si no anda (o no hay), le pide
    /// la clave al agente de `nmcli --ask`, que la rellena con la guardada y le suma lo que
    /// lee de la entrada. Una conexión que falla deja la clave probada en el perfil.
    struct FakeNm {
        /// `SSID:SECURITY` de cada red a la vista.
        aps: &'static str,
        /// (uuid, ssid, key-mgmt, psk) de cada perfil wifi.
        profiles: RefCell<Vec<(String, String, String, String)>>,
        calls: RefCell<Vec<(Vec<String>, Vec<u8>)>>,
        /// La clave guardada que había al empezar cada conexión.
        stored: RefCell<Vec<String>>,
        right: &'static str,
    }

    impl FakeNm {
        fn new(aps: &'static str, right: &'static str) -> FakeNm {
            FakeNm {
                aps,
                profiles: RefCell::new(vec![(
                    "u-vecina".into(),
                    "Vecina".into(),
                    "wpa-psk".into(),
                    "de-la-vecina".into(),
                )]),
                calls: RefCell::default(),
                stored: RefCell::default(),
                right,
            }
        }

        fn run(&self, args: &[&str], input: &[u8]) -> io::Result<String> {
            self.calls
                .borrow_mut()
                .push((args.iter().map(|a| a.to_string()).collect(), input.to_vec()));
            let mut profiles = self.profiles.borrow_mut();
            match args {
                [
                    "-f",
                    "SSID,SECURITY",
                    "device",
                    "wifi",
                    "list",
                    "--rescan",
                    "no",
                ] => Ok(self.aps.into()),
                ["-f", "UUID,TYPE", "connection", "show"] => {
                    let mut out = "u-cable:802-3-ethernet\n".to_string();
                    for (uuid, ..) in profiles.iter() {
                        out += &format!("{uuid}:802-11-wireless\n");
                    }
                    Ok(out)
                }
                [
                    "-f",
                    "802-11-wireless.ssid,802-11-wireless-security.key-mgmt",
                    "connection",
                    "show",
                    "uuid",
                    uuid,
                ] => {
                    let (_, ssid, mgmt, _) = profiles.iter().find(|p| p.0 == *uuid).unwrap();
                    // Salida de varias líneas: `nmcli` no escapa nada (`src/nmcli/utils.c`).
                    Ok(format!(
                        "802-11-wireless.ssid:{ssid}\n802-11-wireless-security.key-mgmt:{mgmt}\n"
                    ))
                }
                [
                    "connection",
                    "modify",
                    "uuid",
                    uuid,
                    "802-11-wireless-security.psk",
                    "",
                ] => {
                    profiles
                        .iter_mut()
                        .find(|p| p.0 == *uuid)
                        .unwrap()
                        .3
                        .clear();
                    Ok(String::new())
                }
                ["--ask", "device", "wifi", "connect", ssid] => {
                    if !profiles.iter().any(|p| p.1 == *ssid) {
                        // Como los de verdad, sin `:` ni nada del nombre.
                        let uuid = format!("u-{}", profiles.len());
                        profiles.push((uuid, ssid.to_string(), "wpa-psk".into(), String::new()));
                    }
                    let profile = profiles.iter_mut().find(|p| p.1 == *ssid).unwrap();
                    self.stored.borrow_mut().push(profile.3.clone());
                    if profile.3 == self.right {
                        return Ok(String::new());
                    }
                    let typed = String::from_utf8_lossy(input).trim_end().to_string();
                    profile.3 = format!("{}{typed}", profile.3);
                    if profile.3 == self.right {
                        Ok(String::new())
                    } else {
                        Err(io::Error::other("Secrets were required, but not provided."))
                    }
                }
                other => panic!("pedido inesperado: {other:?}"),
            }
        }
    }

    #[test]
    fn connect_forgets_the_saved_key_before_trying_a_new_one() {
        // La primera vez con una letra mal; la segunda, la correcta. Sin borrar antes la
        // clave guardada, NetworkManager probaría la mala y `nmcli` le sumaría la nueva.
        let nm = FakeNm::new("Casa:WPA2\nVecina:WPA2\n", "la-buena");
        let run = |args: &[&str], input: &[u8], _| nm.run(args, input);
        assert!(connect_with(&run, "Casa", Some(&Secret("la-bueno".into()))).is_err());
        connect_with(&run, "Casa", Some(&Secret("la-buena".into()))).unwrap();
        // Las dos conexiones empezaron sin clave guardada.
        assert_eq!(*nm.stored.borrow(), ["", ""]);
        let calls = nm.calls.borrow();
        let connects: Vec<usize> = (0..calls.len())
            .filter(|&i| calls[i].0.iter().any(|a| a == "connect"))
            .collect();
        let modify = [
            "connection",
            "modify",
            "uuid",
            "u-1",
            "802-11-wireless-security.psk",
            "",
        ];
        let modified = calls
            .iter()
            .position(|c| c.0 == modify)
            .expect("borró la clave");
        assert!(
            connects[0] < modified && modified < connects[1],
            "{calls:?}"
        );
        // Solo la de esa red: la de la vecina sigue.
        assert_eq!(nm.profiles.borrow()[0].3, "de-la-vecina");
        // Y la clave nunca va en los argumentos.
        for (args, _) in calls.iter() {
            assert!(!args.iter().any(|a| a.contains("la-bu")), "{args:?}");
        }
    }

    #[test]
    fn connect_forgets_the_saved_key_of_names_with_colon_or_backslash() {
        // En la lista (tabla) `nmcli` escapa `:` y `\\`; en el detalle del perfil, no.
        for (ssid, listed) in [("Casa:5G", r"Casa\:5G"), (r"Mi\red", r"Mi\\red")] {
            let aps: &'static str = Box::leak(format!("{listed}:WPA2\n").into_boxed_str());
            let nm = FakeNm::new(aps, "la-buena");
            let run = |args: &[&str], input: &[u8], _| nm.run(args, input);
            assert!(connect_with(&run, ssid, Some(&Secret("la-bueno".into()))).is_err());
            connect_with(&run, ssid, Some(&Secret("la-buena".into()))).unwrap();
            assert_eq!(*nm.stored.borrow(), ["", ""], "{ssid}");
        }
    }

    #[test]
    fn connect_refuses_eap_suite_b() {
        let nm = FakeNm::new("Lab:WPA3 EAP-SUITE-B-192\n", "x");
        let run = |args: &[&str], input: &[u8], _| nm.run(args, input);
        assert_eq!(
            connect_with(&run, "Lab", Some(&Secret("clave".into()))),
            Err(ENTERPRISE.into())
        );
        assert!(
            !nm.calls
                .borrow()
                .iter()
                .any(|(args, _)| args.iter().any(|a| a == "connect"))
        );
    }

    #[test]
    fn connect_refuses_enterprise_networks() {
        // 802.1X pide usuario además de la clave: no se manda nada.
        let nm = FakeNm::new("Oficina:WPA2 802.1X\n", "x");
        let run = |args: &[&str], input: &[u8], _| nm.run(args, input);
        assert_eq!(
            connect_with(&run, "Oficina", Some(&Secret("clave".into()))),
            Err("Esta red necesita usuario y contraseña: conectala desde la configuración de la red.".into())
        );
        for (args, input) in nm.calls.borrow().iter() {
            assert!(
                !args.iter().any(|a| a == "connect" || a == "modify"),
                "{args:?}"
            );
            assert!(input.is_empty());
        }
    }

    #[test]
    fn connect_error_names_the_network() {
        let err = connect_with(
            &|_, _, _| Err(io::Error::other("clave incorrecta")),
            "Casa",
            None,
        );
        assert_eq!(
            err,
            Err("no se pudo conectar a Casa: clave incorrecta".into())
        );
    }

    #[test]
    fn disconnect_takes_down_the_active_wifi() {
        let calls = RefCell::default();
        let run = fake(
            &calls,
            "Cable:802-3-ethernet\nCasa\\:5G:802-11-wireless\nOtra:802-11-wireless\n",
        );
        disconnect_with(&run).unwrap();
        drop(run);
        assert_eq!(
            calls.into_inner()[1],
            ["connection", "down", "id", "Casa:5G"]
        );
    }

    #[test]
    fn watch_emits_changes_and_stops_the_monitor() {
        // Dos ráfagas de líneas: la primera cambia el estado y la segunda no.
        let mut monitor = Command::new("sh");
        monitor.args(["-c", "echo a; echo b; sleep 0.6; echo c; exec sleep 30"]);
        let stop = AtomicBool::new(false);
        let seen = Mutex::new(Vec::new());
        let reads = RefCell::new(0);
        let snap = || {
            *reads.borrow_mut() += 1;
            build(
                if *reads.borrow() == 1 {
                    "disabled"
                } else {
                    "enabled"
                },
                "",
                "",
            )
        };
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("smooty/net.pid");
        let start = Instant::now();
        thread::scope(|s| {
            s.spawn(|| {
                thread::sleep(Duration::from_millis(1500));
                // Mientras corre, el pid del monitor queda anotado.
                assert!(file.exists(), "no anotó el pid del monitor");
                stop.store(true, Ordering::Relaxed);
            });
            watch(
                &stop,
                &|e| seen.lock().unwrap().push(e),
                monitor,
                &snap,
                Some(file.clone()),
            );
        });
        assert!(!file.exists());
        assert_eq!(
            *seen.lock().unwrap(),
            [build("disabled", "", ""), build("enabled", "", "")]
        );
        assert_eq!(reads.into_inner(), 3);
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
