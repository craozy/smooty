//! Paquetes de punta a punta: `sudo`, pacman y paru de mentira, y el ayudante de `sudo` de
//! verdad (este mismo programa), que le pide la contraseña al núcleo por el socket.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use smooty_core::compositor::Env;
use smooty_core::proto::{Event, Secret};
use smooty_core::sys::pkg::{self, Askpass, Job, Parent, Tools};
use smooty_core::sys::upd;

use common::{Serve, write_program};

const PASSWORD: &str = "clave-buena-123";
const PACMAN_OUT: &str = include_str!("fixtures/pkg/pacman-install-btop.txt");
const PARU_OUT: &str = include_str!("fixtures/pkg/paru-install-vscode.txt");

/// Una carpeta con `bin/` (el único `PATH`: nunca el sudo de verdad) y `run/` (el
/// `XDG_RUNTIME_DIR`), las dos privadas.
struct Fakes {
    dir: tempfile::TempDir,
}

impl Fakes {
    fn new() -> Fakes {
        let dir = tempfile::tempdir().unwrap();
        for sub in ["bin", "run", "root/usr/bin"] {
            let path = dir.path().join(sub);
            fs::create_dir_all(&path).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        }
        Fakes { dir }
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }

    /// Un programa de mentira que anota sus argumentos, su entorno y su entrada en
    /// `<name>.args`, `<name>.env` y `<name>.stdin`, y después hace `body`. sudo, pacman y
    /// makepkg van en `root/usr/bin` (su ruta fija bajo la raíz de mentira); los demás, en
    /// `bin` (el `PATH`).
    fn program(&self, name: &str, body: &str) {
        let d = self.dir.path().display();
        let at = match name {
            "sudo" | "pacman" | "makepkg" | "paru" | "yay" => format!("root/usr/bin/{name}"),
            _ => format!("bin/{name}"),
        };
        write_program(
            &self.path(&at),
            &format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{d}/{name}.args'\n/usr/bin/env >> '{d}/{name}.env'\n/bin/cat >> '{d}/{name}.stdin'\n{body}\n"
            ),
        );
    }

    /// Un sudo de mentira que pide la contraseña con `SUDO_ASKPASS`, como el de verdad.
    /// Si está mal lo vuelve a intentar (como sudo) y anota si el ayudante le dio algo.
    fn sudo(&self) {
        let d = self.dir.path().display();
        self.program(
            "sudo",
            &format!(
                r#"if [ "$1" = -k ]; then
  pw=$("$SUDO_ASKPASS" '[sudo] password for ana: ') || exit 1
  [ "$pw" = '{PASSWORD}' ] && exit 0
  if "$SUDO_ASKPASS" '[sudo] password for ana: ' >/dev/null; then echo dio >> '{d}/retry'; else echo nada >> '{d}/retry'; fi
  echo 'Sorry, try again.' >&2
  exit 1
fi
shift
pw=$("$SUDO_ASKPASS" '[sudo] password for ana: ') || {{ echo 'sudo: no password was provided' >&2; exit 1; }}
[ "$pw" = '{PASSWORD}' ] || exit 1
exec "$@""#
            ),
        );
    }

    fn tools(&self) -> Tools {
        Tools {
            path: Some(self.path("bin").to_string_lossy().into_owned()),
            exe: PathBuf::from(env!("CARGO_BIN_EXE_smooty-core")),
            runtime: Some(self.path("run")),
            // Los `sudo` de mentira son guiones de `sh`.
            parent: sh(),
            root: self.path("root"),
            get: Arc::new(|url| panic!("no tenía que pedir {url}")),
        }
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.path(rel)).unwrap_or_default()
    }

    /// Todo lo que anotaron los programas de mentira.
    fn logs(&self) -> String {
        let mut all = String::new();
        for entry in fs::read_dir(self.dir.path()).unwrap() {
            let path = entry.unwrap().path();
            if path.is_file() {
                all.push_str(&fs::read_to_string(&path).unwrap_or_default());
            }
        }
        all
    }
}

/// El `sh` que corre los guiones: el padre del ayudante cuando lo llama un sudo de mentira.
fn sh() -> Parent {
    Parent::Exe(fs::canonicalize("/bin/sh").unwrap())
}

