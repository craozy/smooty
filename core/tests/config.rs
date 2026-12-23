//! La configuración del compositor a través de `serve`, contra un Sway de mentira, y el
//! subcomando `config` para revisarla.

mod common;

use std::io::Write;
use std::process::{Command, Stdio};

use common::{Serve, fake_sway, sway_commands};
use smooty_core::compositor::Env;
use smooty_core::config::binds;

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
