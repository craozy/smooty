//! La pantalla de inicio: el compositor mínimo, los datos que le deja el núcleo y
//! "Entrar sin contraseña", con un `sudo` de mentira que corre de verdad `cp` e
//! `install` en una carpeta temporal.

use std::cell::RefCell;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use image::{Rgb, RgbImage};
use serde_json::Value;
use smooty_core::color::Style;
use smooty_core::compositor::Kind;
use smooty_core::config;
use smooty_core::greeter::{self, GreeterMsg, Look, Paths, auto, host, sync};
use smooty_core::proto::{Event, Secret};
use smooty_core::sys::Sudo;
use smooty_core::themes::Pal;

const DATE: &str = "2026-12-23";
const PASSWORD: &str = "clave-secreta-123";

/// El `config.toml` que trae el paquete de greetd.
const STOCK: &str = r#"[terminal]
# The VT to run the greeter on. Can be "next", "current" or a number
# designating the VT.
vt = 1

# The default session, also known as the greeter.
[default_session]

# `agreety` is the bundled agetty/login(1) replacement.
command = "smooty-greeter"

# The user to run the command as.
user = "greeter"
"#;

/// Las cuentas del equipo de mentira: solo `ana` es una persona.
const PASSWD: &str = "root:x:0:0::/root:/bin/bash
greeter:x:964:964::/var/lib/greeter:/usr/bin/nologin
ana:x:1000:1000:Ana:/home/ana:/bin/bash
sinshell:x:1001:1001::/home/sinshell:/usr/bin/false
nobody:x:65534:65534:Nobody:/:/usr/bin/nologin
";

fn pal() -> Pal {
    Pal::smooty(302.0, 0.14, Style::Vibrante, true)
}

fn look(same: bool, session: &str) -> Look {
    Look {
        same,
        session: session.into(),
        layout: "latam".into(),
        lang: "pt".into(),
        ..Look::default()
    }
}

fn json(dir: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(dir.join("greeter.json")).unwrap()).unwrap()
}

/// Una imagen de `w`×`h` en `dir/name`.
fn image(dir: &Path, name: &str, w: u32, h: u32) -> PathBuf {
    let path = dir.join(name);
    RgbImage::from_pixel(w, h, Rgb([200, 120, 40]))
        .save(&path)
        .unwrap();
    path
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

// ---------------------------------------------------------------- compositor mínimo

#[test]
fn host_config_has_layout_and_start() {
    let exits = [
        (Kind::Hyprland, "hyprctl dispatch exit"),
        (Kind::Niri, "niri msg action quit --skip-confirmation"),
        (Kind::Sway, "swaymsg exit"),
        (Kind::Mango, "mmsg dispatch quit"),
    ];
    for (kind, exit) in exits {
        let text = host::config_for(kind, false, "latam", "/x/shell.qml").unwrap();
        assert!(
            text.starts_with(&format!("{}\n", config::marker(kind))),
            "{kind:?}: {text}"
        );
        assert!(
            text.contains(&config::keyboard(kind, "latam")),
            "{kind:?}: {text}"
        );
        assert!(
            text.contains(&format!("qs -p /x/shell.qml; {exit}")),
            "{kind:?}: {text}"
        );
        assert!(!text.contains("bind"), "{kind:?}: {text}");
        assert!(!text.contains("grp:alt_shift_toggle"), "{kind:?}: {text}");
        assert!(text.ends_with('\n'), "{kind:?}: {text:?}");
    }
    let hyprland = host::config_for(Kind::Hyprland, false, "latam", "/x/shell.qml").unwrap();
    assert!(
        hyprland.contains("exec-once = sh -c 'qs -p /x/shell.qml; hyprctl dispatch exit'"),
        "{hyprland}"
    );
    assert!(
        hyprland.contains("disable_hyprland_logo = true"),
        "{hyprland}"
    );
    assert!(
        hyprland.contains("disable_splash_rendering = true"),
        "{hyprland}"
    );
    let niri = host::config_for(Kind::Niri, false, "latam", "/x/shell.qml").unwrap();
    assert!(
        niri.contains(
            r#"spawn-at-startup "sh" "-c" "qs -p /x/shell.qml; niri msg action quit --skip-confirmation""#
        ),
        "{niri}"
    );
    assert!(
        niri.contains("hotkey-overlay {\n    skip-at-startup\n}"),
        "{niri}"
    );
    let sway = host::config_for(Kind::Sway, false, "latam", "/x/shell.qml").unwrap();
    assert!(
        sway.contains("exec sh -c 'qs -p /x/shell.qml; swaymsg exit'"),
        "{sway}"
    );
    // Mango 0.19: las claves y la orden de salir que acepta de verdad.
    assert_eq!(
        host::config_for(Kind::Mango, false, "latam", "/x/shell.qml").unwrap(),
        format!(
            "{}\nxkb_rules_layout=latam\n\ngap_inner_horizontal=0\ngap_inner_vertical=0\ngap_outer_horizontal=0\ngap_outer_vertical=0\nborder_px=0\nanimations=0\n\nexec_once=sh -c 'qs -p /x/shell.qml; mmsg dispatch quit'\n",
            config::marker(Kind::Mango)
        )
    );
}

#[test]
fn greeter_host_lua() {
    // Hyprland ≥ 0.57 solo lee Lua: el mismo compositor mínimo, con su API.
    let text = host::config_for(Kind::Hyprland, true, "latam", "/x/shell.qml").unwrap();
    assert_eq!(
        text,
        format!(
            "{}\n{}\n\n{}\n",
            config::marker_for(Kind::Hyprland, true),
            config::keyboard_lua("latam"),
            r#"hl.config({
    general = {
        gaps_in = 0,
        gaps_out = 0,
        border_size = 0,
    },
    animations = {
        enabled = false,
    },
    misc = {
        disable_hyprland_logo = true,
        disable_splash_rendering = true,
        disable_watchdog_warning = true,
        disable_xdg_env_checks = true,
        disable_hyprland_guiutils_check = true,
    },
    ecosystem = {
        no_update_news = true,
        no_donation_nag = true,
    },
})

hl.on("hyprland.start", function()
    hl.exec_cmd("sh -c 'qs -p /x/shell.qml; hyprctl dispatch \"hl.dsp.exit()\"'")
end)"#
        )
    );
    assert!(text.starts_with("-- Generado por Smooty."), "{text}");
    assert!(!text.contains("bind"), "{text}");
    let two = host::config_for(Kind::Hyprland, true, "us,es", "/opt/mi smooty/shell.qml").unwrap();
    assert!(two.contains(&config::keyboard_lua("us,es")), "{two}");
    assert!(
        two.contains(r#"hl.exec_cmd("sh -c 'qs -p \"/opt/mi smooty/shell.qml\"; hyprctl dispatch \"hl.dsp.exit()\"'")"#),
        "{two}"
    );
    // La forma de Lua no cambia a los demás compositores.
    for kind in [Kind::Niri, Kind::Sway, Kind::Mango] {
        assert_eq!(
            host::config_for(kind, true, "latam", "/x/shell.qml"),
            host::config_for(kind, false, "latam", "/x/shell.qml")
        );
    }
    assert_eq!(
        host::config_for(Kind::Hyprland, true, "us", "/a#b/shell.qml"),
        Err("La ruta del QML no puede tener '#': \"/a#b/shell.qml\"".to_string())
    );
}

