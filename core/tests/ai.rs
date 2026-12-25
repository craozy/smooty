//! Inteligencia artificial de punta a punta: `serve` y `smooty-core ai` con un `curl` y un
//! `secret-tool` de mentira.

mod common;

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use common::Serve;
use serde_json::{Value, json};
use smooty_core::compositor::Env;

const KEY: &str = "sk-ant-api03-SECRETO-de-prueba-9z8Q";

/// `curl` de mentira: anota argumentos y entrada, y contesta según la dirección con
/// `reply-<nombre>` (o falla como sin nadie escuchando si no hay).
const CURL: &str = r#"#!/bin/sh
PATH=/usr/bin:/bin
d=@DIR@
printf '%s\037' "$@" >> "$d/args.log"
printf '\036' >> "$d/args.log"
cat >> "$d/stdin.log"
url=""
for a in "$@"; do
    case "$a" in http://*|https://*) url="$a" ;; esac
done
case "$url" in
    http://127.0.0.1:11434/api/tags) name=ollama-tags ;;
    http://127.0.0.1:11434/api/chat) name=ollama-chat ;;
    https://api.anthropic.com/*) name=anthropic ;;
    *) exit 3 ;;
esac
if [ ! -f "$d/reply-$name" ]; then
    echo "curl: (7) Failed to connect to 127.0.0.1 port 11434: Couldn't connect to server" >&2
    exit 7
fi
cat "$d/reply-$name"
printf '\nsmooty-http:200\n'
"#;

const SECRET_TOOL: &str = r#"#!/bin/sh
PATH=/usr/bin:/bin
d=@DIR@
printf '%s\037' "$@" >> "$d/secret-args.log"
case "$1" in
    store) cat > "$d/key" ;;
    lookup) [ -f "$d/key" ] || exit 1; cat "$d/key" ;;
    clear) rm -f "$d/key" ;;
esac
"#;

fn fixture(name: &str) -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/ai")
            .join(name),
    )
    .unwrap()
}

/// Una carpeta con los programas de mentira, el `HOME` y el entorno.
fn session() -> (tempfile::TempDir, Env) {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    fs::create_dir(&bin).unwrap();
    fs::create_dir(dir.path().join("home")).unwrap();
    // Los escribe un subproceso: si los abriera este proceso, un `fork` de otra prueba
    // podría heredar el archivo abierto y fallarían al arrancar con "Text file busy".
    for (name, text) in [("curl", CURL), ("secret-tool", SECRET_TOOL)] {
        let mut child = Command::new("sh")
            .args(["-c", "cat > \"$0\" && chmod 755 \"$0\""])
            .arg(bin.join(name))
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let text = text.replace("@DIR@", dir.path().to_str().unwrap());
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
        assert!(child.wait().unwrap().success());
    }
    let env = Env::from([
        (
            "HOME".to_string(),
            dir.path().join("home").to_str().unwrap().to_string(),
        ),
        ("PATH".to_string(), bin.to_str().unwrap().to_string()),
        (
            "XDG_RUNTIME_DIR".to_string(),
            dir.path().to_str().unwrap().to_string(),
        ),
    ]);
    (dir, env)
}

fn reply(dir: &Path, name: &str, body: &str) {
    fs::write(dir.join(format!("reply-{name}")), body).unwrap();
}

