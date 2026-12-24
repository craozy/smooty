//! La pantalla en vivo a través de `serve`, con un Sway de mentira.

mod common;

use common::{Serve, SwayLog, fake_sway, sway_commands};
use serde_json::{Value, json};

const OUTPUTS: &str = include_str!("fixtures/display/sway.json");

/// Lo que había antes de tocar nada, como lo pide Sway.
const BEFORE: &str =
    "output DP-1 mode 2560x1440@143.998Hz scale 1.25 transform 90 adaptive_sync on";
/// El cambio que se prueba.
const CHANGE: &str = "output DP-1 mode 1920x1080@60Hz scale 1 transform normal adaptive_sync off";

fn set_display() -> String {
    json!({"cmd":"set_display","output":"DP-1","mode":{"width":1920,"height":1080,"hz":60.0,"scale":1.0,"transform":0,"vrr":"no"}}).to_string()
}

/// Los comandos de pantalla que recibió Sway (otros trabajadores pueden mandar otros).
fn output_commands(log: &SwayLog) -> Vec<String> {
    sway_commands(log)
        .into_iter()
        .filter(|c| c.starts_with("output "))
        .collect()
}

/// La respuesta a un pedido de pantalla. El `display` de arranque llega solo y vacío:
/// se lo saltea.
fn answer(serve: &Serve) -> Value {
    loop {
        let (event, _) = serve.until("display");
        if event != json!({"ev":"display","outputs":[],"pending":"","confirmed":[]}) {
            return event;
        }
    }
}