#[test]
fn host_two_layouts_add_toggle() {
    for kind in [Kind::Hyprland, Kind::Niri, Kind::Sway, Kind::Mango] {
        let text = host::config_for(kind, false, "us,es", "/x/shell.qml").unwrap();
        assert!(
            text.contains(&config::keyboard(kind, "us,es")),
            "{kind:?}: {text}"
        );
        assert!(text.contains("grp:alt_shift_toggle"), "{kind:?}: {text}");
    }
}

#[test]
fn host_quotes_spaces_and_rejects_odd_qml_paths() {
    let sway = host::config_for(Kind::Sway, false, "us", "/opt/mi smooty/shell.qml").unwrap();
    assert!(
        sway.contains(r#"exec sh -c 'qs -p "/opt/mi smooty/shell.qml"; swaymsg exit'"#),
        "{sway}"
    );
    let niri = host::config_for(Kind::Niri, false, "us", "/opt/mi smooty/shell.qml").unwrap();
    assert!(
        niri.contains(r#""-c" "qs -p \"/opt/mi smooty/shell.qml\"; niri msg"#),
        "{niri}"
    );
    for (qml, msg) in [
        (
            "/a#b/shell.qml",
            "La ruta del QML no puede tener '#': \"/a#b/shell.qml\"",
        ),
        (
            "/$HOME/shell.qml",
            "La ruta del QML no puede tener '$': \"/$HOME/shell.qml\"",
        ),
        (
            "/it's.qml",
            "La ruta del QML no puede tener '\\'': \"/it's.qml\"",
        ),
        (
            "/a\nexec x",
            "La ruta del QML no puede tener '\\n': \"/a\\nexec x\"",
        ),
        (
            "shell.qml",
            "La ruta del QML tiene que ser absoluta: \"shell.qml\"",
        ),
    ] {
        for kind in [Kind::Hyprland, Kind::Niri, Kind::Sway, Kind::Mango] {
            assert_eq!(
                host::config_for(kind, false, "us", qml),
                Err(msg.to_string()),
                "{qml:?}"
            );
        }
    }
    let long = format!("/{}.qml", "a".repeat(160));
    assert!(
        host::config_for(Kind::Mango, false, "us", &long)
            .unwrap_err()
            .starts_with("La ruta del QML es demasiado larga (más de 160 bytes)")
    );
}

// ---------------------------------------------------------------- datos compartidos

#[test]
fn sync_writes_json_colors_and_host() {
    let dir = tempfile::tempdir().unwrap();
    let pics = tempfile::tempdir().unwrap();
    let wall = image(pics.path(), "fondo.png", 40, 20);
    let pal = pal();
    sync::write(dir.path(), &look(true, "Niri"), Some(&pal), Some(&wall)).unwrap();

    let data = json(dir.path());
    let colors: std::collections::BTreeMap<String, String> =
        serde_json::from_value(data["colors"].clone()).unwrap();
    assert_eq!(colors.len(), 12, "{data}");
    assert_eq!(colors, pal.colors);
    assert_eq!(
        data,
        serde_json::json!({
            "version": 1,
            "dark": true,
            "colors": pal.colors,
            "wallpaper": "wallpaper.jpg",
            "font": "Google Sans Flex",
            "redondez": 100,
            "rebote": 50,
            "velocidad": 100,
            "calma": false,
            "session": "Niri",
            "remember": true,
            "layout": "latam",
            "lang": "pt"
        })
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("host")).unwrap(),
        "niri\n"
    );
    let jpg = image::open(dir.path().join("wallpaper.jpg")).unwrap();
    assert_eq!((jpg.width(), jpg.height()), (40, 20));
    assert_eq!(
        image::ImageFormat::from_path(dir.path().join("wallpaper.jpg")).unwrap(),
        image::ImageFormat::Jpeg
    );
    for name in ["greeter.json", "wallpaper.jpg", "host"] {
        assert_eq!(mode(&dir.path().join(name)), 0o644, "{name}");
    }
    // Solo quedan los tres archivos: ningún temporal.
    let mut names: Vec<String> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["greeter.json", "host", "wallpaper.jpg"]);

    // El compositor sale del nombre de la sesión, sin importar mayúsculas.
    for (session, host) in [
        ("MangoWC", "mango\n"),
        ("hyprland", "hyprland\n"),
        ("SWAY", "sway\n"),
        ("Plasma (Wayland)", ""),
        ("", ""),
    ] {
        sync::write(dir.path(), &look(true, session), Some(&pal), None).unwrap();
        assert_eq!(
            fs::read_to_string(dir.path().join("host")).unwrap(),
            host,
            "{session}"
        );
        // Sin fondo nuevo, el que estaba sigue.
        assert_eq!(json(dir.path())["wallpaper"], "wallpaper.jpg");
        assert_eq!(json(dir.path())["session"], session);
    }
}

