//! La configuración del compositor a través de `serve`, contra un Sway de mentira, y el
//! subcomando `config` para revisarla.

mod common;

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use common::{Serve, fake_sway, sway_commands};
use smooty_core::compositor::{Env, Kind};
use smooty_core::config::{self, Apps, Borders, Ctx, Gen, OutputCfg, binds, hyprland_lua, write};

/// El Sway de mentira con `HOME` en una carpeta temporal.
fn sway_with_home() -> (tempfile::TempDir, tempfile::TempDir, Env, common::SwayLog) {
    let (dir, mut env, log) = fake_sway(&[]);
    let home = tempfile::tempdir().unwrap();
    env.insert("HOME".into(), home.path().to_string_lossy().into_owned());
    (dir, home, env, log)
}

#[test]
fn write_config_through_serve() {
    let (_dir, home, env, log) = sway_with_home();
    let mut serve = Serve::start(env);
    serve.send(r#"{"cmd":"write_config","settings":{}}"#);
    let (event, _) = serve.until("compositor_config");
    let path = home.path().join(".config/sway/config");
    assert_eq!(event["state"], "escrito", "{event}");
    assert_eq!(event["path"], path.to_string_lossy().as_ref());
    assert_eq!(event["backup"], "");
    let written = std::fs::read_to_string(&path).unwrap();
    assert!(written.starts_with("# Generado por Smooty."), "{written}");
    assert_eq!(
        std::fs::read_to_string(home.path().join(".config/sway/personal.conf")).unwrap(),
        "# Lo tuyo va acá. Smooty no toca este archivo.\n"
    );
    // Al arrancar, el trabajador sale de una captura que pudo quedar de antes.
    assert_eq!(sway_commands(&log), ["mode default", "reload"]);
    serve.close();
}

#[test]
fn write_config_asks_before_replacing_what_is_yours() {
    let (_dir, home, env, log) = sway_with_home();
    let path = home.path().join(".config/sway/config");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "bindsym Mod4+Return exec foot\n").unwrap();

    let mut serve = Serve::start(env);
    serve.send(r#"{"cmd":"write_config","settings":{}}"#);
    let (event, _) = serve.until("compositor_config");
    assert_eq!(event["state"], "preguntar", "{event}");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "bindsym Mod4+Return exec foot\n"
    );

    serve.send(r#"{"cmd":"write_config","settings":{},"force":true}"#);
    let (event, _) = serve.until("compositor_config");
    assert_eq!(event["state"], "escrito", "{event}");
    let backup = event["backup"].as_str().unwrap();
    assert!(
        backup.starts_with(&format!("{}.bak-", path.display())),
        "{backup}"
    );
    assert_eq!(
        std::fs::read_to_string(backup).unwrap(),
        "bindsym Mod4+Return exec foot\n"
    );
    assert_eq!(sway_commands(&log), ["mode default", "reload"]);
    serve.close();
}

#[test]
fn binds_event_at_start() {
    let (_dir, _home, env, _log) = sway_with_home();
    let serve = Serve::start(env);
    let (event, _) = serve.until("binds");
    assert_eq!(
        event["actions"].as_array().unwrap().len(),
        binds::ACTIONS.len()
    );
    serve.close();
}

#[test]
fn capture_resets_on_eof() {
    let (_dir, _home, env, log) = sway_with_home();
    let mut serve = Serve::start(env);
    serve.send(r#"{"cmd":"capture_binds","on":true}"#);
    // Al cerrarse la entrada, `serve` espera al trabajador, que sale de la captura.
    serve.close();
    assert_eq!(
        sway_commands(&log),
        ["mode default", "mode smooty-captura", "mode default"]
    );
}

/// Corre `smooty-core` con `HOME` en `home` y `input` por la entrada.
fn smooty(args: &[&str], home: &std::path::Path, input: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_smooty-core"))
        .args(args)
        .env("HOME", home)
        .env_remove("SWAYSOCK")
        .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
        .env_remove("NIRI_SOCKET")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Con argumentos inválidos sale sin leer la entrada: la tubería puede estar cerrada.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
}

#[test]
fn config_subcommand_prints_without_writing() {
    let home = tempfile::tempdir().unwrap();
    let out = smooty(&["config", "sway"], home.path(), r#"{"keyboard":"latam"}"#);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout.starts_with("# Generado por Smooty. No lo edites"),
        "{stdout}"
    );
    // Solo imprime: no escribe nada en la carpeta de la persona.
    assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 0);

    let bad = smooty(&["config", "kde"], home.path(), "{}");
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("config <compositor>"));

    let invalid = smooty(&["config", "niri"], home.path(), "no es json");
    assert_eq!(invalid.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("ajustes inválidos"));
}

