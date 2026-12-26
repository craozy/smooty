//! Pruebas del bucle `serve` contra un Niri de mentira.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use common::{Serve, WAIT, fake_sway};
use serde_json::Value;
use smooty_core::compositor::Env;

const EVENTS: &str = include_str!("fixtures/niri/events.jsonl");

/// Niri de mentira: contesta `Ok` a cada pedido y, a `EventStream`, le manda los
/// eventos de la fixture y entrega la conexión por el canal.
fn fake_niri() -> (tempfile::TempDir, Env, Receiver<UnixStream>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("niri.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = String::new();
            BufReader::new(&stream).read_line(&mut request).unwrap();
            stream.write_all(b"{\"Ok\":\"Handled\"}\n").unwrap();
            if request.trim() == "\"EventStream\"" {
                stream.write_all(EVENTS.as_bytes()).unwrap();
                if tx.send(stream).is_err() {
                    return;
                }
            }
        }
    });
    let env = Env::from([(
        "NIRI_SOCKET".to_string(),
        path.to_string_lossy().into_owned(),
    )]);
    (dir, env, rx)
}

/// Hyprland de mentira en `<runtime>/hypr/prueba/`: `.socket.sock` contesta las consultas
/// con las fixtures y cada conexión a `.socket2.sock` se entrega por el canal.
fn fake_hyprland() -> (tempfile::TempDir, Env, Receiver<UnixStream>) {
    let dir = tempfile::tempdir().unwrap();
    let sockets = dir.path().join("hypr/prueba");
    std::fs::create_dir_all(&sockets).unwrap();

    let queries = UnixListener::bind(sockets.join(".socket.sock")).unwrap();
    thread::spawn(move || {
        for stream in queries.incoming() {
            let mut stream = stream.unwrap();
            let mut buf = [0; 256];
            let n = stream.read(&mut buf).unwrap();
            let reply = match &buf[..n] {
                b"j/monitors" => include_str!("fixtures/hyprland/monitors.json"),
                b"j/workspaces" => include_str!("fixtures/hyprland/workspaces.json"),
                b"j/activewindow" => include_str!("fixtures/hyprland/activewindow.json"),
                _ => "unknown request",
            };
            let _ = stream.write_all(reply.as_bytes());
        }
    });

    let events = UnixListener::bind(sockets.join(".socket2.sock")).unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for stream in events.incoming() {
            if tx.send(stream.unwrap()).is_err() {
                return;
            }
        }
    });

    let env = Env::from([
        (
            "HYPRLAND_INSTANCE_SIGNATURE".to_string(),
            "prueba".to_string(),
        ),
        (
            "XDG_RUNTIME_DIR".to_string(),
            dir.path().to_string_lossy().into_owned(),
        ),
    ]);
    (dir, env, rx)
}

/// Cuántos espacios muestra el monitor `name`.
fn count_on(event: &Value, name: &str) -> usize {
    event["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["output"] == name)
        .map_or(0, |o| o["workspaces"].as_array().unwrap().len())
}

fn outputs(event: &Value) -> Vec<&str> {
    event["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["output"].as_str().unwrap())
        .collect()
}

fn salar() -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../shell/assets/fondos/salar.jpg")
        .to_string_lossy()
        .into_owned()
}

fn assert_palette(event: &Value) {
    assert_eq!(event["ev"], "palette", "{event}");
    let seeds = event["seeds"].as_array().unwrap().len();
    assert!((1..=4).contains(&seeds), "{event}");
    let colors = event["colors"].as_object().unwrap();
    assert_eq!(colors.len(), 12, "{event}");
    for color in colors.values() {
        let color = color.as_str().unwrap();
        let hex = color.strip_prefix('#').unwrap_or("");
        assert!(
            hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()),
            "{color}"
        );
    }
}

#[test]
fn serve_emits_compositor_and_workspaces() {
    let (_dir, env, _conns) = fake_niri();
    let serve = Serve::start(env);
    assert_eq!(
        serve.next(),
        serde_json::json!({"ev":"compositor","name":"niri"})
    );
    let (workspaces, _) = serve.until("workspaces");
    assert!(outputs(&workspaces).contains(&"DP-1"), "{workspaces}");
    serve.close();
}