#[test]
fn sync_files_are_readable_by_greeter_even_with_umask_077() {
    let dir = tempfile::tempdir().unwrap();
    let pics = tempfile::tempdir().unwrap();
    let wall = image(pics.path(), "fondo.png", 40, 20);
    let out = Command::new("sh")
        .args(["-c", "umask 077; exec \"$0\" \"$@\""])
        .arg(env!("CARGO_BIN_EXE_smooty-core"))
        .args(["greeter-sync", "--wallpaper"])
        .arg(&wall)
        .arg("--dir")
        .arg(dir.path())
        .args(["--session", "Sway"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for name in ["greeter.json", "wallpaper.jpg", "host"] {
        assert_eq!(mode(&dir.path().join(name)), 0o644, "{name}");
    }
    assert_eq!(
        fs::read_dir(dir.path()).unwrap().count(),
        3,
        "ningún temporal"
    );
}

#[test]
fn sync_not_same_has_null_colors_and_removes_wallpaper() {
    let dir = tempfile::tempdir().unwrap();
    let pics = tempfile::tempdir().unwrap();
    let wall = image(pics.path(), "fondo.png", 40, 20);
    let light = Pal::smooty(302.0, 0.14, Style::Vibrante, false);
    sync::write(dir.path(), &look(true, "Sway"), Some(&light), Some(&wall)).unwrap();
    assert!(dir.path().join("wallpaper.jpg").exists());
    assert_eq!(json(dir.path())["dark"], false);

    sync::write(dir.path(), &look(false, "Sway"), Some(&light), Some(&wall)).unwrap();
    let data = json(dir.path());
    assert_eq!(data["colors"], Value::Null, "{data}");
    assert_eq!(data["wallpaper"], "", "{data}");
    assert_eq!(data["dark"], true, "{data}");
    assert_eq!(data["session"], "Sway", "{data}");
    assert!(!dir.path().join("wallpaper.jpg").exists());
    assert_eq!(
        fs::read_to_string(dir.path().join("host")).unwrap(),
        "sway\n"
    );

    // Con `same` y sin paleta todavía: sin colores, pero con el fondo.
    sync::write(dir.path(), &look(true, "Sway"), None, Some(&wall)).unwrap();
    let data = json(dir.path());
    assert_eq!(data["colors"], Value::Null, "{data}");
    assert_eq!(data["wallpaper"], "wallpaper.jpg", "{data}");
}

#[test]
fn sync_shrinks_wallpaper() {
    let dir = tempfile::tempdir().unwrap();
    let pics = tempfile::tempdir().unwrap();
    let wall = image(pics.path(), "grande.png", 3000, 1000);
    sync::write(dir.path(), &look(true, "Niri"), Some(&pal()), Some(&wall)).unwrap();
    let jpg = image::open(dir.path().join("wallpaper.jpg")).unwrap();
    assert_eq!((jpg.width(), jpg.height()), (1920, 640));
}

#[test]
fn sync_bad_wallpaper_is_reported_and_the_rest_written() {
    let dir = tempfile::tempdir().unwrap();
    let pics = tempfile::tempdir().unwrap();
    let broken = pics.path().join("roto.jpg");
    fs::write(&broken, "no es una imagen").unwrap();
    let err =
        sync::write(dir.path(), &look(true, "Niri"), Some(&pal()), Some(&broken)).unwrap_err();
    assert!(err.starts_with("no se pudo leer el fondo "), "{err}");
    assert!(err.contains("roto.jpg"), "{err}");
    let data = json(dir.path());
    assert_eq!(data["wallpaper"], "", "{data}");
    assert_eq!(data["colors"]["pri"], pal().colors["pri"], "{data}");
}

#[test]
fn sync_unwritable_dir_errors_and_creates_nothing() {
    let parent = tempfile::tempdir().unwrap();
    let wall = image(parent.path(), "fondo.png", 10, 10);
    let missing = parent.path().join("no-existe");
    assert_eq!(
        sync::write(&missing, &look(true, "Niri"), Some(&pal()), Some(&wall)),
        Err(format!("no se puede escribir en {}", missing.display()))
    );
    assert!(!missing.exists());
    let names: Vec<_> = fs::read_dir(parent.path()).unwrap().collect();
    assert_eq!(names.len(), 1, "solo la imagen: {names:?}");

    // Una carpeta donde nadie puede crear archivos, ni root.
    let proc = Path::new("/proc/self");
    assert_eq!(
        sync::write(proc, &look(true, "Niri"), Some(&pal()), Some(&wall)),
        Err("no se puede escribir en /proc/self".to_string())
    );

    // Sin permiso de escritura (como root se puede igual: ahí no se prueba).
    let locked = parent.path().join("bloqueada");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let root = fs::write(locked.join("prueba"), "").is_ok();
    let _ = fs::remove_file(locked.join("prueba"));
    if !root {
        assert_eq!(
            sync::write(&locked, &look(true, "Niri"), Some(&pal()), Some(&wall)),
            Err(format!("no se puede escribir en {}", locked.display()))
        );
        assert_eq!(fs::read_dir(&locked).unwrap().count(), 0);
    }
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn look_rounds_decimals_and_accepts_empty_session() {
    let look: Look = serde_json::from_str(
        r#"{"same":true,"font":"Inter","redondez":99.6,"rebote":50.2,"velocidad":-3,"calma":true,"session":"","remember":false}"#,
    )
    .unwrap();
    assert_eq!(
        look,
        Look {
            same: true,
            font: "Inter".into(),
            redondez: 100,
            rebote: 50,
            velocidad: 0,
            calma: true,
            session: String::new(),
            remember: false,
            layout: String::new(),
            lang: String::new(),
        }
    );
    // Lo que falta, de fábrica.
    let empty: Look = serde_json::from_str("{}").unwrap();
    assert_eq!(empty, Look::default());
    assert_eq!(
        Look::default(),
        Look {
            same: true,
            font: "Google Sans Flex".into(),
            redondez: 100,
            rebote: 50,
            velocidad: 100,
            calma: false,
            session: String::new(),
            remember: true,
            layout: String::new(),
            lang: String::new(),
        }
    );
}

// ---------------------------------------------------------------- config.toml de greetd

#[test]
fn render_adds_changes_and_removes_initial_session() {
    let on = auto::render(STOCK, true, "ana", "Hyprland");
    assert_eq!(
        on,
        format!("{STOCK}\n[initial_session]\ncommand = \"Hyprland\"\nuser = \"ana\"\n")
    );
    let changed = auto::render(&on, true, "bea", "niri-session");
    assert_eq!(
        changed,
        format!("{STOCK}\n[initial_session]\ncommand = \"niri-session\"\nuser = \"bea\"\n")
    );
    assert_eq!(auto::render(&changed, false, "", ""), STOCK);
    // Sin `[initial_session]`, sacarla no cambia nada.
    assert_eq!(auto::render(STOCK, false, "ana", "Hyprland"), STOCK);

    // En el medio, con sus comentarios y uno de varias líneas: lo demás queda igual.
    let middle = "# Mi greetd\n[initial_session]\n# entra sola\ncommand = \"\"\"\nsway\n\"\"\"\nuser = \"ana\" # yo\n\n[default_session]\ncommand = \"smooty-greeter\"\n";
    assert_eq!(
        auto::render(middle, true, "ana", "sh -c \"x\""),
        "# Mi greetd\n[initial_session]\n# entra sola\ncommand = \"sh -c \\\"x\\\"\"\nuser = \"ana\"\n\n[default_session]\ncommand = \"smooty-greeter\"\n"
    );
    assert_eq!(
        auto::render(middle, false, "", ""),
        "# Mi greetd\n# entra sola\n\n[default_session]\ncommand = \"smooty-greeter\"\n"
    );
}

#[test]
fn auto_user_reads_it() {
    assert_eq!(auto::auto_user(STOCK), "");
    assert_eq!(auto::auto_user(""), "");
    assert_eq!(
        auto::auto_user(&format!(
            "{STOCK}\n[initial_session]\ncommand = \"Hyprland\"\nuser = \"ana\"\n"
        )),
        "ana"
    );
    assert_eq!(
        auto::auto_user("[initial_session]\nuser = 'bea' # comentario\ncommand = \"x\"\n"),
        "bea"
    );
    assert_eq!(
        auto::auto_user("[initial_session]\n# user = \"no\"\nuser=\"c\\\"d\"\n"),
        "c\"d"
    );
}

// ---------------------------------------------------------------- Entrar sin contraseña

/// Una raíz de mentira con greetd configurado, dos sesiones y su carpeta de temporales.
fn root() -> (tempfile::TempDir, Paths) {
    let root = tempfile::tempdir().unwrap();
    // Un `XDG_RUNTIME_DIR` de mentira: de quien corre los tests y 0700.
    let run = root.path().join("run");
    fs::create_dir(&run).unwrap();
    fs::set_permissions(&run, fs::Permissions::from_mode(0o700)).unwrap();
    let paths = Paths {
        runtime: Some(run),
        ..Paths::under(root.path())
    };
    fs::create_dir_all(paths.greetd.parent().unwrap()).unwrap();
    fs::write(&paths.greetd, STOCK).unwrap();
    fs::create_dir_all(&paths.sessions).unwrap();
    fs::write(
        paths.sessions.join("niri.desktop"),
        "[Desktop Entry]\nName=Niri\nComment=Un compositor\nExec=niri-session\nType=Application\n",
    )
    .unwrap();
    fs::write(
        paths.sessions.join("hyprland.desktop"),
        "[Desktop Entry]\nName=Hyprland\nName[es]=Otro nombre\nExec=Hyprland\n",
    )
    .unwrap();
    fs::write(&paths.passwd, PASSWD).unwrap();
    (root, paths)
}

type Calls = RefCell<Vec<(Vec<String>, Vec<u8>)>>;

/// Un `sudo` de mentira: anota lo que recibe y corre de verdad lo que va después de
/// `-S -k -p ""`.
fn fake_sudo(calls: &Calls) -> impl Fn(&[&str], &[u8]) -> io::Result<Vec<u8>> + '_ {
    move |args, input| {
        calls
            .borrow_mut()
            .push((args.iter().map(|s| s.to_string()).collect(), input.to_vec()));
        assert_eq!(&args[..4], ["-S", "-k", "-p", ""], "{args:?}");
        let out = Command::new(args[4]).args(&args[5..]).output()?;
        if out.status.success() {
            Ok(out.stdout)
        } else {
            Err(io::Error::other(
                String::from_utf8_lossy(&out.stderr).into_owned(),
            ))
        }
    }
}

/// Donde va el `config.toml` que copia `sudo`.
fn temp_file(paths: &Paths) -> PathBuf {
    paths
        .runtime
        .as_ref()
        .unwrap()
        .join("smooty/greetd/config.toml")
}

fn greeter_event(event: &Event) -> Value {
    let value = serde_json::to_value(event).unwrap();
    assert_eq!(value["ev"], "greeter", "{value}");
    value
}

#[test]
fn set_backs_up_once_and_installs() {
    let (_root, paths) = root();
    let calls = Calls::default();
    let sudo = fake_sudo(&calls);
    let password = Secret(PASSWORD.into());

    let event = auto::set(true, "ana", "niri", &password, &paths, &sudo, DATE);
    let event = greeter_event(&event);
    assert_eq!(event["auto_user"], "ana", "{event}");
    assert_eq!(event["msg"], "", "{event}");
    let config = paths.greetd.to_string_lossy().into_owned();
    let backup = format!("{config}.bak-{DATE}");
    let tmp = temp_file(&paths).to_string_lossy().into_owned();
    // Atómico: al lado del destino y después `mv` (un corte a mitad nunca deja un
    // `config.toml` a medias, con el que greetd no arrancaría).
    let staged = format!("{config}.smooty-new");
    let input = format!("{PASSWORD}\n").into_bytes();
    assert_eq!(
        *calls.borrow(),
        vec![
            (
                ["-S", "-k", "-p", "", "cp", "-p", &config, &backup]
                    .map(String::from)
                    .to_vec(),
                input.clone()
            ),
            (
                ["-S", "-k", "-p", "", "install", "-m644", &tmp, &staged]
                    .map(String::from)
                    .to_vec(),
                input.clone()
            ),
            (
                ["-S", "-k", "-p", "", "mv", "-f", &staged, &config]
                    .map(String::from)
                    .to_vec(),
                input.clone()
            ),
        ]
    );
    assert!(!Path::new(&staged).exists());
    assert_eq!(fs::read_to_string(&backup).unwrap(), STOCK);
    assert_eq!(
        fs::read_to_string(&paths.greetd).unwrap(),
        format!("{STOCK}\n[initial_session]\ncommand = \"niri-session\"\nuser = \"ana\"\n")
    );
    assert_eq!(mode(&paths.greetd), 0o644);
    assert!(!Path::new(&tmp).exists(), "el temporal se borra");

    // La segunda vez ya hay copia: solo `install` y `mv`.
    calls.borrow_mut().clear();
    let event = auto::set(false, "ana", "Niri", &password, &paths, &sudo, DATE);
    assert_eq!(greeter_event(&event)["auto_user"], "");
    let programs: Vec<String> = calls.borrow().iter().map(|c| c.0[4].clone()).collect();
    assert_eq!(programs, ["install", "mv"]);
    assert_eq!(fs::read_to_string(&paths.greetd).unwrap(), STOCK);
    let backups = fs::read_dir(paths.greetd.parent().unwrap())
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(".bak-")
        })
        .count();
    assert_eq!(backups, 1);

    // Si no cambia nada, no se pide nada.
    calls.borrow_mut().clear();
    let event = auto::set(false, "ana", "Niri", &password, &paths, &sudo, DATE);
    assert_eq!(greeter_event(&event)["msg"], "");
    assert!(calls.borrow().is_empty());
}