fn install(fakes: &Fakes, name: &str, origin: &str, password: &str) -> Vec<Value> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    pkg::install(
        &fakes.tools(),
        Job {
            id: 3,
            name: name.into(),
            origin: origin.into(),
            password: Secret(password.into()),
        },
        &move |e: Event| sink.lock().unwrap().push(serde_json::to_value(&e).unwrap()),
    );
    let events = events.lock().unwrap().clone();
    // La contraseña nunca sale en un evento.
    for e in &events {
        assert!(!e.to_string().contains(password), "{e}");
    }
    events
}

fn states(events: &[Value]) -> Vec<String> {
    events
        .iter()
        .filter(|e| e["ev"] == "pkg_state")
        .map(|e| e["state"].as_str().unwrap().to_string())
        .collect()
}

fn lines(events: &[Value]) -> Vec<String> {
    events
        .iter()
        .filter(|e| e["ev"] == "pkg_out")
        .map(|e| {
            assert_eq!(e["id"], 3);
            e["line"].as_str().unwrap().to_string()
        })
        .collect()
}

/// Las etapas, sin repetir las seguidas, y si el avance nunca bajó.
fn phases(events: &[Value]) -> (Vec<String>, bool) {
    let mut seen: Vec<String> = Vec::new();
    let mut last = 0;
    let mut up = true;
    for e in events.iter().filter(|e| e["state"] == "corriendo") {
        let pct = e["pct"].as_u64().unwrap();
        up &= pct >= last;
        last = pct;
        let phase = e["phase"].as_str().unwrap();
        if !phase.is_empty() && seen.last().map(String::as_str) != Some(phase) {
            seen.push(phase.into());
        }
    }
    (seen, up)
}

