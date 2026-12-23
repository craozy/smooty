//! Pruebas de la grabación a través de `serve`, con un `wf-recorder` de mentira.

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

use common::Serve;
use serde_json::{Value, json};
use smooty_core::compositor::Env;

/// Un `wf-recorder` de mentira que, con `INT`, escribe `listo` en el archivo. Lo escribe
/// un subproceso para que ningún `fork` herede el archivo abierto ("Text file busy").
fn fake_recorder(dir: &Path) {
    let body = "while [ $# -gt 0 ]; do [ \"$1\" = -f ] && f=$2; shift; done\n\
                trap 'echo listo > \"$f\"; exit 0' INT\n\
                i=0; while [ $i -lt 600 ]; do sleep 0.05; i=$((i+1)); done";
    let status = Command::new("sh")
        .args([
            "-c",
            "printf '#!/bin/sh\\n%s\\n' \"$1\" > \"$0\" && chmod +x \"$0\"",
        ])
        .arg(dir.join("wf-recorder"))
        .arg(body)
        .status()
        .unwrap();
    assert!(status.success());
}

/// Carpeta temporal con el grabador de mentira en el `PATH` y como carpeta de ejecución.
fn setup() -> (tempfile::TempDir, Env) {
    let dir = tempfile::tempdir().unwrap();
    fake_recorder(dir.path());
    let root = dir.path().to_str().unwrap().to_string();
    let env = Env::from([
        ("PATH".to_string(), root.clone()),
        ("XDG_RUNTIME_DIR".to_string(), root),
    ]);
    (dir, env)
}

fn start(serve: &mut Serve, path: &Path) -> Value {
    let cmd = json!({"cmd": "rec", "on": true, "output": "DP-1", "path": path});
    serve.send(&cmd.to_string());
    serve.until("rec").0
}

#[test]
fn start_and_stop_through_serve() {
    let (dir, env) = setup();
    let file = dir.path().join("v/a.mp4");
    let mut serve = Serve::start(env);

    let on = start(&mut serve, &file);
    assert_eq!(
        on,
        json!({"ev": "rec", "on": true, "path": file, "tool": "wf-recorder"})
    );

    serve.send(r#"{"cmd":"rec","on":false}"#);
    let off = serve.until("rec").0;
    assert_eq!(
        off,
        json!({"ev": "rec", "on": false, "path": file, "tool": "wf-recorder"})
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "listo\n");

    // Parar sin estar grabando contesta que no se graba.
    serve.send(r#"{"cmd":"rec","on":false}"#);
    assert_eq!(
        serve.until("rec").0,
        json!({"ev": "rec", "on": false, "path": "", "tool": ""})
    );
    serve.close();
}

#[test]
fn eof_finalizes_recording() {
    let (dir, env) = setup();
    let file = dir.path().join("v/a.mp4");
    let mut serve = Serve::start(env);
    assert_eq!(start(&mut serve, &file)["on"], true);

    let rest = serve.close();
    assert_eq!(fs::read_to_string(&file).unwrap(), "listo\n");
    assert!(rest.iter().any(|l| l.contains(r#""on":false"#)), "{rest:?}");
}

#[test]
fn start_without_tools_reports_and_turns_off() {
    let mut serve = Serve::start(Env::new());
    serve.send(r#"{"cmd":"rec","on":true,"output":"","path":"/no/importa.mp4"}"#);
    let (error, _) = serve.until("error");
    assert_eq!(error["source"], "rec");
    assert_eq!(
        error["msg"],
        "no está instalado wf-recorder ni gpu-screen-recorder"
    );
    assert_eq!(
        serve.until("rec").0,
        json!({"ev": "rec", "on": false, "path": "", "tool": ""})
    );
    serve.close();
}