#[test]
fn set_finds_the_session_by_name_or_id() {
    let (_root, paths) = root();
    let calls = Calls::default();
    let sudo = fake_sudo(&calls);
    let password = Secret(PASSWORD.into());
    for session in ["Hyprland", "HYPRLAND", "hyprland"] {
        auto::set(true, "ana", session, &password, &paths, &sudo, DATE);
        assert_eq!(
            auto::auto_user(&fs::read_to_string(&paths.greetd).unwrap()),
            "ana"
        );
        assert!(
            fs::read_to_string(&paths.greetd)
                .unwrap()
                .contains("command = \"Hyprland\"\n"),
            "{session}"
        );
        auto::set(false, "ana", session, &password, &paths, &sudo, DATE);
    }
}

#[test]
fn set_unknown_session_fails_before_sudo() {
    let (_root, paths) = root();
    let calls = Calls::default();
    let sudo = fake_sudo(&calls);
    for (session, msg) in [
        (
            "Sesión que no existe",
            "No está instalada la sesión \"Sesión que no existe\".",
        ),
        (
            " ",
            "No se sabe con qué sesión entrar: elegí la \"Sesión predeterminada\".",
        ),
    ] {
        let event = auto::set(
            true,
            "ana",
            session,
            &Secret(PASSWORD.into()),
            &paths,
            &sudo,
            DATE,
        );
        assert_eq!(greeter_event(&event)["msg"], msg);
        assert!(calls.borrow().is_empty());
        assert_eq!(fs::read_to_string(&paths.greetd).unwrap(), STOCK);
    }
}