#[test]
fn set_then_confirm_through_serve() {
    let (_dir, env, log) = fake_sway(&[(3, OUTPUTS)]);
    let mut serve = Serve::start(env);

    serve.send(r#"{"cmd":"display_query"}"#);
    let event = answer(&serve);
    assert_eq!(event["pending"], "");
    assert_eq!(event["outputs"].as_array().unwrap().len(), 1, "{event}");
    assert_eq!(
        event["outputs"][0],
        json!({"name":"DP-1","desc":"Dell Inc. DELL U2723QE","modes":[{"width":2560,"height":1440,"hz":143.998},{"width":2560,"height":1440,"hz":60.0},{"width":1920,"height":1080,"hz":60.0}],"mode":{"width":2560,"height":1440,"hz":143.998},"scale":1.25,"transform":90,"vrr":"si","x":1920,"y":0})
    );

    serve.send(&set_display());
    let event = answer(&serve);
    assert_eq!(event["pending"], "DP-1");
    assert_eq!(event["confirmed"], json!([]));
    assert_eq!(output_commands(&log), [CHANGE]);

    serve.send(r#"{"cmd":"confirm_display"}"#);
    let event = answer(&serve);
    assert_eq!(event["pending"], "");
    assert_eq!(event["confirmed"], json!(["DP-1"]));

    // Confirmado: al cerrarse la entrada no vuelve atrás.
    serve.close();
    assert_eq!(output_commands(&log), [CHANGE]);
}

#[test]
fn eof_reverts_pending() {
    let (_dir, env, log) = fake_sway(&[(3, OUTPUTS)]);
    let mut serve = Serve::start(env);

    serve.send(&set_display());
    assert_eq!(answer(&serve)["pending"], "DP-1");

    // La shell se cierra sin confirmar: el núcleo vuelve a lo de antes al terminar.
    serve.close();
    assert_eq!(output_commands(&log), [CHANGE, BEFORE]);
}

#[test]
fn rejected_change_reports_and_reverts() {
    let (_dir, env, log) = fake_sway(&[
        (3, OUTPUTS),
        (0, r#"[{"success":false,"error":"Invalid mode"}]"#),
    ]);
    let mut serve = Serve::start(env);

    serve.send(&set_display());
    let (error, _) = serve.until("error");
    assert_eq!(
        error,
        json!({"ev":"error","source":"display","msg":"no se pudo aplicar: Sway: Invalid mode"})
    );
    // Sway también rechaza la vuelta atrás: se avisa.
    let (error, _) = serve.until("error");
    assert_eq!(
        error,
        json!({"ev":"error","source":"display","msg":"no se pudo volver atrás en DP-1: Sway: Invalid mode"})
    );
    assert_eq!(answer(&serve)["pending"], "");
    assert_eq!(output_commands(&log), [CHANGE, BEFORE]);
    serve.close();
}

/// Lo que dice `fixtures/display/juego.js`, que también lee la prueba de la shell
/// (`tst_pantalla.qml`): `var <nombre> = <JSON>;`.
fn shared(name: &str) -> Value {
    let text = include_str!("fixtures/display/juego.js");
    let start = text
        .find(&format!("var {name} = "))
        .unwrap_or_else(|| panic!("falta {name}"))
        + format!("var {name} = ").len();
    serde_json::Deserializer::from_str(&text[start..])
        .into_iter::<Value>()
        .next()
        .unwrap()
        .unwrap()
}

/// "Pantalla completa" en un compositor que informa la VRR activa: sin una ventana en
/// pantalla completa la da apagada, pero lo que se informa y se conserva es "juego".
#[test]
fn juego_through_serve_matches_shell_fixture() {
    let off = OUTPUTS.replace(
        r#""adaptive_sync_status": "enabled""#,
        r#""adaptive_sync_status": "disabled""#,
    );
    let (_dir, env, log) = fake_sway(&[(3, &off)]);
    let mut serve = Serve::start(env);
    let events = shared("EVENTS");

    serve.send(r#"{"cmd":"display_query"}"#);
    assert_eq!(answer(&serve), events[0]);

    serve.send(&shared("REQUEST").to_string());
    assert_eq!(answer(&serve), events[1]);
    assert_eq!(
        output_commands(&log),
        ["output DP-1 mode 2560x1440@143.998Hz scale 1.25 transform 90 adaptive_sync on"]
    );

    serve.send(r#"{"cmd":"confirm_display"}"#);
    assert_eq!(answer(&serve), events[2]);
    serve.close();
}

/// Tras reiniciar el núcleo (cada inicio de sesión), "juego" sale de lo guardado en
/// `config.json`: Sway la informa apagada sin una ventana en pantalla completa, pero la
/// fila tiene que decir "juego" y un cambio de escala no la apaga.
#[test]
fn saved_juego_after_restart_through_serve() {
    let off = OUTPUTS.replace(
        r#""adaptive_sync_status": "enabled""#,
        r#""adaptive_sync_status": "disabled""#,
    );
    let (dir, mut env, log) = fake_sway(&[(3, &off)]);
    let home = dir.path().join("home");
    std::fs::create_dir_all(home.join(".config/smooty")).unwrap();
    std::fs::write(
        home.join(".config/smooty/config.json"),
        r#"{"pantallas":{"DP-1":{"w":2560,"h":1440,"hz":143.998,"escala":125,"rot":90,"vrr":"juego"}}}"#,
    )
    .unwrap();
    env.insert("HOME".to_string(), home.to_string_lossy().into_owned());
    let mut serve = Serve::start(env);

    // Lo mismo que lee `tst_pantalla.qml` (`fixtures/display/juego.js`).
    serve.send(r#"{"cmd":"display_query"}"#);
    assert_eq!(answer(&serve), shared("RESTARTED"));

    serve.send(&shared("SCALE_REQUEST").to_string());
    assert_eq!(answer(&serve)["outputs"][0]["vrr"], "juego");
    serve.send(r#"{"cmd":"revert_display"}"#);
    assert_eq!(answer(&serve)["outputs"][0]["vrr"], "juego");
    serve.close();
    // En Sway "juego" es "adaptive_sync on": la vuelta atrás también.
    assert_eq!(
        output_commands(&log),
        [
            "output DP-1 mode 2560x1440@143.998Hz scale 1.5 transform 90 adaptive_sync on",
            "output DP-1 mode 2560x1440@143.998Hz scale 1.25 transform 90 adaptive_sync on",
        ]
    );
}