// ---------------------------------------------------------------- Hyprland en Lua

#[test]
fn lua_for_057_and_conf_for_056() {
    assert!(write::hyprland_lua("0.57.2"));
    assert!(write::hyprland_lua("v0.57.0"));
    assert!(write::hyprland_lua(
        "Hyprland 0.58.1 built from branch main"
    ));
    assert!(!write::hyprland_lua("0.56.2"));
    assert!(!write::hyprland_lua("v0.53.1"));
    // Sin una versión legible no se puede saber: Lua, que es lo actual.
    assert!(write::hyprland_lua(""));
    assert!(write::hyprland_lua("git"));
}

#[test]
fn main_path_lua() {
    let home = Path::new("/h");
    assert_eq!(
        write::main_path(Kind::Hyprland, true, home),
        PathBuf::from("/h/.config/hypr/hyprland.lua")
    );
    assert_eq!(
        write::main_path(Kind::Hyprland, false, home),
        PathBuf::from("/h/.config/hypr/hyprland.conf")
    );
    assert_eq!(
        write::personal_path(Kind::Hyprland, true, home, true),
        PathBuf::from("/h/.config/hypr/personal.lua")
    );
    assert_eq!(
        write::factory_paths(Kind::Hyprland, true),
        &["/usr/share/hypr/hyprland.lua"]
    );
    // Lua es solo cosa de Hyprland.
    assert_eq!(
        write::main_path(Kind::Sway, true, home),
        PathBuf::from("/h/.config/sway/config")
    );
    assert_eq!(
        write::personal_path(Kind::Niri, true, home, true),
        PathBuf::from("/h/.config/niri/personal.kdl")
    );
}

/// Lo que se sabe de un Hyprland 0.57 con la carpeta personal en `home`.
fn lua_ctx(home: &Path) -> Ctx {
    Ctx {
        version: "0.57.2".into(),
        include: true,
        personal: write::personal_path(Kind::Hyprland, true, home, true),
        layout: "latam".into(),
        new_rules: true,
        lua: true,
        ..Ctx::default()
    }
}

#[test]
fn personal_lua_included() {
    let home = tempfile::tempdir().unwrap();
    let ctx = lua_ctx(home.path());
    let text = config::generate(Kind::Hyprland, &Gen::default(), &ctx, &[]);
    assert!(
        text.starts_with("-- Generado por Smooty. No lo edites: se pisa al cambiar algo en Ajustes. Lo tuyo va en el archivo personal.\n"),
        "{text}"
    );
    let personal = home.path().join(".config/hypr/personal.lua");
    assert!(
        text.ends_with(&format!("\nrequire(\"{}\")\n", personal.display())),
        "{text}"
    );

    let outcome = write::apply(
        Kind::Hyprland,
        home.path(),
        &text,
        false,
        "2026-12-23",
        &[],
        &ctx,
    )
    .unwrap();
    let main = home.path().join(".config/hypr/hyprland.lua");
    assert_eq!(outcome.state, "escrito");
    assert_eq!(outcome.path, main);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), text);
    assert_eq!(
        std::fs::read_to_string(&personal).unwrap(),
        "-- Lo tuyo va acá. Smooty no toca este archivo.\n"
    );
    // Ya es de Smooty: se reescribe sin preguntar ni copiar.
    std::fs::write(&personal, "mio").unwrap();
    let again = write::apply(
        Kind::Hyprland,
        home.path(),
        &text,
        false,
        "2026-12-23",
        &[],
        &ctx,
    )
    .unwrap();
    assert_eq!((again.state, again.backup), ("escrito", None));
    assert_eq!(std::fs::read_to_string(&personal).unwrap(), "mio");
    // El `hyprland.conf` de antes no se toca: Hyprland 0.57 ya no lo lee.
    assert!(!home.path().join(".config/hypr/hyprland.conf").exists());
}