#[test]
fn set_rejects_accounts_that_are_not_people() {
    let (_root, paths) = root();
    let calls = Calls::default();
    let sudo = fake_sudo(&calls);
    for user in [
        "root", "greeter", "sinshell", "nobody", "nadie", "", "ana:x",
    ] {
        let event = auto::set(
            true,
            user,
            "Niri",
            &Secret(PASSWORD.into()),
            &paths,
            &sudo,
            DATE,
        );
        assert_eq!(
            greeter_event(&event)["msg"],
            format!("\"{user}\" no es una cuenta de persona de este equipo."),
        );
    }
    assert!(calls.borrow().is_empty());
    assert_eq!(fs::read_to_string(&paths.greetd).unwrap(), STOCK);
    // Para apagarlo no importa la cuenta.
    fs::write(
        &paths.greetd,
        format!("{STOCK}\n[initial_session]\ncommand = \"x\"\nuser = \"root\"\n"),
    )
    .unwrap();
    let event = auto::set(
        false,
        "root",
        "",
        &Secret(PASSWORD.into()),
        &paths,
        &sudo,
        DATE,
    );
    assert_eq!(greeter_event(&event)["msg"], "");
    assert_eq!(fs::read_to_string(&paths.greetd).unwrap(), STOCK);
}

#[test]
fn set_refuses_unsafe_temp_dir() {
    let (root, mut paths) = root();
    let refused =
        "No se pudo cambiar la configuración de greetd: la carpeta temporal no es segura.";
    let set = |paths: &Paths| {
        let event = auto::set(
            true,
            "ana",
            "Niri",
            &Secret(PASSWORD.into()),
            paths,
            &no_sudo,
            DATE,
        );
        greeter_event(&event)["msg"].clone()
    };
    // Un `XDG_RUNTIME_DIR` que otros pueden tocar (como `/tmp`): ni se llama a sudo.
    let run = paths.runtime.clone().unwrap();
    fs::set_permissions(&run, fs::Permissions::from_mode(0o1777)).unwrap();
    assert_eq!(set(&paths), refused);
    assert!(!run.join("smooty").exists());

    // Ni un enlace a una carpeta segura.
    fs::set_permissions(&run, fs::Permissions::from_mode(0o700)).unwrap();
    let link = root.path().join("enlace");
    std::os::unix::fs::symlink(&run, &link).unwrap();
    paths.runtime = Some(link);
    assert_eq!(set(&paths), refused);

    // Ni sin `XDG_RUNTIME_DIR`.
    paths.runtime = None;
    assert_eq!(set(&paths), refused);
    assert_eq!(fs::read_to_string(&paths.greetd).unwrap(), STOCK);
}