#[test]
fn serve_reconnects_when_socket_closes() {
    let (_dir, env, conns) = fake_niri();
    let serve = Serve::start(env);
    let first = conns.recv_timeout(WAIT).unwrap();
    serve.until("workspaces");

    drop(first);
    let (error, _) = serve.until("error");
    assert!(
        error["msg"]
            .as_str()
            .is_some_and(|m| m.starts_with("se perdió la conexión con niri")),
        "{error}"
    );
    let start = Instant::now();
    let _second = conns
        .recv_timeout(Duration::from_secs(3))
        .expect("serve no volvió a conectarse en 3 s");
    assert!(start.elapsed() < Duration::from_secs(3));
    let (workspaces, _) = serve.until("workspaces");
    assert!(outputs(&workspaces).contains(&"DP-1"), "{workspaces}");
    serve.close();
}

#[test]
fn serve_reports_missing_socket_once() {
    let dir = tempfile::tempdir().unwrap();
    let env = Env::from([(
        "NIRI_SOCKET".to_string(),
        dir.path()
            .join("no-existe.sock")
            .to_string_lossy()
            .into_owned(),
    )]);
    let serve = Serve::start(env);
    let (error, _) = serve.until("error");
    let msg = error["msg"].as_str().unwrap();
    assert!(msg.starts_with("no se pudo conectar con niri"), "{error}");
    // Sigue reintentando cada segundo, pero sin repetir el aviso.
    let more = serve.idle(Duration::from_millis(2500));
    assert!(more.is_none(), "llegó otra línea: {more:?}");
    serve.close();
}