#[test]
fn lua_with_conf_hyprland_is_not_supported() {
    // Hyprland anterior a la 0.57 lee `hyprland.lua` si está: Smooty no lo pisa.
    let home = tempfile::tempdir().unwrap();
    let lua = home.path().join(".config/hypr/hyprland.lua");
    std::fs::create_dir_all(lua.parent().unwrap()).unwrap();
    std::fs::write(&lua, "-- mío").unwrap();
    let ctx = Ctx {
        lua: false,
        ..lua_ctx(home.path())
    };
    let outcome = write::apply(
        Kind::Hyprland,
        home.path(),
        "# nuevo",
        true,
        "2026-12-23",
        &[],
        &ctx,
    )
    .unwrap();
    assert_eq!(outcome.state, "no_soportado");
    assert_eq!(std::fs::read_to_string(&lua).unwrap(), "-- mío");
    assert!(!home.path().join(".config/hypr/hyprland.conf").exists());
}

fn apps() -> Apps {
    Apps {
        terminal: "kitty".into(),
        browser: "zen-browser".into(),
        files: "folio".into(),
    }
}

/// Cada parte está, y después de la anterior.
fn assert_in_order(text: &str, parts: &[&str]) {
    let mut from = 0;
    for part in parts {
        let at = text[from..]
            .find(part)
            .unwrap_or_else(|| panic!("falta o está fuera de orden: {part}\n{text}"));
        from += at + part.len();
    }
}

#[test]
fn lua_body_has_start_monitors_keyboard_borders_blur_binds() {
    let mut settings = Gen {
        blur: true,
        borders: Some(Borders {
            active: "#aabbcc".into(),
            inactive: "#112233".into(),
            text: "#445566".into(),
        }),
        apps: apps(),
        ..Gen::default()
    };
    settings.outputs.insert(
        "DP-1".into(),
        OutputCfg {
            width: 2560,
            height: 1440,
            hz: 144.0,
            scale: 1.5,
            transform: 90,
            vrr: "juego".into(),
        },
    );
    let ctx = Ctx {
        personal: "/home/ana/.config/hypr/personal.lua".into(),
        ..lua_ctx(Path::new("/home/ana"))
    };
    let (lines, errors) = binds::lua_lines(&settings.binds, &settings.apps);
    assert_eq!(errors, Vec::<String>::new());
    let text = hyprland_lua::body(&settings, &ctx, &lines);
    assert_in_order(
        &text,
        &[
            "hl.on(\"hyprland.start\", function()\n    hl.exec_cmd(\"qs -c smooty\")\nend)\n",
            "\nhl.monitor({ output = \"DP-1\", mode = \"2560x1440@144\", position = \"auto\", scale = 1.5, transform = 1, vrr = 2 })\n",
            "hl.monitor({ output = \"\", mode = \"preferred\", position = \"auto\", scale = 1 })\n",
            "\nhl.config({\n    input = {\n        kb_layout = \"latam\",\n    },\n})\n",
            "\n-- Base de Smooty para Hyprland en Lua",
            "hl.bind(\"SUPER + mouse:273\", hl.dsp.window.resize(), { mouse = true })\n",
            "\nhl.config({\n    general = {\n        col = {\n            active_border = \"rgb(aabbcc)\",\n            inactive_border = \"rgb(112233)\",\n        },\n    },\n})\n",
            "\nhl.layer_rule({ name = \"smooty-barra\", match = { namespace = \"smooty-barra\" }, blur = true, ignore_alpha = 0.2 })\n",
            "\nhl.bind(\"SUPER + space\", hl.dsp.exec_cmd(\"qs -c smooty ipc call panel toggle run\"))\n",
            "hl.bind(\"SUPER + SHIFT + E\", hl.dsp.exit())\n",
            "\nhl.define_submap(\"smooty-captura\", function()\n    hl.bind(\"XF86Launch9\", hl.dsp.submap(\"reset\"))\nend)\n",
            "\nrequire(\"/home/ana/.config/hypr/personal.lua\")\n",
        ],
    );
    assert!(text.ends_with("require(\"/home/ana/.config/hypr/personal.lua\")\n"));

    // Sin desenfoque ni bordes no hay regla ni colores; con dos distribuciones, Alt + Mayús.
    settings.blur = false;
    settings.borders = None;
    let ctx = Ctx {
        layout: "us,es".into(),
        ..ctx
    };
    let text = hyprland_lua::body(&settings, &ctx, &[]);
    assert!(!text.contains("hl.layer_rule"), "{text}");
    assert!(!text.contains("rgb("), "{text}");
    assert!(
        text.contains(
            "        kb_layout = \"us,es\",\n        kb_options = \"grp:alt_shift_toggle\",\n"
        ),
        "{text}"
    );
}