#[test]
fn set_wrong_password_message() {
    let (_root, paths) = root();
    let called = RefCell::new(0);
    let sudo = |_: &[&str], _: &[u8]| -> io::Result<Vec<u8>> {
        *called.borrow_mut() += 1;
        Err(io::Error::other(
            "Sorry, try again.\nsudo: 1 incorrect password attempt",
        ))
    };
    let event = auto::set(
        true,
        "ana",
        "Niri",
        &Secret("mala".into()),
        &paths,
        &sudo,
        DATE,
    );
    let event = greeter_event(&event);
    assert_eq!(event["msg"], "La contraseña no es correcta.", "{event}");
    assert_eq!(event["auto_user"], "");
    assert_eq!(*called.borrow(), 1, "después de la copia fallida no sigue");
    assert_eq!(fs::read_to_string(&paths.greetd).unwrap(), STOCK);
    assert!(!temp_file(&paths).exists());
}

#[test]
fn set_failed_move_keeps_the_config_and_cleans_up() {
    let (_root, paths) = root();
    let calls = Calls::default();
    let real = fake_sudo(&calls);
    // Un `sudo` que no puede hacer el `mv`: `config.toml` queda entero y el de al lado no.
    let sudo = |args: &[&str], input: &[u8]| -> io::Result<Vec<u8>> {
        if args[4] == "mv" {
            return Err(io::Error::other("mv: no se puede mover"));
        }
        real(args, input)
    };
    let event = auto::set(
        true,
        "ana",
        "Niri",
        &Secret(PASSWORD.into()),
        &paths,
        &sudo,
        DATE,
    );
    let event = greeter_event(&event);
    assert!(
        event["msg"]
            .as_str()
            .unwrap()
            .starts_with("No se pudo cambiar la configuración de greetd"),
        "{event}"
    );
    assert_eq!(fs::read_to_string(&paths.greetd).unwrap(), STOCK);
    let staged = format!("{}.smooty-new", paths.greetd.display());
    assert!(!Path::new(&staged).exists());
    assert_eq!(calls.borrow().last().unwrap().0[4..], ["rm", "-f", &staged]);
}

#[test]
fn password_never_in_events_or_errors() {
    let (_root, paths) = root();
    // Un `sudo` que devuelve como error todo lo que recibió.
    let echo = |args: &[&str], input: &[u8]| -> io::Result<Vec<u8>> {
        Err(io::Error::other(format!(
            "{} {}",
            args.join(" "),
            String::from_utf8_lossy(input)
        )))
    };
    let password = Secret(PASSWORD.into());
    let event = auto::set(true, "ana", "Niri", &password, &paths, &echo, DATE);
    let text = serde_json::to_string(&event).unwrap();
    assert!(!text.contains(PASSWORD), "{text}");
    assert!(!format!("{event:?}").contains(PASSWORD));
    let msg = greeter_event(&event)["msg"].as_str().unwrap().to_string();
    assert!(
        msg.starts_with("No se pudo cambiar la configuración de greetd: "),
        "{msg}"
    );

    // El pedido tampoco la muestra.
    let request = GreeterMsg::Auto {
        on: true,
        user: "ana".into(),
        session: "Niri".into(),
        password: password.clone(),
    };
    assert!(!format!("{request:?}").contains(PASSWORD));

    // Ni lo que emite el trabajador.
    let events = run_worker(&paths, None, &echo, vec![request]);
    assert_eq!(events.len(), 1, "{events:?}");
    for event in events {
        assert!(!event.contains(PASSWORD), "{event}");
    }
}

