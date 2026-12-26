//! El portapapeles dentro de `serve`, con `cliphist`, `wl-copy` y `wl-paste` de mentira.

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use common::Serve;
use smooty_core::compositor::Env;
use smooty_core::sys::pidfile;

const PNG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/clip/punto.png");

/// Escribe un script ejecutable desde un subproceso, para que ningún `fork` de otro
/// test herede el archivo abierto ("Text file busy").
fn script(path: &Path, body: &str) {
    let status = Command::new("sh")
        .args([
            "-c",
            "printf '#!/bin/sh\\n%s\\n' \"$1\" > \"$0\" && chmod +x \"$0\"",
        ])
        .arg(path)
        .arg(body)
        .status()
        .unwrap();
    assert!(status.success());
}

/// Carpeta con los programas de mentira y el entorno que los usa.
fn fake_session() -> (tempfile::TempDir, Env) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = root.join("bin");
    for sub in ["bin", "home", "run", "cache/cliphist"] {
        fs::create_dir_all(root.join(sub)).unwrap();
    }
    fs::write(root.join("cache/cliphist/db"), "").unwrap();
    common::no_ai(&bin, true);
    script(
        &bin.join("cliphist"),
        &format!(
            "case \"$1\" in\n\
             list) printf '2\\thola\\n1\\t[[ binary data 1 KiB png 2x2 ]]\\n' ;;\n\
             decode) read -r id rest; if [ \"$id\" = 1 ]; then cat '{PNG}'; else printf hola; fi ;;\n\
             esac"
        ),
    );
    script(
        &bin.join("wl-copy"),
        &format!(
            "cat > '{0}.tmp' && mv '{0}.tmp' '{0}'",
            root.join("copiado").display()
        ),
    );
    script(
        &bin.join("wl-paste"),
        &format!(
            "echo \"$@\" > '{}'\nexec sleep 30",
            root.join("argumentos").display()
        ),
    );
    let var = |name: &str, value: String| (name.to_string(), value);
    let under = |sub: &str| root.join(sub).to_string_lossy().into_owned();
    let env = Env::from([
        var("PATH", format!("{}:/usr/bin:/bin", bin.display())),
        var("HOME", under("home")),
        var("XDG_RUNTIME_DIR", under("run")),
        var("XDG_CACHE_HOME", under("cache")),
    ]);
    (dir, env)
}

/// Espera a que `check` dé algo, como mucho `limit`.
fn wait_for<T>(limit: Duration, mut check: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + limit;
    loop {
        if let Some(found) = check() {
            return found;
        }
        assert!(Instant::now() < end, "no pasó a tiempo");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn watch_lists_then_thumbs() {
    let (_dir, env) = fake_session();
    let mut serve = Serve::start(env);
    serve.send(r#"{"cmd":"watch","source":"clip"}"#);
    let (first, _) = serve.until("clip");
    assert_eq!(first["available"], true, "{first}");
    assert_eq!(first["items"].as_array().unwrap().len(), 2, "{first}");
    let (second, _) = serve.until("clip");
    let image = second["items"][1]["image"].as_str().unwrap();
    assert!(!image.is_empty(), "{second}");
    assert!(Path::new(image).exists(), "{second}");
    serve.close();
}

#[test]
fn copy_reaches_wl_copy() {
    let (dir, env) = fake_session();
    let mut serve = Serve::start(env);
    serve.send(r#"{"cmd":"clip_copy","id":"2","pinned":false}"#);
    let copied = wait_for(Duration::from_secs(5), || {
        fs::read_to_string(dir.path().join("copiado")).ok()
    });
    assert_eq!(copied, "hola");
    serve.close();
}

#[test]
fn watcher_runs_and_dies_with_serve() {
    let (dir, env) = fake_session();
    let serve = Serve::start(env);
    let pid = wait_for(Duration::from_secs(5), || {
        fs::read_to_string(dir.path().join("run/smooty/clip.pid"))
            .ok()?
            .trim()
            .parse::<u32>()
            .ok()
    });
    let args = wait_for(Duration::from_secs(5), || {
        fs::read_to_string(dir.path().join("argumentos"))
            .ok()
            .filter(|a| a.ends_with('\n'))
    });
    assert_eq!(args.trim(), "--watch cliphist store");
    assert!(pidfile::alive(pid));
    serve.close();
    wait_for(Duration::from_secs(3), || {
        (!pidfile::alive(pid)).then_some(())
    });
    assert!(!dir.path().join("run/smooty/clip.pid").exists());
}

#[test]
fn a_change_while_watched_is_sent_again() {
    let (dir, env) = fake_session();
    let mut serve = Serve::start(env);
    serve.send(r#"{"cmd":"watch","source":"clip"}"#);
    serve.until("clip");
    serve.until("clip");
    let pins = dir.path().join("home/.config/smooty/pinned");
    fs::create_dir_all(&pins).unwrap();
    fs::write(pins.join("x.txt"), "fijo").unwrap();
    let (event, _) = serve.until("clip");
    assert_eq!(event["pins"][0]["text"], "fijo", "{event}");
    serve.close();
}

#[test]
fn watcher_is_relaunched_after_a_pause() {
    let (dir, env) = fake_session();
    let log = dir.path().join("arranques");
    script(
        &dir.path().join("bin/wl-paste"),
        &format!("echo uno >> '{}'", log.display()),
    );
    let serve = Serve::start(env);
    let launches = |n: usize| {
        wait_for(Duration::from_secs(8), || {
            let text = fs::read_to_string(&log).unwrap_or_default();
            (text.lines().count() >= n).then(Instant::now)
        })
    };
    let first = launches(1);
    let second = launches(2);
    assert!(second - first >= Duration::from_millis(900));
    serve.close();
}
