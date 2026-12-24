//! Los subcomandos de `smooty-core` que usan el instalador y la pantalla de inicio.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn smooty(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_smooty-core"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn greetd_config_rewrites_default_session_from_stdin() {
    let out = smooty(
        &[
            "greetd-config",
            "--command",
            "smooty-greeter",
            "--user",
            "greeter",
        ],
        "[terminal]\nvt = 2\n\n[default_session]\ncommand = \"tuigreet\"\nuser = \"greeter\"\n\n[initial_session]\ncommand = \"niri-session\"\nuser = \"ana\"\n",
    );
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(
        text(&out.stdout),
        "[terminal]\nvt = 2\n\n[default_session]\ncommand = \"smooty-greeter\"\nuser = \"greeter\"\n\n[initial_session]\ncommand = \"niri-session\"\nuser = \"ana\"\n"
    );
}

#[test]
fn bad_arguments_print_usage() {
    for args in [
        &["greetd-config", "--command", "x"][..],
        &["greeter-config", "kde"],
        &["greeter-config", "niri", "--layout"],
        &["greeter-sync"],
        &["setup", "--no"],
    ] {
        let out = smooty(args, "");
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        let usage = text(&out.stderr);
        for name in ["setup", "greeter-config", "greeter-sync", "greetd-config"] {
            assert!(usage.contains(name), "{args:?}: {usage}");
        }
    }
}

#[test]
fn greeter_config_accepts_session_names() {
    let out = smooty(
        &[
            "greeter-config",
            "MangoWC",
            "--layout",
            "latam",
            "--qml",
            "/x/shell.qml",
        ],
        "",
    );
    assert!(out.status.success(), "{}", text(&out.stderr));
}

#[test]
fn greeter_sync_reads_the_wallpaper() {
    let dir = tempfile::tempdir().unwrap();
    let missing = smooty(
        &[
            "greeter-sync",
            "--wallpaper",
            "/no/existe.jpg",
            "--dir",
            dir.path().to_str().unwrap(),
        ],
        "",
    );
    assert_eq!(missing.status.code(), Some(1));
    assert!(text(&missing.stderr).contains("/no/existe.jpg"));

    let salar = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../shell/assets/fondos/salar.jpg");
    let out = smooty(
        &[
            "greeter-sync",
            "--wallpaper",
            salar.to_str().unwrap(),
            "--dir",
            dir.path().to_str().unwrap(),
            "--session",
            "Niri",
        ],
        "",
    );
    assert!(out.status.success(), "{}", text(&out.stderr));
}

#[test]
fn setup_needs_home() {
    let out = Command::new(env!("CARGO_BIN_EXE_smooty-core"))
        .arg("setup")
        .env_remove("HOME")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stderr), "falta HOME\n");

    let home = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_smooty-core"))
        .args(["setup", "--yes"])
        .env("HOME", home.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out.stderr));
}

/// `zen-system` con solo `HOME`, `PATH` y `XDG_RUNTIME_DIR` de mentira (vacíos).
fn zen_system(args: &[&str], dir: &std::path::Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_smooty-core"))
        .arg("zen-system")
        .args(args)
        .env_clear()
        .env("HOME", dir.join("home"))
        .env("PATH", dir.join("bin"))
        .env("XDG_RUNTIME_DIR", dir)
        .output()
        .unwrap()
}

#[test]
fn zen_system_takes_no_arguments() {
    let dir = tempfile::tempdir().unwrap();
    let out = zen_system(&["--de-mas"], dir.path());
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("zen-system"));
    assert!(!dir.path().join("smooty").exists());
}

/// Sin Zen instalado, el instalador no tiene nada que copiar.
#[test]
fn zen_system_without_zen_prints_nothing() {
    // En un equipo con Zen en una de las carpetas conocidas sí habría algo.
    let known = [
        "/opt/zen-browser-bin",
        "/usr/lib/zen-browser",
        "/opt/zen-browser",
    ];
    if known.iter().any(|dir| PathBuf::from(dir).exists()) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let out = zen_system(&[], dir.path());
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), "");
    assert!(!dir.path().join("smooty").exists());
}