// ---------------------------------------------------------------- estado y trabajador

#[test]
fn status_reads_installed_writable_and_sessions() {
    let (_root, paths) = root();
    for (file, name) in [
        ("plasma.desktop", "Plasma (Wayland)"),
        ("sway.desktop", "Sway"),
        ("mango.desktop", "MangoWC"),
        ("aaa.desktop", "Aaa"),
    ] {
        fs::write(
            paths.sessions.join(file),
            format!("[Desktop Entry]\nName={name}\nExec=x\n"),
        )
        .unwrap();
    }
    fs::write(
        paths.sessions.join("oculta.desktop"),
        "[Desktop Entry]\nName=Oculta\nExec=x\nHidden=true\n",
    )
    .unwrap();
    fs::write(paths.sessions.join("notas.txt"), "Name=No").unwrap();

    let event = greeter_event(&greeter::status(&paths));
    assert_eq!(event["installed"], false, "sin shell.qml: {event}");
    assert_eq!(event["writable"], false, "sin carpeta de datos: {event}");
    assert_eq!(event["auto_user"], "");
    assert_eq!(
        event["sessions"],
        serde_json::json!([
            "Hyprland",
            "Niri",
            "MangoWC",
            "Sway",
            "Aaa",
            "Plasma (Wayland)"
        ])
    );

    let qml = paths.share.join("shell/greeter.qml");
    fs::create_dir_all(qml.parent().unwrap()).unwrap();
    fs::write(&qml, "").unwrap();
    fs::create_dir_all(&paths.data).unwrap();
    fs::write(
        &paths.greetd,
        format!("{STOCK}\n[initial_session]\ncommand = \"niri-session\"\nuser = \"ana\"\n"),
    )
    .unwrap();
    let event = greeter_event(&greeter::status(&paths));
    assert_eq!(event["installed"], true, "{event}");
    assert_eq!(event["writable"], true, "{event}");
    assert_eq!(event["auto_user"], "ana");
    assert_eq!(
        fs::read_dir(&paths.data).unwrap().count(),
        0,
        "mirar no deja nada"
    );

    // Con otro greeter en greetd, no está instalada.
    fs::write(&paths.greetd, STOCK.replace("smooty-greeter", "tuigreet")).unwrap();
    assert_eq!(greeter_event(&greeter::status(&paths))["installed"], false);
}

/// Corre el trabajador con `msgs` hasta que termina y devuelve lo que emitió, en JSON.
fn run_worker(
    paths: &Paths,
    current: Option<Kind>,
    sudo: Sudo,
    msgs: Vec<GreeterMsg>,
) -> Vec<String> {
    let (tx, rx) = mpsc::channel();
    for msg in msgs {
        tx.send(msg).unwrap();
    }
    drop(tx);
    let events = Mutex::new(Vec::new());
    greeter::run_with(paths, Duration::from_millis(20), current, sudo, rx, &|e| {
        events
            .lock()
            .unwrap()
            .push(serde_json::to_string(&e).unwrap())
    });
    events.into_inner().unwrap()
}

fn no_sudo(_: &[&str], _: &[u8]) -> io::Result<Vec<u8>> {
    panic!("no se tenía que llamar a sudo")
}

/// Lo que emitió un trabajador en su hilo, con el momento en que llegó cada evento.
type Seen = Arc<Mutex<Vec<(Instant, Event)>>>;

/// El trabajador en un hilo, con `wait` de espera y sin `sudo`.
fn spawn_worker(
    paths: &Paths,
    wait: Duration,
) -> (mpsc::Sender<GreeterMsg>, Seen, thread::JoinHandle<()>) {
    let (tx, rx) = mpsc::channel();
    let seen = Seen::default();
    let worker = {
        let (paths, seen) = (paths.clone(), seen.clone());
        thread::spawn(move || {
            greeter::run_with(&paths, wait, None, &no_sudo, rx, &|e| {
                seen.lock().unwrap().push((Instant::now(), e))
            })
        })
    };
    (tx, seen, worker)
}