/// Nada quedó en la carpeta privada: ni el socket ni el enlace.
fn nothing_left(fakes: &Fakes) {
    let smooty = fakes.path("run/smooty");
    let left: Vec<_> = fs::read_dir(&smooty)
        .map(|d| d.map(|e| e.unwrap().path()).collect())
        .unwrap_or_default();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn repo_install_streams_clean_output_and_finds_the_app() {
    let fakes = Fakes::new();
    fakes.sudo();
    let fixture = fakes.path("out.txt");
    fs::write(&fixture, PACMAN_OUT).unwrap();
    let apps = fakes.path("share/applications");
    fs::create_dir_all(&apps).unwrap();
    fs::write(
        apps.join("btop.desktop"),
        "[Desktop Entry]\nType=Application\nName=btop++\nExec=btop\n",
    )
    .unwrap();
    fakes.program(
        "pacman",
        &format!(
            "case \"$1\" in -Qlq) printf '%s\\n' /usr/bin/btop '{}/btop.desktop';; -S) /bin/cat '{}';; esac",
            apps.display(),
            fixture.display()
        ),
    );

    let events = install(&fakes, "btop", "repo", PASSWORD);
    let states = states(&events);
    assert_eq!(states.first().map(String::as_str), Some("validando"));
    assert_eq!(states.last().map(String::as_str), Some("ok"), "{events:?}");
    assert!(states[1..states.len() - 1].iter().all(|s| s == "corriendo"));
    let done = events.last().unwrap();
    assert_eq!(done["pct"], 100);
    assert_eq!(done["error"], "");
    assert_eq!(
        done["apps"],
        json!([{"name": "btop++", "desktop": apps.join("btop.desktop")}])
    );
    let expected: Vec<&str> = PACMAN_OUT.lines().map(str::trim_end).collect();
    assert_eq!(lines(&events), expected);
    assert_eq!(
        phases(&events),
        (
            vec![
                "resolviendo".into(),
                "descargando".into(),
                "verificando".into(),
                "instalando".into()
            ],
            true
        )
    );

    // Lo que se corrió: sudo valida y después corre pacman, sin la contraseña en los
    // argumentos, el entorno ni la entrada de nadie.
    // pacman con su ruta fija: ni el `PATH` de la persona ni el de sudo.
    assert_eq!(
        fakes.read("sudo.args"),
        format!(
            "-k -A -v\n-A {} -S --needed --noconfirm --color never -- btop\n",
            fakes.path("root/usr/bin/pacman").display()
        )
    );
    assert_eq!(
        fakes.read("pacman.args"),
        "-S --needed --noconfirm --color never -- btop\n-Qlq -- btop\n"
    );
    let env = fakes.read("sudo.env");
    assert!(env.contains("SUDO_ASKPASS=") && env.contains("SMOOTY_ASKPASS_TOKEN="));
    assert!(env.contains("LC_ALL=C.UTF-8\n"), "{env}");
    assert_eq!(fakes.read("sudo.stdin"), "");
    assert!(!fakes.logs().contains(PASSWORD));
    nothing_left(&fakes);
}

#[test]
fn aur_install_with_paru_asks_as_many_times_as_needed() {
    let fakes = Fakes::new();
    fakes.sudo();
    let fixture = fakes.path("out.txt");
    fs::write(&fixture, PARU_OUT).unwrap();
    let d = fakes.path("").display().to_string();
    let sudo = fakes.path("root/usr/bin/sudo");
    // paru corre makepkg con lo que le dicen en `--makepkg` y llama a sudo varias veces
    // (dependencias, instalar lo compilado), con `--sudoflags`.
    fakes.program(
        "paru",
        &format!(
            r#"mk=; prev=; for a in "$@"; do [ "$prev" = --makepkg ] && mk=$a; prev=$a; done
"$mk" --printsrcinfo || exit 8
for n in 1 2 3; do '{}' -A /bin/sh -c "echo bien >> '{d}/paru.asked'" || exit 9; done
/bin/cat '{}'"#,
            sudo.display(),
            fixture.display()
        ),
    );
    fakes.program("pacman", "exit 0");
    fakes.program("makepkg", "exit 0");
    let events = install(&fakes, "visual-studio-code-bin", "aur", PASSWORD);
    assert_eq!(
        states(&events).last().map(String::as_str),
        Some("ok"),
        "{events:?}"
    );
    assert_eq!(fakes.read("paru.asked"), "bien\nbien\nbien\n");
    let wrapper = fakes.path(&format!(
        "run/smooty/pkg-{}/smooty-makepkg",
        std::process::id()
    ));
    assert_eq!(
        fakes.read("paru.args"),
        format!(
            "-S --needed --noconfirm --color never --skipreview --makepkg {} --sudoflags -A -- visual-studio-code-bin\n",
            wrapper.display()
        )
    );
    assert_eq!(fakes.read("sudo.args").lines().next(), Some("-k -A -v"));
    // makepkg (y el `build()` del PKGBUILD) corre sin las variables del ayudante.
    assert_eq!(fakes.read("makepkg.args"), "--printsrcinfo\n");
    let env = fakes.read("makepkg.env");
    assert!(env.contains("LC_ALL="), "{env}");
    for var in [
        "SUDO_ASKPASS",
        "SMOOTY_ASKPASS_SOCK",
        "SMOOTY_ASKPASS_TOKEN",
    ] {
        assert!(!env.contains(&format!("{var}=")), "{var}: {env}");
    }
    assert!(fakes.read("paru.env").contains("SMOOTY_ASKPASS_TOKEN="));
    let out = lines(&events);
    assert!(out.contains(&"==> Making package: visual-studio-code-bin 1.151.1-2 (Fri 25 Dec 2026 10:00:00 AM UTC)".to_string()));
    // Ni colores ni retornos de carro.
    assert!(out.iter().all(|l| !l.contains(['\u{1b}', '\r'])));
    assert!(out.iter().any(|l| l.starts_with("100  152M")));
    assert_eq!(
        phases(&events).0,
        [
            "resolviendo",
            "pkgbuild",
            "compilando",
            "verificando",
            "instalando"
        ]
    );
    assert!(!fakes.logs().contains(PASSWORD));
    nothing_left(&fakes);
}

#[test]
fn wrong_password_is_mal_after_a_single_try() {
    let fakes = Fakes::new();
    fakes.sudo();
    fakes.program("pacman", "exit 0");
    let start = std::time::Instant::now();
    let events = install(&fakes, "btop", "repo", "mala");
    assert_eq!(states(&events), ["validando", "mal"]);
    // sudo volvió a pedirla: el núcleo no le contestó y lo cortó antes de que PAM anotara
    // otro intento fallido (el sudo de mentira nunca llegó a anotar nada).
    assert_eq!(fakes.read("retry"), "");
    assert!(
        start.elapsed() < std::time::Duration::from_secs(3),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(fakes.read("pacman.args"), "");
    nothing_left(&fakes);
}

/// Con la cuenta bloqueada, sudo lo dice y vuelve a pedir la contraseña: se lo corta, pero
/// lo que dijo gana sobre «contraseña incorrecta».
#[test]
fn locked_account_wins_when_sudo_asks_again() {
    let fakes = Fakes::new();
    fakes.program("pacman", "exit 0");
    fakes.program(
        "sudo",
        r#"pw=$("$SUDO_ASKPASS" x) || exit 1
echo 'The account is locked due to 3 failed logins.' >&2
"$SUDO_ASKPASS" x >/dev/null
echo 'sudo: 1 incorrect password attempt' >&2
exit 1"#,
    );
    let start = std::time::Instant::now();
    let events = install(&fakes, "btop", "repo", "mala");
    let last = events.last().unwrap();
    assert_eq!(last["state"], "error", "{events:?}");
    assert_eq!(
        last["error"],
        "La cuenta está bloqueada por muchos intentos fallidos: esperá unos minutos."
    );
    assert!(
        start.elapsed() < std::time::Duration::from_secs(3),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(fakes.read("pacman.args"), "");
    nothing_left(&fakes);
}

#[test]
fn sudo_refusals_say_why() {
    let fakes = Fakes::new();
    fakes.program("pacman", "exit 0");
    let last = |stderr: &str| {
        fakes.program("sudo", &format!("printf '{stderr}' >&2; exit 1"));
        let events = install(&fakes, "btop", "repo", PASSWORD);
        let last = events.last().unwrap().clone();
        (
            last["state"].as_str().unwrap().to_string(),
            last["error"].as_str().unwrap().to_string(),
        )
    };
    assert_eq!(
        last("The account is locked due to 3 failed logins.\\n(10 minutes left to unlock)\\n"),
        (
            "error".into(),
            "La cuenta está bloqueada por muchos intentos fallidos: esperá unos minutos.".into()
        )
    );
    assert_eq!(
        last("Sorry, try again.\\nsudo: 1 incorrect password attempt\\n"),
        ("mal".into(), String::new())
    );
    assert_eq!(
        last("sudo: sorry, you must have a tty to run sudo\\n\\n"),
        (
            "error".into(),
            "sudo: sorry, you must have a tty to run sudo".into()
        )
    );
    assert_eq!(fakes.read("pacman.args"), "");
}

#[test]
fn failure_says_why() {
    let fakes = Fakes::new();
    fakes.sudo();
    fakes.program(
        "pacman",
        "echo 'resolving dependencies...'; echo 'error: target not found: btop' >&2; exit 1",
    );
    let events = install(&fakes, "btop", "repo", PASSWORD);
    let last = events.last().unwrap();
    assert_eq!(last["state"], "error");
    assert_eq!(last["error"], "target not found: btop");
    assert!(lines(&events).contains(&"error: target not found: btop".to_string()));
    nothing_left(&fakes);

    fakes.program(
        "pacman",
        "echo 'error: failed to init transaction (unable to lock database)' >&2; exit 1",
    );
    let events = install(&fakes, "btop", "repo", PASSWORD);
    assert_eq!(
        events.last().unwrap()["error"],
        "Otro programa está instalando: probá en un rato."
    );
}

/// «Actualizar todo» con el ayudante de verdad: pacman con `-Syu` y después paru con
/// `-Sua`, que vuelve a pedir la contraseña por el socket con su propio sudo. La contraseña
/// no sale en argumentos, entorno, entrada ni eventos, y no queda nada en la carpeta.
#[test]
fn upgrade_all_asks_through_the_same_socket() {
    let fakes = Fakes::new();
    fakes.sudo();
    let syu = fakes.path("syu.txt");
    fs::write(&syu, include_str!("fixtures/upd/pacman-Syu.txt")).unwrap();
    fakes.program("pacman", &format!("/bin/cat '{}'", syu.display()));
    let d = fakes.path("").display().to_string();
    let sudo = fakes.path("root/usr/bin/sudo");
    fakes.program(
        "paru",
        &format!(
            "'{}' -A /bin/sh -c \"echo bien >> '{d}/paru.asked'\" || exit 9\necho 'upgrading visual-studio-code-bin...'",
            sudo.display()
        ),
    );
    fakes.program("makepkg", "exit 0");
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    let ran = upd::upgrade(
        &fakes.tools(),
        3,
        Secret(PASSWORD.into()),
        true,
        &move |e: Event| sink.lock().unwrap().push(serde_json::to_value(&e).unwrap()),
    );
    assert!(ran);
    let events = events.lock().unwrap().clone();
    for e in &events {
        assert!(!e.to_string().contains(PASSWORD), "{e}");
    }
    let last = events.last().unwrap();
    assert_eq!(
        (&last["state"], &last["pct"], &last["reboot"]),
        (&json!("ok"), &json!(100), &json!(true)),
        "{events:?}"
    );
    assert_eq!(states(&events)[0], "validando");
    assert_eq!(fakes.read("paru.asked"), "bien\n");
    assert_eq!(
        fakes.read("sudo.args").lines().take(2).collect::<Vec<_>>(),
        [
            "-k -A -v".to_string(),
            format!(
                "-A {} -Syu --noconfirm --color never",
                fakes.path("root/usr/bin/pacman").display()
            )
        ]
    );
    assert!(
        fakes
            .read("paru.args")
            .starts_with("-Sua --noconfirm --color never --skipreview --makepkg ")
    );
    let (seen, up) = phases(&events);
    assert!(up, "{seen:?}");
    assert_eq!(seen.first().map(String::as_str), Some("resolviendo"));
    assert_eq!(seen.last().map(String::as_str), Some("instalando"));
    // mkinitcpio («==> Starting build: '…'») no es compilar.
    assert!(!seen.iter().any(|p| p == "compilando"), "{seen:?}");
    // El comando de AUR sale justo antes de lo que dice paru.
    let out = lines(&events);
    let at = out.iter().position(|l| l == "$ paru -Sua --noconfirm");
    assert_eq!(
        at.map(|i| &out[i + 1]).map(String::as_str),
        Some("upgrading visual-studio-code-bin..."),
        "{out:?}"
    );
    assert!(!fakes.logs().contains(PASSWORD));
    nothing_left(&fakes);
}

#[test]
fn huge_output_does_not_flood_the_shell() {
    let fakes = Fakes::new();
    fakes.sudo();
    fakes.program("pacman", "/usr/bin/seq 1 20000; echo fin");
    let events = install(&fakes, "btop", "repo", PASSWORD);
    assert_eq!(states(&events).last().map(String::as_str), Some("ok"));
    let out = lines(&events);
    assert!(out.len() < 5000, "{}", out.len());
    assert!(out.iter().any(|l| l.starts_with("… (+")), "{out:?}");
    // Lo último siempre llega.
    assert_eq!(out.last().map(String::as_str), Some("fin"));
}

/// pacman escribe en un archivo de la carpeta privada, no en una tubería: si el núcleo se
/// cae a mitad de la instalación, pacman no muere por escribir (SIGPIPE).
#[test]
fn output_goes_to_a_private_file_and_is_told_in_time() {
    let fakes = Fakes::new();
    fakes.sudo();
    let d = fakes.path("").display().to_string();
    fakes.program(
        "pacman",
        &format!(
            "[ \"$1\" = -S ] || exit 0\nme=$$; fds=$(/usr/bin/readlink /proc/$me/fd/1 /proc/$me/fd/2); echo \"$fds\" > '{d}/fds'\n/usr/bin/seq 1 300\n/bin/sleep 1\necho fin"
        ),
    );
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    pkg::install(
        &fakes.tools(),
        Job {
            id: 3,
            name: "btop".into(),
            origin: "repo".into(),
            password: Secret(PASSWORD.into()),
        },
        &move |e: Event| {
            if let Event::PkgOut { line, .. } = e {
                sink.lock().unwrap().push((line, std::time::Instant::now()));
            }
        },
    );
    let fds = fakes.read("fds");
    let log = fakes.path(&format!("run/smooty/pkg-{}/salida.log", std::process::id()));
    assert_eq!(fds, format!("{0}\n{0}\n", log.display()));
    // El archivo se borra al terminar.
    nothing_left(&fakes);
    // Lo salteado se avisa mientras pacman sigue callado, no recién con la línea siguiente.
    let events = events.lock().unwrap();
    let at = |text: &str| events.iter().find(|(l, _)| l == text).unwrap().1;
    let notice = events
        .iter()
        .find(|(l, _)| l.starts_with("… (+"))
        .unwrap()
        .1;
    assert!(at("fin") - notice > std::time::Duration::from_millis(500));
    assert!(at("300") <= at("fin"));
}

/// Un demonio que se quedó con la salida (lo lanzó un hook de pacman) no sigue ocupando
/// memoria con todo lo escrito: el archivo se vacía antes de borrarlo.
#[test]
fn lingering_daemons_do_not_keep_the_output() {
    let fakes = Fakes::new();
    fakes.sudo();
    let d = fakes.path("").display().to_string();
    fakes.program(
        "pacman",
        &format!("[ \"$1\" = -S ] || exit 0\n/usr/bin/seq 1 200000\n/bin/sleep 5 &\necho $! > '{d}/demonio'"),
    );
    let events = install(&fakes, "btop", "repo", PASSWORD);
    assert_eq!(states(&events).last().map(String::as_str), Some("ok"));
    let pid = fakes.read("demonio").trim().to_string();
    let held = fs::metadata(format!("/proc/{pid}/fd/1")).map(|m| m.len());
    let _ = Command::new("/bin/kill").arg(&pid).status();
    assert_eq!(held.unwrap(), 0);
    nothing_left(&fakes);
}

/// El ayudante de verdad: lanzado por un `sh` (el sudo de mentira) y con el token correcto
/// escribe la contraseña en una línea; con otro token, lanzado por otro programa (un
/// `build()` de AUR que lo corre por su cuenta) o conectándose directo al socket, nada.
#[test]
fn askpass_helper_needs_the_token_and_sudo() {
    let fakes = Fakes::new();
    let exe = Path::new(env!("CARGO_BIN_EXE_smooty-core"));
    let askpass = Askpass::start(&fakes.path("run"), exe, Secret(PASSWORD.into()), sh()).unwrap();
    askpass.unlimit();
    let vars: Env = askpass
        .vars()
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string_lossy().into_owned()))
        .collect();
    // `via_sh`: lo lanza un `sh` que sigue vivo (no lo reemplaza con `exec`), que se anota
    // como el `sudo` que lanzó el núcleo.
    let run = |token: &str, via_link: bool, via_sh: bool| {
        let mut command = Command::new("/bin/sh");
        if via_sh {
            command.args(["-c", "\"$@\"; exit $?", "sh"]);
        } else {
            command.args(["-c", "exec \"$@\"", "sh"]);
        }
        if via_link {
            command.arg(&vars["SUDO_ASKPASS"]);
        } else {
            command.arg(exe).arg("askpass");
        }
        let child = command
            .arg("[sudo] password for ana: ")
            .env_clear()
            .env(pkg::SOCK_VAR, &vars[pkg::SOCK_VAR])
            .env(pkg::TOKEN_VAR, token)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        askpass.allow(child.id(), true);
        child.wait_with_output().unwrap()
    };
    let token = &vars[pkg::TOKEN_VAR];
    for via_link in [true, false] {
        let out = run(token, via_link, true);
        assert!(out.status.success());
        assert_eq!(out.stdout, format!("{PASSWORD}\n").as_bytes());
    }
    let nothing = |out: std::process::Output| {
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
    };
    nothing(run(&"f".repeat(64), true, true));
    // Con el token bueno pero lanzado por esta prueba (no por el `sh` de sudo).
    nothing(run(token, true, false));
    nothing(run(token, false, false));
    // Huérfano: el `sh` anotado lo deja en segundo plano y termina; pasa a ser hijo de init
    // (o de otro proceso que adopta huérfanos), no del `sh`.
    let out = Command::new("/bin/sh")
        .args([
            "-c",
            "(\"$@\" > \"$OUT\" &); exit 0",
            "sh",
            &vars["SUDO_ASKPASS"],
            "x",
        ])
        .env_clear()
        .env(pkg::SOCK_VAR, &vars[pkg::SOCK_VAR])
        .env(pkg::TOKEN_VAR, token)
        .env("OUT", fakes.path("huerfano"))
        .spawn()
        .unwrap();
    askpass.allow(out.id(), true);
    let _ = out.wait_with_output();
    std::thread::sleep(std::time::Duration::from_millis(600));
    assert_eq!(fakes.read("huerfano"), "");
    // Ni conectándose directo: esta prueba no es el ayudante.
    assert!(pkg::ask(Path::new(&vars[pkg::SOCK_VAR]), token).is_err());
    // Terminada la instalación, el enlace y el socket ya no están.
    drop(askpass);
    assert!(fs::symlink_metadata(&vars["SUDO_ASKPASS"]).is_err());
    nothing(
        Command::new(exe)
            .arg("askpass")
            .env_clear()
            .env(pkg::SOCK_VAR, &vars[pkg::SOCK_VAR])
            .env(pkg::TOKEN_VAR, token)
            .output()
            .unwrap(),
    );
}

/// Un ayudante lanzado por un proceso que el núcleo no lanzó (un `build()` de AUR que corre
/// su propio `sh`, o su propio sudo) no recibe nada, aunque tenga el token.
#[test]
fn askpass_helper_outside_our_processes_gets_nothing() {
    let fakes = Fakes::new();
    let exe = Path::new(env!("CARGO_BIN_EXE_smooty-core"));
    let askpass = Askpass::start(&fakes.path("run"), exe, Secret(PASSWORD.into()), sh()).unwrap();
    askpass.unlimit();
    let vars: Env = askpass
        .vars()
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string_lossy().into_owned()))
        .collect();
    let out = Command::new("/bin/sh")
        .args(["-c", "\"$@\"; exit $?", "sh", &vars["SUDO_ASKPASS"], "x"])
        .env_clear()
        .env(pkg::SOCK_VAR, &vars[pkg::SOCK_VAR])
        .env(pkg::TOKEN_VAR, &vars[pkg::TOKEN_VAR])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
}