#[test]
fn protocol_through_serve() {
    let (dir, env) = session();
    reply(dir.path(), "ollama-tags", &fixture("ollama-tags.json"));
    reply(dir.path(), "ollama-chat", &fixture("ollama-chat.ndjson"));
    let mut serve = Serve::start(env);

    // Al arrancar cuenta cómo están los motores.
    let (status, _) = serve.until("ai_status");
    assert_eq!(
        status,
        json!({"ev": "ai_status", "ollama": "ok", "models": ["llama3.2:3b", "qwen2.5vl:7b"],
               "cloud": "sin_clave", "provider": "anthropic", "images": false})
    );

    serve.send(
        r#"{"cmd":"ai_ask","id":3,"task":"chat","messages":[{"role":"user","text":"hola"}]}"#,
    );
    let (done, before) = serve.until("ai_done");
    assert_eq!(
        done,
        json!({"ev": "ai_done", "id": 3, "engine": "local", "text": "¡Hola! ¿En qué te ayudo?", "error": ""})
    );
    let deltas: Vec<&Value> = before.iter().filter(|e| e["ev"] == "ai_delta").collect();
    assert_eq!(
        deltas,
        [
            &json!({"ev": "ai_delta", "id": 3, "text": "¡Hola"}),
            &json!({"ev": "ai_delta", "id": 3, "text": "! ¿En qué te ayudo?"})
        ]
    );

    serve.send(&format!(
        r#"{{"cmd":"ai_key","provider":"anthropic","key":"{KEY}"}}"#
    ));
    let (key, _) = serve.until("ai_key");
    assert_eq!(
        key,
        json!({"ev": "ai_key", "provider": "anthropic", "saved": true, "last4": "9z8Q", "error": ""})
    );
    let (status, _) = serve.until("ai_status");
    assert_eq!(status["cloud"], "ok");

    // Una captura privada sin Ollama: "Sin motor", sin tocar la nube aunque haya clave.
    fs::remove_file(dir.path().join("reply-ollama-chat")).unwrap();
    serve.send(r#"{"cmd":"ai_ask","id":4,"task":"captura","messages":[{"role":"user","text":"¿qué es?"}]}"#);
    let (done, _) = serve.until("ai_done");
    assert_eq!(done["engine"], "ninguno");
    assert!(
        done["error"]
            .as_str()
            .unwrap()
            .starts_with("Sin motor: esta función es privada"),
        "{done}"
    );

    serve.send(r#"{"cmd":"ai_test","engine":"local"}"#);
    let (test, _) = serve.until("ai_test");
    assert_eq!(test["ok"], false);
    serve.send(r#"{"cmd":"ai_image","id":5,"prompt":"un faro","w":3840,"h":2160,"n":4}"#);
    let (image, _) = serve.until("ai_image");
    assert_eq!(image["state"], "error");
    assert!(
        image["error"]
            .as_str()
            .unwrap()
            .contains("OpenAI o Google Gemini")
    );
    serve.send(r#"{"cmd":"dictate","on":true}"#);
    let (dictate, _) = serve.until("dictate");
    assert_eq!(dictate["state"], "error");
    assert!(dictate["error"].as_str().unwrap().contains("pw-record"));
    serve.send(r#"{"cmd":"ai_cancel","id":99}"#);
    serve.send(r#"{"cmd":"ai_status"}"#);
    serve.until("ai_status");
    let rest = serve.close();

    // La clave nunca salió por la shell, ni en los argumentos de nadie.
    assert!(rest.iter().all(|l| !l.contains("SECRETO")), "{rest:?}");
    for log in ["args.log", "secret-args.log"] {
        let text = fs::read_to_string(dir.path().join(log)).unwrap();
        assert!(!text.contains("SECRETO"), "{log}: {text}");
    }
    let args = fs::read_to_string(dir.path().join("args.log")).unwrap();
    assert!(
        !args.contains("api.anthropic.com"),
        "nada salió a la nube: {args}"
    );
}

fn smooty_ai(env: &Env, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_smooty-core"))
        .arg("ai")
        .args(args)
        .env_clear()
        .envs(env)
        .env("SHELL", "/usr/bin/fish")
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn ai_cmd_prints_one_command_or_a_notice() {
    let (dir, env) = session();
    let answer = |content: &str| {
        format!(
            "{}\n",
            json!({"message": {"role": "assistant", "content": content}, "done": true})
        )
    };
    reply(
        dir.path(),
        "ollama-chat",
        &answer("```fish\ndu -sh * | sort -h\n```\nMuestra el tamaño de cada cosa."),
    );
    let out = smooty_ai(&env, &["cmd", "qué", "ocupa", "más"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), "du -sh * | sort -h\n");
    let sent = fs::read_to_string(dir.path().join("stdin.log")).unwrap();
    assert!(
        sent.contains("qué ocupa más") && sent.contains("shell fish"),
        "{sent}"
    );

    reply(dir.path(), "ollama-chat", &answer("NO"));
    let out = smooty_ai(&env, &["cmd", "romper", "todo"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(text(&out.stderr), "No hay un comando para eso.\n");

    // Sin ningún motor: el aviso dice cómo arreglarlo, en una línea.
    fs::remove_file(dir.path().join("reply-ollama-chat")).unwrap();
    let out = smooty_ai(&env, &["cmd", "listar"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    let notice = text(&out.stderr);
    assert!(notice.starts_with("Sin motor."), "{notice}");
    assert_eq!(notice.lines().count(), 1, "{notice}");

    let out = smooty_ai(&env, &["cmd"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn ai_ask_prints_the_answer() {
    let (dir, env) = session();
    reply(dir.path(), "ollama-chat", &fixture("ollama-chat.ndjson"));
    let out = smooty_ai(&env, &["ask", "hola"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), "¡Hola! ¿En qué te ayudo?\n");
}