/// Espera (como mucho 10 s) a que haya `n` eventos y comprueba que no haya más.
fn wait_events(seen: &Seen, n: usize) {
    let limit = Instant::now() + Duration::from_secs(10);
    while seen.lock().unwrap().len() < n && Instant::now() < limit {
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(seen.lock().unwrap().len(), n);
}

#[test]
fn worker_debounces_sync() {
    let (_root, paths) = root();
    fs::create_dir_all(&paths.data).unwrap();
    let wait = Duration::from_millis(300);
    let (tx, seen, worker) = spawn_worker(&paths, wait);
    // Una paleta sola no escribe nada: falta el aspecto.
    tx.send(GreeterMsg::Palette {
        pal: pal(),
        path: None,
    })
    .unwrap();
    thread::sleep(wait * 2);
    assert!(seen.lock().unwrap().is_empty());
    assert_eq!(fs::read_dir(&paths.data).unwrap().count(), 0);

    // Tres seguidos (ya en el canal cuando el trabajador los lee): una escritura, con
    // el último, y no antes de la espera.
    for font in ["Uno", "Dos", "Tres"] {
        tx.send(GreeterMsg::Sync(Look {
            font: font.into(),
            ..look(true, "Niri")
        }))
        .unwrap();
    }
    let sent = Instant::now();
    wait_events(&seen, 1);
    assert!(seen.lock().unwrap()[0].0 >= sent + wait);
    thread::sleep(wait * 2);
    assert_eq!(seen.lock().unwrap().len(), 1, "una escritura");
    let data = json(&paths.data);
    assert_eq!(data["font"], "Tres");
    assert_eq!(data["colors"]["pri"], pal().colors["pri"]);
    let event = greeter_event(&seen.lock().unwrap()[0].1);
    assert_eq!(event["writable"], true);

    // Lo que queda pendiente se escribe al cerrarse el canal.
    tx.send(GreeterMsg::Sync(look(false, "Niri"))).unwrap();
    drop(tx);
    worker.join().unwrap();
    assert_eq!(seen.lock().unwrap().len(), 2);
    assert_eq!(json(&paths.data)["colors"], Value::Null);
}

#[test]
fn worker_passes_the_wallpaper_only_when_it_changes() {
    let (root, paths) = root();
    fs::create_dir_all(&paths.data).unwrap();
    let wall = image(root.path(), "fondo.png", 30, 10);
    let palette = |path: &Path| GreeterMsg::Palette {
        pal: pal(),
        path: Some(path.to_string_lossy().into_owned()),
    };
    let (tx, seen, worker) = spawn_worker(&paths, Duration::from_millis(50));
    let jpg = paths.data.join("wallpaper.jpg");

    tx.send(GreeterMsg::Sync(look(true, "Niri"))).unwrap();
    tx.send(palette(&wall)).unwrap();
    wait_events(&seen, 1);
    assert_eq!(image::open(&jpg).unwrap().width(), 30);

    // La misma imagen otra vez (y una paleta sin imagen): no se vuelve a escribir.
    fs::write(&jpg, "marca").unwrap();
    tx.send(palette(&wall)).unwrap();
    wait_events(&seen, 2);
    tx.send(GreeterMsg::Palette {
        pal: pal(),
        path: None,
    })
    .unwrap();
    wait_events(&seen, 3);
    assert_eq!(fs::read_to_string(&jpg).unwrap(), "marca");
    assert_eq!(json(&paths.data)["wallpaper"], "wallpaper.jpg");

    // Otra imagen sí.
    let other = image(root.path(), "otro.png", 20, 10);
    tx.send(palette(&other)).unwrap();
    wait_events(&seen, 4);
    assert_eq!(image::open(&jpg).unwrap().width(), 20);

    // Sin `same` se borra; al volver, la misma imagen se escribe de nuevo.
    tx.send(GreeterMsg::Sync(look(false, "Niri"))).unwrap();
    wait_events(&seen, 5);
    assert!(!jpg.exists());
    tx.send(GreeterMsg::Sync(look(true, "Niri"))).unwrap();
    wait_events(&seen, 6);
    assert_eq!(image::open(&jpg).unwrap().width(), 20);
    drop(tx);
    worker.join().unwrap();
    assert_eq!(seen.lock().unwrap().len(), 6);
}

#[test]
fn worker_without_data_dir_writes_nothing() {
    let (_root, paths) = root();
    let events = run_worker(
        &paths,
        None,
        &no_sudo,
        vec![GreeterMsg::Sync(look(true, "Niri"))],
    );
    assert!(events.is_empty(), "{events:?}");
    assert!(!paths.data.exists());
}

/// Un `sudo` de mentira que corre lo que va después de las opciones y anota qué.
fn running_sudo(calls: &Mutex<Vec<String>>) -> impl Fn(&[&str], &[u8]) -> io::Result<Vec<u8>> + '_ {
    move |args, _| {
        calls.lock().unwrap().push(args[4].to_string());
        let out = Command::new(args[4]).args(&args[5..]).output()?;
        assert!(out.status.success());
        Ok(out.stdout)
    }
}

fn auto_msg(session: &str) -> GreeterMsg {
    GreeterMsg::Auto {
        on: true,
        user: "ana".into(),
        session: session.into(),
        password: Secret(PASSWORD.into()),
    }
}

#[test]
fn worker_answers_auto() {
    let (_root, paths) = root();
    let calls = Mutex::new(Vec::new());
    let sudo = running_sudo(&calls);
    let events = run_worker(&paths, None, &sudo, vec![auto_msg("Niri")]);
    assert_eq!(events.len(), 1, "{events:?}");
    let event: Value = serde_json::from_str(&events[0]).unwrap();
    assert_eq!(event["auto_user"], "ana", "{event}");
    assert_eq!(*calls.lock().unwrap(), ["cp", "install", "mv"]);
}

#[test]
fn worker_empty_session_is_the_running_compositor() {
    let (_root, paths) = root();
    let calls = Mutex::new(Vec::new());
    let sudo = running_sudo(&calls);
    let events = run_worker(&paths, Some(Kind::Niri), &sudo, vec![auto_msg("")]);
    let event: Value = serde_json::from_str(&events[0]).unwrap();
    assert_eq!(event["msg"], "", "{event}");
    assert!(
        fs::read_to_string(&paths.greetd)
            .unwrap()
            .ends_with("[initial_session]\ncommand = \"niri-session\"\nuser = \"ana\"\n")
    );

    // Sin compositor conocido, el aviso claro y nada de `sudo`.
    let (_root, paths) = root();
    let events = run_worker(&paths, None, &no_sudo, vec![auto_msg("")]);
    let event: Value = serde_json::from_str(&events[0]).unwrap();
    assert_eq!(
        event["msg"],
        "No se sabe con qué sesión entrar: elegí la \"Sesión predeterminada\".",
    );
}