/// Por `serve`: el ayudante al arrancar, la búsqueda (oficiales y después AUR) y un nombre
/// raro que no llega a correr nada.
#[test]
fn serve_answers_packages() {
    let fakes = Fakes::new();
    fakes.program("paru", "exit 0");
    fakes.program(
        "pacman",
        "case \"$3\" in -Ss) printf 'extra/btop 1.4.8-1 [installed]\\n    A monitor of resources\\n';; -Si) printf 'Repository      : extra\\nName            : btop\\nInstalled Size  : 1747.06 KiB\\n';; esac",
    );
    let aur = fakes.path("aur.json");
    fs::copy("tests/fixtures/pkg/aur-search-btop.json", &aur).unwrap();
    fakes.program(
        "curl",
        &format!("/bin/cat '{}'; printf '\\n200'", aur.display()),
    );
    fakes.program("sudo", "exit 0");
    common::no_ai(&fakes.path("bin"), false);
    let mut env = Env::new();
    env.insert(
        "PATH".into(),
        fakes.path("bin").to_string_lossy().into_owned(),
    );
    env.insert("HOME".into(), fakes.path("").to_string_lossy().into_owned());
    env.insert(
        "XDG_RUNTIME_DIR".into(),
        fakes.path("run").to_string_lossy().into_owned(),
    );
    // La raíz de mentira: ahí están pacman y sudo, con su ruta fija.
    env.insert(
        "SMOOTY_ROOT".into(),
        fakes.path("root").to_string_lossy().into_owned(),
    );
    let mut serve = Serve::start(env);
    let (helper, _) = serve.until("pkg_helper");
    assert_eq!(helper, json!({"ev": "pkg_helper", "aur": "paru"}));

    serve.send(r#"{"cmd":"pkg_search","id":5,"q":"btop"}"#);
    let (repo, _) = serve.until("pkg_results");
    assert_eq!(
        repo,
        json!({"ev": "pkg_results", "id": 5, "origin": "repo", "error": "", "items": [
            {"name": "btop", "version": "1.4.8-1", "repo": "extra", "desc": "A monitor of resources",
             "size": 1788989, "votes": 0, "installed": true, "outdated": false}
        ]})
    );
    let (aur, _) = serve.until("pkg_results");
    assert_eq!(aur["origin"], "aur");
    assert_eq!(aur["items"].as_array().unwrap().len(), 5);
    assert_eq!(aur["items"][0]["name"], "btop-git");

    serve.send(r#"{"cmd":"pkg_install","id":6,"name":"-rf","origin":"repo","password":"x"}"#);
    let (state, _) = serve.until("pkg_state");
    assert_eq!(
        state,
        json!({"ev": "pkg_state", "id": 6, "state": "error", "phase": "", "pct": 0,
               "error": "El nombre del paquete no es válido.", "apps": []})
    );
    serve.send(r#"{"cmd":"pkg_helper"}"#);
    let (helper, _) = serve.until("pkg_helper");
    assert_eq!(helper["aur"], "paru");
    serve.close();
    assert_eq!(fakes.read("sudo.args"), "");
}