#[test]
fn lua_binds_no_duplicates() {
    let (lines, errors) = binds::lua_lines(&BTreeMap::new(), &apps());
    assert_eq!(errors, Vec::<String>::new());
    // 24 filas sueltas, más Super + F1 de la chuleta, Alt + Mayús + Tab y soltar cada Alt; 2
    // de 4 flechas y 2 de 9 espacios.
    assert_eq!(lines.len(), 24 + 4 + 2 * 4 + 2 * 9);
    for line in [
        "hl.bind(\"SUPER + Return\", hl.dsp.exec_cmd(\"kitty\"))",
        "hl.bind(\"SUPER + A\", hl.dsp.exec_cmd(\"qs -c smooty ipc call panel toggle ai\"))",
        "hl.bind(\"SUPER + H\", hl.dsp.exec_cmd(\"qs -c smooty ipc call dictate toggle\"))",
        "hl.bind(\"SUPER + comma\", hl.dsp.exec_cmd(\"qs -c smooty ipc call settings toggle\"))",
        "hl.bind(\"SHIFT + Print\", hl.dsp.exec_cmd(\"qs -c smooty ipc call shot screen\"))",
        "hl.bind(\"SUPER + Q\", hl.dsp.window.close())",
        "hl.bind(\"SUPER + F\", hl.dsp.window.fullscreen())",
        "hl.bind(\"SUPER + SHIFT + space\", hl.dsp.window.float({ action = \"toggle\" }))",
        "hl.bind(\"SUPER + Left\", hl.dsp.focus({ direction = \"left\" }))",
        "hl.bind(\"SUPER + Down\", hl.dsp.focus({ direction = \"down\" }))",
        "hl.bind(\"SUPER + SHIFT + Right\", hl.dsp.window.move({ direction = \"right\" }))",
        "hl.bind(\"SUPER + 3\", hl.dsp.focus({ workspace = 3 }))",
        "hl.bind(\"SUPER + SHIFT + 3\", hl.dsp.window.move({ workspace = 3 }))",
        "hl.bind(\"ALT + Tab\", hl.dsp.exec_cmd(\"qs -c smooty ipc call alttab next\"))",
        "hl.bind(\"SUPER + period\", hl.dsp.exec_cmd(\"qs -c smooty ipc call emojis toggle\"))",
        "hl.bind(\"SUPER + slash\", hl.dsp.exec_cmd(\"qs -c smooty ipc call atajos toggle\"))",
        "hl.bind(\"SUPER + F1\", hl.dsp.exec_cmd(\"qs -c smooty ipc call atajos toggle\"))",
        "hl.bind(\"SUPER + G\", hl.dsp.exec_cmd(\"qs -c smooty ipc call juego toggle\"))",
    ] {
        assert!(
            lines.iter().any(|l| l == line),
            "falta {line:?} en {lines:#?}"
        );
    }

    // Una combinación repetida queda una sola vez: la primera fila de la tabla gana.
    let mut overrides = BTreeMap::new();
    overrides.insert("run".to_string(), "Super + Q".to_string());
    let (lines, errors) = binds::lua_lines(&overrides, &apps());
    assert_eq!(
        errors,
        ["Cerrar la ventana: la combinación ya la usa Launcher"]
    );
    let keys: Vec<&str> = lines.iter().map(|l| l.split('"').nth(1).unwrap()).collect();
    let mut unique = keys.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), keys.len(), "{lines:#?}");
    assert!(
        lines.contains(
            &"hl.bind(\"SUPER + Q\", hl.dsp.exec_cmd(\"qs -c smooty ipc call panel toggle run\"))"
                .to_string()
        )
    );

    // Lo que escribe la persona queda dentro de la cadena de Lua.
    let mut odd = apps();
    odd.terminal = r#"sh -c "echo \"hola\"""#.into();
    let (lines, _) = binds::lua_lines(&BTreeMap::new(), &odd);
    assert!(
        lines.contains(
            &r#"hl.bind("SUPER + Return", hl.dsp.exec_cmd("sh -c \"echo \\\"hola\\\"\""))"#
                .to_string()
        ),
        "{lines:#?}"
    );
}