#[test]
fn niri_ignores_workspace_count() {
    let (_dir, env, conns) = fake_niri();
    let mut serve = Serve::start(env);
    let _first = conns.recv_timeout(WAIT).unwrap();
    serve.until("workspaces");
    serve.send(r#"{"cmd":"workspace_count","n":7}"#);
    assert!(
        conns.recv_timeout(Duration::from_millis(500)).is_err(),
        "con Niri no tiene que abrir otra conexión"
    );
    serve.close();
}

#[test]
fn workspace_count_reconnects_and_reemits() {
    let (_dir, env, conns) = fake_hyprland();
    let mut serve = Serve::start(env);
    assert_eq!(serve.next()["name"], "hyprland");
    let _first = conns.recv_timeout(WAIT).unwrap();
    let (workspaces, _) = serve.until("workspaces");
    // 1 a 5 más los ocupados 6 y 7.
    assert_eq!(count_on(&workspaces, "DP-1"), 7, "{workspaces}");

    // El mismo número que ya tenía (5) no abre otra conexión.
    serve.send(r#"{"cmd":"workspace_count","n":5}"#);
    assert!(conns.recv_timeout(Duration::from_millis(500)).is_err());

    serve.send(r#"{"cmd":"workspace_count","n":9}"#);
    let _second = conns.recv_timeout(WAIT).expect("no abrió otra conexión");
    let (workspaces, _) = serve.until("workspaces");
    assert_eq!(count_on(&workspaces, "DP-1"), 9, "{workspaces}");
    serve.close();
}

#[test]
fn stale_watch_ends_on_its_next_event() {
    let (_dir, env, conns) = fake_hyprland();
    let mut serve = Serve::start(env);
    let mut first = conns.recv_timeout(WAIT).unwrap();
    serve.until("workspaces");
    serve.send(r#"{"cmd":"workspace_count","n":9}"#);
    let _second = conns.recv_timeout(WAIT).expect("no abrió otra conexión");
    // La conexión nueva manda los espacios y después la ventana.
    serve.until("workspaces");
    serve.until("window");

    // Con el próximo evento, la conexión vieja se cierra sola y sin avisar nada.
    first.write_all(b"workspacev2>>1,1\n").unwrap();
    first.set_read_timeout(Some(WAIT)).unwrap();
    let mut buf = [0; 1];
    let read = first.read(&mut buf);
    assert!(
        matches!(read, Ok(0)),
        "la conexión vieja sigue abierta: {read:?}"
    );
    let more = serve.idle(Duration::from_millis(500));
    assert!(more.is_none(), "llegó otra línea: {more:?}");
    serve.close();
}

#[test]
fn serve_unknown_compositor() {
    let serve = Serve::start(Env::new());
    assert_eq!(
        serve.next(),
        serde_json::json!({"ev":"compositor","name":"unknown"})
    );
    assert!(serve.close().is_empty());
}

#[test]
fn focus_error_is_reported() {
    let (_dir, env, _conns) = fake_niri();
    let mut serve = Serve::start(env);
    serve.until("workspaces");
    serve.send(r#"{"cmd":"focus_workspace","id":"no-es-un-número"}"#);
    let (error, _) = serve.until("error");
    assert!(
        error["msg"].as_str().is_some_and(|m| !m.is_empty()),
        "{error}"
    );
    serve.close();
}

#[test]
fn windows_and_window_commands() {
    let (_dir, env, _conns) = fake_niri();
    let mut serve = Serve::start(env);
    // La lista sale del flujo de Niri (vacía hasta que llegan las ventanas), con el uso
    // puesto por el núcleo.
    let windows = loop {
        let (windows, _) = serve.until("windows");
        if windows["list"].as_array().is_some_and(|l| !l.is_empty()) {
            break windows;
        }
    };
    let focused: Vec<_> = windows["list"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["focused"] == true)
        .collect();
    assert_eq!(focused.len(), 1, "{windows}");
    assert!(focused[0]["used"].as_u64().unwrap() > 0, "{windows}");
    // Un id que no es de Niri no llega al socket: vuelve un error del compositor.
    serve.send(r#"{"cmd":"focus_window","id":"x; rm"}"#);
    let (error, _) = serve.until("error");
    assert_eq!(error["source"], "compositor", "{error}");
    assert!(
        error["msg"]
            .as_str()
            .is_some_and(|m| m.starts_with("no se pudo enfocar la ventana: ")),
        "{error}"
    );
    serve.send(r#"{"cmd":"close_window","id":""}"#);
    let (error, _) = serve.until("error");
    assert!(
        error["msg"]
            .as_str()
            .is_some_and(|m| m.starts_with("no se pudo cerrar la ventana: ")),
        "{error}"
    );
    serve.close();
}

#[test]
fn window_commands_without_compositor() {
    let mut serve = Serve::start(Env::new());
    serve.next();
    serve.send(r#"{"cmd":"close_window","id":"7"}"#);
    let error = serve.next();
    assert_eq!(
        error,
        serde_json::json!({"ev":"error","source":"compositor",
            "msg":"no se pudo cerrar la ventana: compositor desconocido"})
    );
    serve.close();
}

#[test]
fn invalid_command_is_reported_and_ignored() {
    let mut serve = Serve::start(Env::new());
    serve.next();
    serve.send("esto no es json");
    assert_eq!(serve.next()["ev"], "error");
    serve.send(r#"{"cmd":"palette","path":null,"hue":302,"chroma":0.14,"seed":0,"style":"vibrante","dark":true}"#);
    assert_palette(&serve.next());
    serve.close();
}

#[test]
fn watch_unknown_source_reports_error() {
    let mut serve = Serve::start(Env::new());
    serve.next();
    serve.send(r#"{"cmd":"watch","source":"nada"}"#);
    let error = serve.next();
    assert_eq!(error["ev"], "error", "{error}");
    assert!(error["msg"].as_str().unwrap().contains("nada"), "{error}");
    serve.close();
}

#[test]
fn palette_command() {
    let mut serve = Serve::start(Env::new());
    serve.next();
    let cmd = serde_json::json!({
        "cmd": "palette", "path": salar(), "hue": 0, "chroma": 0,
        "seed": 0, "style": "vibrante", "dark": true,
    });
    serve.send(&cmd.to_string());
    // Decodificar la imagen en debug puede tardar varios segundos con la máquina cargada.
    assert_palette(&serve.next_within(Duration::from_secs(60)));
    serve.close();
}

#[test]
fn focus_does_not_wait_for_a_palette() {
    let mut serve = Serve::start(Env::new());
    serve.next();
    let cmd = serde_json::json!({
        "cmd": "palette", "path": salar(), "hue": 0, "chroma": 0,
        "seed": 0, "style": "vibrante", "dark": true,
    });
    serve.send(&cmd.to_string());
    serve.send(r#"{"cmd":"focus_workspace","id":"1"}"#);
    // La imagen tarda en decodificarse: el cambio de espacio contesta antes.
    let first = serve.next_within(Duration::from_secs(60));
    assert_eq!(first["ev"], "error", "{first}");
    assert!(
        first["msg"]
            .as_str()
            .unwrap()
            .contains("compositor desconocido"),
        "{first}"
    );
    assert_palette(&serve.next_within(Duration::from_secs(60)));
    serve.close();
}

#[test]
fn palettes_answer_in_order() {
    let mut serve = Serve::start(Env::new());
    serve.next();
    let cmd = serde_json::json!({
        "cmd": "palette", "path": salar(), "hue": 0, "chroma": 0,
        "seed": 0, "style": "vibrante", "dark": true,
    });
    serve.send(&cmd.to_string());
    serve.send(r#"{"cmd":"palette","path":null,"hue":302,"chroma":0.14,"seed":0,"style":"vibrante","dark":true}"#);
    let image = serve.next_within(Duration::from_secs(60));
    assert_palette(&image);
    assert_ne!(
        image["seeds"],
        serde_json::json!([[302.0, 0.14]]),
        "{image}"
    );
    let theme = serve.next_within(Duration::from_secs(60));
    assert_eq!(
        theme["seeds"],
        serde_json::json!([[302.0, 0.14]]),
        "{theme}"
    );
    serve.close();
}

#[test]
fn palette_unreadable_image() {
    let mut serve = Serve::start(Env::new());
    serve.next();
    serve.send(r#"{"cmd":"palette","path":"/no/existe/fondo.jpg","hue":0,"chroma":0,"seed":0,"style":"vibrante","dark":true}"#);
    let error = serve.next();
    assert_eq!(error["ev"], "error", "{error}");
    assert!(
        error["msg"]
            .as_str()
            .unwrap()
            .contains("/no/existe/fondo.jpg"),
        "{error}"
    );
    serve.send(r#"{"cmd":"palette","path":null,"hue":302,"chroma":0.14,"seed":0,"style":"vibrante","dark":true}"#);
    assert_palette(&serve.next());
    serve.close();
}

#[test]
fn watch_sys_emits_and_unwatch_stops() {
    let mut serve = Serve::start(Env::new());
    serve.next();
    serve.send(r#"{"cmd":"watch","source":"sys"}"#);
    let (sys, _) = serve.until("sys");
    assert!(sys["cpu"].as_u64().is_some_and(|cpu| cpu <= 100), "{sys}");

    serve.send(r#"{"cmd":"unwatch","source":"sys"}"#);
    // Margen para una lectura que ya estaba en camino.
    let margin = Instant::now() + Duration::from_millis(2500);
    while let Some(left) = margin.checked_duration_since(Instant::now()) {
        let _ = serve.lines.recv_timeout(left);
    }
    let quiet = Instant::now() + Duration::from_secs(3);
    while let Some(left) = quiet.checked_duration_since(Instant::now()) {
        if let Ok(line) = serve.lines.recv_timeout(left) {
            let event: Value = serde_json::from_str(&line).unwrap();
            assert_ne!(event["ev"], "sys", "siguió llegando el uso: {event}");
        }
    }
    serve.close();
}

#[test]
fn night_without_tools_reports_error() {
    let empty = tempfile::tempdir().unwrap();
    let env = Env::from([(
        "PATH".to_string(),
        empty.path().to_string_lossy().into_owned(),
    )]);
    let mut serve = Serve::start(env);
    serve.next();
    serve.send(r#"{"cmd":"night","on":true,"warm":60}"#);
    let error = serve.next();
    assert_eq!(error["ev"], "error", "{error}");
    assert_eq!(error["source"], "night", "{error}");
    assert!(
        error["msg"].as_str().unwrap().contains("wlsunset"),
        "{error}"
    );
    // Después del error la luz cálida queda apagada, y la shell vuelve el ajuste.
    assert_eq!(
        serve.next(),
        serde_json::json!({"ev":"night","on":false,"tool":""})
    );
    serve.close();
}

#[test]
fn watch_clip_is_not_a_feed() {
    let mut serve = Serve::start(Env::new());
    assert_eq!(serve.next()["ev"], "compositor");
    serve.send(r#"{"cmd":"watch","source":"clip"}"#);
    serve.send("esto no es json");
    // El primer error es el de la línea inválida: `clip` no pasó por las fuentes, que
    // habrían contestado "no conozco la fuente clip". Antes puede llegar el historial
    // que contesta su trabajador.
    let (error, before) = serve.until("error");
    assert!(before.iter().all(|e| e["ev"] == "clip"), "{before:?}");
    assert!(
        error["msg"].as_str().unwrap().contains("pedido inválido"),
        "{error}"
    );
    // Un pedido inválido no es de ninguna fuente.
    assert!(error.get("source").is_none(), "{error}");
    serve.close();
}

/// Crea un script ejecutable que se queda vivo 30 s; su proceso se llama `name`. Lo
/// escribe un subproceso, para que ningún `fork` de otro test herede el archivo
/// abierto ("Text file busy").
fn impostor(dir: &std::path::Path, name: &str) -> std::process::Child {
    let path = dir.join(name);
    let status = std::process::Command::new("sh")
        .args([
            "-c",
            "printf '#!/bin/sh\\nfor i in $(seq 30); do sleep 1; done\\n' > \"$0\" && chmod +x \"$0\"",
        ])
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success());
    std::process::Command::new(path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap()
}

#[test]
fn stale_nmcli_monitor_is_reaped_at_start() {
    let dir = tempfile::tempdir().unwrap();
    let mut old = impostor(dir.path(), "nmcli");
    let file = dir.path().join("smooty/net.pid");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, old.id().to_string()).unwrap();
    let env = Env::from([(
        "XDG_RUNTIME_DIR".to_string(),
        dir.path().to_string_lossy().into_owned(),
    )]);
    let serve = Serve::start(env);
    serve.next();
    let limit = Instant::now() + WAIT;
    while old.try_wait().unwrap().is_none() {
        assert!(Instant::now() < limit, "el nmcli viejo sigue vivo");
        thread::sleep(Duration::from_millis(20));
    }
    assert!(!file.exists());
    serve.close();
}

#[test]
fn caps_is_emitted_at_start() {
    let serve = Serve::start(Env::new());
    assert_eq!(serve.next()["ev"], "compositor");
    let (caps, _) = serve.until("caps");
    for key in ["os", "zen", "chooser"] {
        assert!(caps[key].is_string(), "{caps}");
    }
    for key in ["matugen", "rnnoise", "nvim"] {
        assert!(caps[key].is_boolean(), "{caps}");
    }
    assert!(caps["others"].is_array(), "{caps}");
    serve.close();
}

#[test]
fn greeter_status_is_emitted_at_start() {
    let root = tempfile::tempdir().unwrap();
    let env = Env::from([(
        "SMOOTY_ROOT".to_string(),
        root.path().to_string_lossy().into_owned(),
    )]);
    let serve = Serve::start(env);
    let (greeter, _) = serve.until("greeter");
    // Nada instalado en la raíz de mentira.
    assert_eq!(greeter["installed"], false, "{greeter}");
    assert_eq!(greeter["writable"], false, "{greeter}");
    assert!(greeter["sessions"].is_array(), "{greeter}");
    serve.close();
}

#[test]
fn display_starts_empty_without_asking() {
    let serve = Serve::start(Env::new());
    assert_eq!(
        serve.until("display").0,
        serde_json::json!({"ev":"display","outputs":[],"pending":"","confirmed":[]})
    );
    serve.close();
}

#[test]
fn stage_four_commands_parse_in_serve() {
    // Todo lo que podría escribir algo cae en carpetas temporales.
    let home = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let dir = |d: &tempfile::TempDir| d.path().to_string_lossy().into_owned();
    let env = Env::from([
        ("HOME".to_string(), dir(&home)),
        ("XDG_RUNTIME_DIR".to_string(), dir(&home)),
        ("SMOOTY_ROOT".to_string(), dir(&root)),
        ("PATH".to_string(), dir(&root)),
    ]);
    let walls = home.path().join("Fondos").to_string_lossy().into_owned();
    let commands = [
        serde_json::json!({"cmd":"write_config","settings":{"binds":{"run":"Super + Espacio"},"apps":{"terminal":"kitty"},"outputs":{"DP-1":{"width":1920,"height":1080,"hz":60.0,"scale":1.0,"transform":0,"vrr":"no"}},"keyboard":"latam","blur":true,"borders":{"active":"#aabbcc","inactive":"#112233","text":"#ffffff"}},"force":false}),
        serde_json::json!({"cmd":"capture_binds","on":false}),
        serde_json::json!({"cmd":"switch_layout"}),
        serde_json::json!({"cmd":"display_query"}),
        serde_json::json!({"cmd":"set_display","output":"DP-1","mode":{"width":1920,"height":1080,"hz":60.0,"scale":1.0,"transform":0,"vrr":"no"}}),
        serde_json::json!({"cmd":"confirm_display"}),
        serde_json::json!({"cmd":"revert_display"}),
        serde_json::json!({"cmd":"screen_power","on":true}),
        serde_json::json!({"cmd":"themes","apps":["kitty"],"custom":[{"input":"/no/existe.tpl","output":"~/salida.txt"}]}),
        serde_json::json!({"cmd":"theme_link","id":"kitty"}),
        serde_json::json!({"cmd":"zen_install","password":"x"}),
        serde_json::json!({"cmd":"nvim_install","force":false}),
        serde_json::json!({"cmd":"sleep_ready"}),
        serde_json::json!({"cmd":"ruido","on":false}),
        serde_json::json!({"cmd":"wallpaper_dir","path":walls}),
        serde_json::json!({"cmd":"watch","source":"wallpapers"}),
        serde_json::json!({"cmd":"unwatch","source":"wallpapers"}),
        serde_json::json!({"cmd":"greeter_sync","look":{"same":true,"font":"Google Sans Flex","redondez":100,"rebote":50,"velocidad":100,"calma":false,"session":"Niri","remember":true}}),
        serde_json::json!({"cmd":"greeter_auto","on":true,"user":"ana","session":"Sesión que no existe","password":"x"}),
        serde_json::json!({"cmd":"palette","path":null,"hue":302,"chroma":0.14,"seed":0,"style":"vibrante","dark":true,"engine":"smooty"}),
        serde_json::json!({"cmd":"night","on":false,"warm":60,"city":"Tucumán"}),
    ];
    let mut serve = Serve::start(env);
    for command in &commands {
        serve.send(&command.to_string());
    }
    serve.send(r#"{"cmd":"no_existe"}"#);
    // El primer pedido inválido tiene que ser el último, el único que no existe.
    loop {
        let (error, _) = serve.until("error");
        let msg = error["msg"].as_str().unwrap();
        if msg.contains("pedido inválido") {
            assert!(msg.contains("no_existe"), "{error}");
            break;
        }
    }
    serve.close();
}

/// Actualizaciones y velocidad de punta a punta, con programas de mentira bajo la raíz:
/// al arrancar revisa (nunca se revisó), `upd_check` vuelve a revisar, «Actualizar todo»
/// sin sudo lo dice con el mismo `id`, y `net_watch` manda la velocidad hasta que se apaga.
#[test]
fn updates_and_net_speed_in_serve() {
    let home = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let dir = |d: &tempfile::TempDir| d.path().to_string_lossy().into_owned();
    // La copia de las bases va en una carpeta privada de `XDG_RUNTIME_DIR`.
    std::fs::set_permissions(home.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let bin = root.path().join("usr/bin");
    std::fs::create_dir_all(&bin).unwrap();
    common::write_program(
        &bin.join("checkupdates"),
        "#!/bin/sh\necho 'linux 6.18.1.arch1-1 -> 6.18.2.arch1-1'\n",
    );
    common::write_program(
        &bin.join("pacman"),
        "#!/bin/sh\ncase \"$*\" in *-Si*) printf 'Repository : core\\nName : linux\\nDownload Size : 1.00 MiB\\n';; esac\n",
    );
    let env = Env::from([
        ("HOME".to_string(), dir(&home)),
        ("XDG_RUNTIME_DIR".to_string(), dir(&home)),
        ("SMOOTY_ROOT".to_string(), dir(&root)),
        ("PATH".to_string(), "/usr/bin:/bin".to_string()),
    ]);
    let mut serve = Serve::start(env);
    let (first, _) = serve.until("upd_list");
    assert_eq!(first["checking"], true, "{first}");
    assert_eq!(first["checked"], 0, "{first}");
    let (done, _) = serve.until("upd_list");
    assert_eq!(done["checking"], false, "{done}");
    assert_eq!(done["error"], "", "{done}");
    assert_eq!(
        done["repo"],
        serde_json::json!([{"name":"linux","old":"6.18.1.arch1-1","new":"6.18.2.arch1-1","repo":"core"}])
    );
    assert_eq!(done["download"], 1_048_576);
    assert!(done["next"].as_u64().unwrap() > done["checked"].as_u64().unwrap());

    serve.send(r#"{"cmd":"upd_check"}"#);
    assert_eq!(serve.until("upd_list").0["checking"], true);
    assert_eq!(serve.until("upd_list").0["checking"], false);

    serve.send(r#"{"cmd":"upd_run","id":12,"password":"clave"}"#);
    let (state, _) = serve.until("pkg_state");
    assert_eq!(
        (
            state["id"].as_u64(),
            state["state"].as_str(),
            state["error"].as_str()
        ),
        (
            Some(12),
            Some("error"),
            Some("Falta sudo para instalar paquetes.")
        ),
        "{state}"
    );

    serve.send(r#"{"cmd":"net_watch","on":true}"#);
    let (speed, _) = serve.until("net_speed");
    for key in ["rx", "tx", "today_rx", "today_tx"] {
        assert!(speed[key].is_u64(), "{speed}");
    }
    assert!(speed["iface"].is_string(), "{speed}");
    serve.send(r#"{"cmd":"net_watch","on":false}"#);
    let quiet = Instant::now() + Duration::from_millis(1500);
    let mut after_off = 0;
    while let Some(left) = quiet.checked_duration_since(Instant::now()) {
        if let Ok(line) = serve.lines.recv_timeout(left) {
            let event: Value = serde_json::from_str(&line).unwrap();
            if event["ev"] == "net_speed" {
                after_off += 1;
            }
        }
    }
    // A lo sumo una que ya estaba en camino.
    assert!(after_off <= 1, "{after_off}");
    serve.close();
    // Lo que se sabe quedó guardado, y lo del día también.
    let saved = home.path().join(".config/smooty");
    assert!(saved.join("actualizaciones.json").exists());
    assert!(saved.join("trafico.json").exists());
}

#[test]
fn fake_sway_answers_the_watch() {
    let (_dir, env, log) = fake_sway(&[]);
    let serve = Serve::start(env);
    assert_eq!(serve.next()["name"], "sway");
    let (workspaces, _) = serve.until("workspaces");
    assert_eq!(workspaces["outputs"], serde_json::json!([]), "{workspaces}");
    // Sin los comandos (`RUN_COMMAND`): el trabajador de la configuración manda uno al
    // arrancar, en paralelo con la suscripción.
    let kinds: Vec<u32> = log
        .lock()
        .unwrap()
        .iter()
        .map(|(k, _)| *k)
        .filter(|k| *k != 0)
        .collect();
    assert!(kinds.starts_with(&[2]), "{kinds:?}");
    serve.close();
}