/// Un Hyprland de mentira en `<dir>/hypr/sig/.socket.sock` que dice ser `version`,
/// anota cada pedido y contesta `ok` (a `j/version`, la versión).
fn fake_hyprland(version: &str) -> (tempfile::TempDir, Env, Arc<Mutex<Vec<String>>>) {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("hypr/sig");
    std::fs::create_dir_all(&socket).unwrap();
    let listener = UnixListener::bind(socket.join(".socket.sock")).unwrap();
    let log = Arc::new(Mutex::new(Vec::new()));
    let requests = log.clone();
    let version = serde_json::json!({ "version": version }).to_string();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut buf = [0; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..n]).into_owned();
            let reply = if request == "j/version" {
                version.as_str()
            } else {
                "ok"
            };
            requests.lock().unwrap().push(request);
            let _ = stream.write_all(reply.as_bytes());
        }
    });
    let env = Env::from([
        ("HYPRLAND_INSTANCE_SIGNATURE".to_string(), "sig".to_string()),
        (
            "XDG_RUNTIME_DIR".to_string(),
            dir.path().to_string_lossy().into_owned(),
        ),
    ]);
    (dir, env, log)
}

/// Los pedidos que cambian algo (sin las consultas `j/…`).
fn hyprland_commands(log: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
    log.lock()
        .unwrap()
        .iter()
        .filter(|r| !r.starts_with("j/"))
        .cloned()
        .collect()
}

#[test]
fn write_config_hyprland_057_in_lua() {
    let (_dir, mut env, log) = fake_hyprland("0.57.2");
    let home = tempfile::tempdir().unwrap();
    env.insert("HOME".into(), home.path().to_string_lossy().into_owned());
    let mut serve = Serve::start(env);
    serve.send(r#"{"cmd":"write_config","settings":{"keyboard":"latam"}}"#);
    let (event, _) = serve.until("compositor_config");
    let main = home.path().join(".config/hypr/hyprland.lua");
    assert_eq!(event["state"], "escrito", "{event}");
    assert_eq!(event["path"], main.to_string_lossy().as_ref());
    let written = std::fs::read_to_string(&main).unwrap();
    assert!(written.starts_with("-- Generado por Smooty."), "{written}");
    assert!(
        written.contains("        kb_layout = \"latam\",\n"),
        "{written}"
    );
    assert!(
        home.path().join(".config/hypr/personal.lua").exists(),
        "falta el personal"
    );
    assert!(!home.path().join(".config/hypr/hyprland.conf").exists());
    serve.send(r#"{"cmd":"capture_binds","on":true}"#);
    serve.close();
    assert_eq!(
        hyprland_commands(&log),
        [
            r#"dispatch hl.dsp.submap("reset")"#,
            "reload",
            r#"dispatch hl.dsp.submap("smooty-captura")"#,
            r#"dispatch hl.dsp.submap("reset")"#,
        ]
    );
}

#[test]
fn write_config_hyprland_056_keeps_hyprlang() {
    let (_dir, mut env, log) = fake_hyprland("0.56.2");
    let home = tempfile::tempdir().unwrap();
    env.insert("HOME".into(), home.path().to_string_lossy().into_owned());
    let mut serve = Serve::start(env);
    serve.send(r#"{"cmd":"write_config","settings":{}}"#);
    let (event, _) = serve.until("compositor_config");
    assert_eq!(event["state"], "escrito", "{event}");
    let main = home.path().join(".config/hypr/hyprland.conf");
    assert!(
        std::fs::read_to_string(&main)
            .unwrap()
            .starts_with("# Generado por Smooty.")
    );
    assert!(!home.path().join(".config/hypr/hyprland.lua").exists());
    serve.send(r#"{"cmd":"capture_binds","on":true}"#);
    serve.close();
    assert_eq!(
        hyprland_commands(&log),
        [
            "dispatch submap reset",
            "reload",
            "dispatch submap smooty-captura",
            "dispatch submap reset",
        ]
    );
}
