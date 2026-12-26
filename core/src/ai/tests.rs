//! Pruebas de los pedidos de punta a punta, con programas de mentira.

use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use super::testing::FakeBin;
use super::*;

const KEY: &str = "sk-ant-api03-SECRETO-de-prueba-9z8Q";

fn ask(bin: &FakeBin, task: Task, text: &str) -> (Answer, Vec<String>) {
    let ai = bin.ai();
    let mut deltas = Vec::new();
    let answer = ai.ask(
        &ai.config(),
        task,
        &Prompt::text("", text),
        &AtomicBool::new(false),
        &mut |t| deltas.push(t.to_string()),
    );
    (answer, deltas)
}

fn answer(engine: &'static str, text: &str, error: &str) -> Answer {
    Answer {
        engine,
        text: text.into(),
        error: error.into(),
    }
}

#[test]
fn config_reads_the_ia_section() {
    let cfg = Config::from_json(&json!({"ia": {
        "motor": "nube", "modeloLocal": "qwen2.5:7b", "proveedor": "gemini",
        "modeloNube": "gemini-helium", "privCaptura": 0, "privClip": 1, "privAvisos": false,
        "whisper": "small", "funciones": {"terminal": 0}
    }}));
    assert_eq!(
        cfg,
        Config {
            motor: Motor::Nube,
            local_model: "qwen2.5:7b".into(),
            provider: Provider::Gemini,
            cloud_model: "gemini-helium".into(),
            priv_captura: false,
            priv_clip: true,
            priv_avisos: false,
            whisper: "small".into(),
            terminal: false,
        }
    );
    assert_eq!(Config::from_json(&json!({})), Config::default());
    // Sin modelo elegido, el de fábrica del proveedor.
    let cfg = Config::from_json(&json!({"ia": {"proveedor": "openai"}}));
    assert_eq!(cfg.cloud_model(), models::OPENAI);
    assert_eq!(Config::default().cloud_model(), models::ANTHROPIC);
    assert_eq!(Config::default().local_model, "llama3.2:3b");
}

#[test]
fn base64_round_trips() {
    for bytes in [&b""[..], b"a", b"ab", b"abc", b"\x00\xff\x10\x80hola"] {
        assert_eq!(b64::decode(&b64::encode(bytes)).unwrap(), bytes);
    }
    assert_eq!(b64::encode(b"Smooty"), "U21vb3R5");
    assert_eq!(b64::decode("U21v\nb3R5").unwrap(), b"Smooty");
    assert_eq!(b64::decode("no*válido"), None);
}

#[test]
fn local_answers_in_pieces() {
    let bin = FakeBin::new();
    bin.fixture("ollama-chat", "ollama-chat.ndjson", 200);
    let (got, deltas) = ask(&bin, Task::Chat, "hola");
    assert_eq!(got, answer("local", "¡Hola! ¿En qué te ayudo?", ""));
    assert_eq!(deltas, ["¡Hola", "! ¿En qué te ayudo?"]);
    assert_eq!(bin.names(), ["ollama-chat"]);
}

#[test]
fn every_provider_streams() {
    for (provider, name, fixture) in [
        ("anthropic", "anthropic", "anthropic-stream.sse"),
        ("openai", "openai", "openai-stream.sse"),
        ("gemini", "gemini", "gemini-stream.sse"),
        ("openrouter", "openrouter", "openrouter-stream.sse"),
    ] {
        let bin = FakeBin::new();
        bin.config(&format!(r#"{{"motor":"nube","proveedor":"{provider}"}}"#));
        bin.key(provider, KEY);
        bin.fixture(name, fixture, 200);
        let (got, deltas) = ask(&bin, Task::Chat, "hola");
        assert_eq!(
            got,
            answer("nube", "¡Hola! ¿En qué te ayudo?", ""),
            "{provider}"
        );
        assert_eq!(deltas.len(), 2, "{provider}: {deltas:?}");
        assert_eq!(bin.names(), [name]);
    }
}

#[test]
fn falls_back_to_the_other_engine() {
    let bin = FakeBin::new();
    bin.key("anthropic", KEY);
    bin.down("ollama-chat");
    bin.fixture("anthropic", "anthropic-stream.sse", 200);
    let (got, _) = ask(&bin, Task::Chat, "hola");
    assert_eq!(got, answer("nube", "¡Hola! ¿En qué te ayudo?", ""));
    assert_eq!(bin.names(), ["ollama-chat", "anthropic"]);

    // En automático, la nube con la clave mala: contesta el local.
    let bin = FakeBin::new();
    bin.key("anthropic", KEY);
    bin.fixture("anthropic", "anthropic-401.json", 401);
    bin.fixture("ollama-chat", "ollama-chat.ndjson", 200);
    let long = "a".repeat(route::LONG + 1);
    let (got, _) = ask(&bin, Task::Chat, &long);
    assert_eq!(got.engine, "local");
    assert_eq!(bin.names(), ["anthropic", "ollama-chat"]);
}

#[test]
fn chosen_cloud_never_falls_back_to_local() {
    let bin = FakeBin::new();
    bin.config(r#"{"motor":"nube"}"#);
    bin.key("anthropic", KEY);
    bin.fixture("anthropic", "anthropic-401.json", 401);
    bin.fixture("ollama-chat", "ollama-chat.ndjson", 200);
    let (got, _) = ask(&bin, Task::Chat, "hola");
    assert_eq!(got.engine, "ninguno");
    assert!(
        got.error.starts_with("Sin motor: elegiste el motor Nube."),
        "{}",
        got.error
    );
    assert!(got.error.contains("La clave de Anthropic no es válida"));
    assert!(got.error.contains("cambiá el motor"), "{}", got.error);
    assert_eq!(bin.names(), ["anthropic"]);
}

#[test]
fn chosen_local_never_reaches_the_cloud() {
    let bin = FakeBin::new();
    bin.config(r#"{"motor":"local"}"#);
    bin.key("anthropic", KEY);
    bin.fixture("anthropic", "anthropic-stream.sse", 200);
    bin.down("ollama-chat");
    let long = "a".repeat(route::LONG * 2);
    for (task, text) in [(Task::Chat, long.as_str()), (Task::Cmd, "listar")] {
        let (got, deltas) = ask(&bin, task, text);
        assert_eq!(got.engine, "ninguno");
        assert!(
            got.error.starts_with("Sin motor: elegiste el motor Local."),
            "{}",
            got.error
        );
        assert!(got.error.contains("cambiá el motor"), "{}", got.error);
        assert!(deltas.is_empty());
    }
    assert!(
        bin.names().iter().all(|n| n == "ollama-chat"),
        "{:?}",
        bin.names()
    );
    assert!(bin.stdin().iter().all(|s| !s.contains(KEY)));
}

#[test]
fn ollama_cloud_models_do_not_count_as_local() {
    let bin = FakeBin::new();
    bin.fixture("ollama-chat", "ollama-chat.ndjson", 200);
    bin.config(r#"{"modeloLocal":"gemma4:cloud"}"#);
    // Lo privado no sale de la PC, tampoco por la nube de Ollama.
    let (got, _) = ask(&bin, Task::Clip, "texto privado");
    assert_eq!(got.engine, "ninguno");
    assert!(got.error.contains("nube de Ollama"), "{}", got.error);
    // Con el motor Local elegido, tampoco.
    bin.config(r#"{"motor":"local","modeloLocal":"gpt-oss:120b-cloud"}"#);
    let (got, _) = ask(&bin, Task::Chat, "hola");
    assert_eq!(got.engine, "ninguno");
    assert!(got.error.contains("nube de Ollama"), "{}", got.error);
    assert!(bin.names().is_empty(), "{:?}", bin.names());
    // En automático tampoco cuenta como local: contesta la nube elegida…
    bin.config(r#"{"modeloLocal":"gemma4:cloud"}"#);
    bin.key("anthropic", KEY);
    bin.fixture("anthropic", "anthropic-stream.sse", 200);
    let (got, _) = ask(&bin, Task::Chat, "hola");
    assert_eq!(got.engine, "nube");
    assert_eq!(bin.names(), ["anthropic"]);
    // …y sin clave, "Sin motor" con el mismo aviso.
    let bin = FakeBin::new();
    bin.fixture("ollama-chat", "ollama-chat.ndjson", 200);
    bin.config(r#"{"modeloLocal":"gemma4:cloud"}"#);
    let (got, _) = ask(&bin, Task::Chat, "hola");
    assert_eq!(got.engine, "ninguno");
    assert!(got.error.contains("nube de Ollama"), "{}", got.error);
    assert!(bin.names().is_empty(), "{:?}", bin.names());
}

#[test]
fn testing_the_local_engine_with_a_cloud_model_never_reaches_it() {
    let bin = FakeBin::new();
    bin.fixture("ollama-chat", "ollama-chat.ndjson", 200);
    bin.config(r#"{"modeloLocal":"gpt-oss:120b-cloud"}"#);
    let ai = bin.ai();
    let Event::AiTest {
        engine, ok, error, ..
    } = ai.test(&ai.config(), Engine::Local)
    else {
        panic!("no es un AiTest");
    };
    assert_eq!(engine, "local");
    assert!(!ok);
    assert!(error.contains("nube de Ollama"), "{error}");
    assert!(bin.names().is_empty(), "{:?}", bin.names());
}

#[test]
fn private_tasks_never_fall_back_to_the_cloud() {
    let bin = FakeBin::new();
    bin.config(r#"{"motor":"nube"}"#);
    bin.key("anthropic", KEY);
    bin.fixture("anthropic", "anthropic-stream.sse", 200);
    bin.down("ollama-chat");
    for task in [Task::Captura, Task::Clip, Task::Avisos] {
        let (got, deltas) = ask(&bin, task, "texto privado");
        assert_eq!(got.engine, "ninguno");
        assert!(
            got.error.starts_with("Sin motor: esta función es privada"),
            "{}",
            got.error
        );
        assert!(got.error.contains("ollama"), "{}", got.error);
        assert!(deltas.is_empty());
    }
    assert!(
        bin.names().iter().all(|n| n == "ollama-chat"),
        "{:?}",
        bin.names()
    );
    assert!(bin.stdin().iter().all(|s| !s.contains(KEY)));
}

#[test]
fn without_any_engine_says_how_to_fix_it() {
    let bin = FakeBin::new();
    bin.down("ollama-chat");
    let (got, _) = ask(&bin, Task::Chat, "hola");
    assert_eq!(got.engine, "ninguno");
    assert!(got.error.starts_with("Sin motor."), "{}", got.error);
    assert!(got.error.contains("sudo pacman -S ollama"), "{}", got.error);
    assert!(
        got.error.contains("Falta la clave de Anthropic"),
        "{}",
        got.error
    );
    // Sin clave no se llama a la nube.
    assert_eq!(bin.names(), ["ollama-chat"]);
}

#[test]
fn a_failure_after_some_text_does_not_repeat_the_question() {
    let bin = FakeBin::new();
    bin.config(r#"{"motor":"nube"}"#);
    bin.key("anthropic", KEY);
    let stream = "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Empiezo\"}}\n\nevent: error\ndata: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}\n";
    bin.reply("anthropic", stream, 200);
    bin.fixture("ollama-chat", "ollama-chat.ndjson", 200);
    let (got, _) = ask(&bin, Task::Chat, "hola");
    assert_eq!(
        got,
        answer(
            "nube",
            "Empiezo",
            "Anthropic contestó con un error: Overloaded"
        )
    );
    assert_eq!(bin.names(), ["anthropic"]);
}

#[test]
fn http_errors_are_explained_without_the_key() {
    let bin = FakeBin::new();
    bin.config(r#"{"motor":"nube","proveedor":"openai"}"#);
    let key = "sk-proj-FALSA-para-pruebas-0000";
    bin.key("openai", key);
    bin.down("ollama-chat");
    for (fixture, code, says) in [
        ("openai-401.json", 401, "La clave de OpenAI no es válida"),
        (
            "openai-400.json",
            400,
            "rejected as a result of our safety system",
        ),
    ] {
        bin.fixture("openai", fixture, code);
        let (got, _) = ask(&bin, Task::Chat, "hola");
        assert_eq!(got.engine, "ninguno");
        assert!(got.error.contains(says), "{}", got.error);
        assert!(!got.error.contains(key), "{}", got.error);
    }
    // Aunque el proveedor repita la clave en su mensaje, no vuelve.
    bin.reply(
        "openai",
        &format!(r#"{{"error":{{"message":"bad key {key}"}}}}"#),
        400,
    );
    let (got, _) = ask(&bin, Task::Chat, "hola");
    assert!(!got.error.contains(key), "{}", got.error);
}

#[test]
fn json_answers_lose_their_code_fences() {
    let bin = FakeBin::new();
    let line = |t: &str| {
        format!(
            "{}\n",
            json!({"message": {"role": "assistant", "content": t}, "done": false})
        )
    };
    bin.reply(
        "ollama-chat",
        &[
            line("```json\n"),
            line("{\"tono\": 210, \"croma\": 0.12}"),
            line("\n```"),
        ]
        .concat(),
        200,
    );
    let ai = bin.ai();
    let prompt = Prompt {
        json: true,
        ..Prompt::text("Paleta.", "un mar de noche")
    };
    let got = ai.ask(
        &ai.config(),
        Task::Paleta,
        &prompt,
        &AtomicBool::new(false),
        &mut |_| {},
    );
    assert_eq!(got.text, r#"{"tono": 210, "croma": 0.12}"#);
    let sent: serde_json::Value = serde_json::from_str(
        bin.stdin()[0]
            .trim_end()
            .strip_prefix("header = \"Content-Type: application/json\"\ndata-binary = \"")
            .unwrap()
            .strip_suffix('"')
            .unwrap()
            .replace("\\\"", "\"")
            .replace("\\\\", "\\")
            .as_str(),
    )
    .unwrap();
    assert_eq!(sent["format"], "json");
}

#[test]
fn command_suggestions_are_one_line() {
    assert_eq!(
        command_line("```bash\ndu -sh * | sort -h\n```"),
        Some("du -sh * | sort -h".into())
    );
    assert_eq!(command_line("$ ls -la\n"), Some("ls -la".into()));
    assert_eq!(command_line("`ls`"), Some("ls".into()));
    assert_eq!(command_line("NO"), None);
    // Sin secuencias de la terminal ni caracteres de control.
    assert_eq!(
        command_line("\x1b[31mls -la\x1b[0m\x07"),
        Some("ls -la".into())
    );
    assert_eq!(
        command_line("echo \x1b]0;título\x07hola"),
        Some("echo hola".into())
    );
    // Ni caracteres de formato invisibles: los de dirección (que dan vuelta lo que se ve) y los
    // de ancho cero.
    assert_eq!(
        command_line("rm \u{202E}hs.txt\u{202C} \u{2066}a\u{2069}\u{202A}b\u{202D}\u{061C}"),
        Some("rm hs.txt ab".into())
    );
    assert_eq!(
        command_line("l\u{200B}s\u{200C} \u{200D}-\u{200E}l\u{200F}a\u{2060}\u{FEFF}"),
        Some("ls -la".into())
    );
    // Una primera línea que presenta algo es texto, no un comando.
    assert_eq!(command_line("Podés usar este comando:\nls -la"), None);
    assert_eq!(command_line("\n\n"), None);

    let bin = FakeBin::new();
    let reply = |content: &str| {
        format!(
            "{}\n",
            json!({"message": {"role": "assistant", "content": content}, "done": true})
        )
    };
    bin.reply("ollama-chat", &reply("```fish\nfind . -size +1G\n```"), 200);
    let ai = bin.ai();
    assert_eq!(
        suggest_command(&ai, "fish", "buscar archivos de más de un giga"),
        Ok("find . -size +1G".into())
    );
    assert!(bin.stdin()[0].contains("shell fish"));
    bin.reply("ollama-chat", &reply("NO"), 200);
    assert_eq!(
        suggest_command(&ai, "fish", "borrar todo"),
        Err("No hay un comando para eso.".into())
    );
    bin.config(r#"{"funciones":{"terminal":0}}"#);
    assert!(
        suggest_command(&ai, "fish", "listar")
            .unwrap_err()
            .contains("apagada")
    );
}

#[test]
fn images_are_attached_and_shrunk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("captura.png");
    ::image::RgbImage::from_pixel(3200, 1000, ::image::Rgb([10, 20, 30]))
        .save(&path)
        .unwrap();
    let prompt = Prompt::new(
        "",
        &[AiMessage {
            role: "user".into(),
            text: "¿qué es?".into(),
            image: path.to_str().unwrap().into(),
        }],
        false,
    )
    .unwrap();
    let png = b64::decode(prompt.turns[0].image.as_deref().unwrap()).unwrap();
    let img = ::image::load_from_memory(&png).unwrap();
    assert_eq!((img.width(), img.height()), (1568, 490));
    let err = Prompt::new(
        "",
        &[AiMessage {
            role: "user".into(),
            text: "x".into(),
            image: "/no/existe.png".into(),
        }],
        false,
    )
    .unwrap_err();
    assert!(
        err.starts_with("No se pudo leer la imagen adjunta"),
        "{err}"
    );
}

/// El trabajador corriendo, con los eventos que emite.
struct Running {
    tx: mpsc::Sender<AiMsg>,
    events: Arc<Mutex<Vec<Event>>>,
    worker: thread::JoinHandle<()>,
}

impl Running {
    fn start(bin: &FakeBin) -> Running {
        let (tx, rx) = mpsc::channel();
        let events = Arc::new(Mutex::new(Vec::new()));
        let got = events.clone();
        let ai = Arc::new(bin.ai());
        let worker = thread::spawn(move || {
            run(
                ai,
                rx,
                Arc::new(move |e| got.lock().unwrap().push(e)),
                Duration::from_millis(100),
            )
        });
        Running { tx, events, worker }
    }

    /// Espera el primer evento que cumpla `want` y lo devuelve.
    fn wait(&self, want: impl Fn(&Event) -> bool) -> Event {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(e) = self.events.lock().unwrap().iter().find(|e| want(e)) {
                return e.clone();
            }
            assert!(
                Instant::now() < deadline,
                "no llegó: {:?}",
                self.events.lock().unwrap()
            );
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn clear(&self) {
        self.events.lock().unwrap().clear();
    }

    fn stop(self) -> Vec<Event> {
        drop(self.tx);
        self.worker.join().unwrap();
        Arc::try_unwrap(self.events)
            .map(|m| m.into_inner().unwrap())
            .unwrap_or_default()
    }
}

fn is_status(e: &Event) -> bool {
    matches!(e, Event::AiStatus { .. })
}

#[test]
fn status_at_start_and_when_the_config_changes() {
    let bin = FakeBin::new();
    bin.fixture("ollama-tags", "ollama-tags.json", 200);
    let running = Running::start(&bin);
    assert_eq!(
        running.wait(is_status),
        Event::AiStatus {
            ollama: "ok".into(),
            models: vec!["llama3.2:3b".into(), "qwen2.5vl:7b".into()],
            cloud: "sin_clave".into(),
            provider: "anthropic".into(),
            images: false,
        }
    );
    running.wait(|e| matches!(e, Event::AiKey { saved: false, .. }));
    running.clear();
    bin.key("openai", KEY);
    bin.config(r#"{"proveedor":"openai"}"#);
    assert_eq!(
        running.wait(is_status),
        Event::AiStatus {
            ollama: "ok".into(),
            models: vec!["llama3.2:3b".into(), "qwen2.5vl:7b".into()],
            cloud: "ok".into(),
            provider: "openai".into(),
            images: true,
        }
    );
    assert_eq!(
        running.wait(|e| matches!(e, Event::AiKey { .. })),
        Event::AiKey {
            provider: "openai".into(),
            saved: true,
            last4: "9z8Q".into(),
            error: String::new(),
        }
    );
    running.clear();
    // Con el motor Local elegido no se crean imágenes.
    bin.config(r#"{"motor":"local","proveedor":"openai"}"#);
    assert!(matches!(
        running.wait(is_status),
        Event::AiStatus { cloud, images: false, .. } if cloud == "ok"
    ));
    running.clear();
    std::fs::write(bin.path().join("secret-broken"), "").unwrap();
    running.tx.send(AiMsg::Status).unwrap();
    assert!(matches!(
        running.wait(is_status),
        Event::AiStatus { cloud, images: false, .. } if cloud == "error"
    ));
    running.stop();
}

#[test]
fn status_never_unlocks_the_keyring() {
    let bin = FakeBin::new();
    bin.down("ollama-tags");
    bin.key("anthropic", KEY);
    std::fs::write(bin.path().join("secret-locked"), "").unwrap();
    let running = Running::start(&bin);
    assert!(matches!(
        running.wait(is_status),
        Event::AiStatus { cloud, .. } if cloud == "ok"
    ));
    // Guardada, sin los últimos 4: leerlos abriría el diálogo para desbloquear.
    assert_eq!(
        running.wait(|e| matches!(e, Event::AiKey { .. })),
        Event::AiKey {
            provider: "anthropic".into(),
            saved: true,
            last4: String::new(),
            error: String::new(),
        }
    );
    running.stop();
    let calls = bin.secret_calls();
    assert!(!calls.is_empty());
    assert!(
        calls
            .iter()
            .all(|c| c.starts_with("search\x1f") && !c.contains("--unlock")),
        "{calls:?}"
    );
}

#[test]
fn keys_are_saved_and_deleted_without_ever_showing_them() {
    let bin = FakeBin::new();
    bin.down("ollama-tags");
    let running = Running::start(&bin);
    running.wait(is_status);
    running.clear();
    running
        .tx
        .send(AiMsg::Key {
            provider: "anthropic".into(),
            key: Secret(KEY.into()),
        })
        .unwrap();
    assert_eq!(
        running.wait(|e| matches!(e, Event::AiKey { .. })),
        Event::AiKey {
            provider: "anthropic".into(),
            saved: true,
            last4: "9z8Q".into(),
            error: String::new(),
        }
    );
    assert!(matches!(running.wait(is_status), Event::AiStatus { cloud, .. } if cloud == "ok"));
    assert_eq!(bin.stored("anthropic").as_deref(), Some(KEY));

    // Con la clave guardada, se pregunta a la nube: la clave va solo por la entrada.
    bin.config(r#"{"motor":"nube"}"#);
    bin.fixture("anthropic", "anthropic-stream.sse", 200);
    running
        .tx
        .send(AiMsg::Ask(AskReq {
            id: 4,
            task: "chat".into(),
            messages: vec![AiMessage {
                role: "user".into(),
                text: "hola".into(),
                image: String::new(),
            }],
            system: String::new(),
            json: false,
        }))
        .unwrap();
    running.wait(|e| matches!(e, Event::AiDone { id: 4, .. }));
    let curl_args = bin.calls();
    assert!(!curl_args.is_empty());
    assert!(curl_args.iter().flatten().all(|a| !a.contains(KEY)));
    assert!(
        bin.stdin()
            .iter()
            .any(|s| s.contains(&format!("x-api-key: {KEY}")))
    );

    running.clear();
    running
        .tx
        .send(AiMsg::Key {
            provider: "anthropic".into(),
            key: Secret(String::new()),
        })
        .unwrap();
    assert_eq!(
        running.wait(|e| matches!(e, Event::AiKey { .. })),
        Event::AiKey {
            provider: "anthropic".into(),
            saved: false,
            last4: String::new(),
            error: String::new(),
        }
    );
    assert_eq!(bin.stored("anthropic"), None);
    let bad = AiMsg::Key {
        provider: "anthropic".into(),
        key: Secret("con espacios no".into()),
    };
    running.clear();
    running.tx.send(bad).unwrap();
    assert!(matches!(
        running.wait(|e| matches!(e, Event::AiKey { .. })),
        Event::AiKey { saved: false, error, .. } if error.contains("no parece válida")
    ));

    let events = running.stop();
    let text = format!("{events:?}");
    assert!(!text.contains("SECRETO"), "{text}");
    assert!(
        bin.secret_calls().iter().all(|c| !c.contains("SECRETO")),
        "{:?}",
        bin.secret_calls()
    );
}

#[test]
fn ask_streams_and_cancel_stops_it() {
    let bin = FakeBin::new();
    bin.fixture("ollama-chat", "ollama-chat.ndjson", 200);
    let running = Running::start(&bin);
    let ask_as = |id, task: &str| {
        AiMsg::Ask(AskReq {
            id,
            task: task.into(),
            messages: vec![AiMessage {
                role: "user".into(),
                text: "hola".into(),
                image: String::new(),
            }],
            system: "Sé breve.".into(),
            json: false,
        })
    };
    let msg = |id| ask_as(id, "chat");
    running.tx.send(msg(1)).unwrap();
    assert_eq!(
        running.wait(|e| matches!(e, Event::AiDone { id: 1, .. })),
        Event::AiDone {
            id: 1,
            engine: "local".into(),
            text: "¡Hola! ¿En qué te ayudo?".into(),
            error: String::new(),
        }
    );
    {
        let events = running.events.lock().unwrap();
        let deltas: Vec<&Event> = events
            .iter()
            .filter(|e| matches!(e, Event::AiDelta { id: 1, .. }))
            .collect();
        assert_eq!(deltas.len(), 2, "{events:?}");
    }

    bin.slow("ollama-chat");
    let start = Instant::now();
    running.tx.send(msg(2)).unwrap();
    running.wait(|e| matches!(e, Event::AiDelta { id: 2, .. }));
    running.tx.send(AiMsg::Cancel(2)).unwrap();
    assert_eq!(
        running.wait(|e| matches!(e, Event::AiDone { id: 2, .. })),
        Event::AiDone {
            id: 2,
            engine: "local".into(),
            text: "¡Hola! ¿En qué te ayudo?".into(),
            error: CANCELLED.into(),
        }
    );
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "{:?}",
        start.elapsed()
    );

    // Una tarea que no existe se contesta igual.
    running.tx.send(ask_as(3, "otra")).unwrap();
    assert_eq!(
        running.wait(|e| matches!(e, Event::AiDone { id: 3, .. })),
        Event::AiDone {
            id: 3,
            engine: "ninguno".into(),
            text: String::new(),
            error: "Pedido desconocido.".into(),
        }
    );
    running.stop();
}

#[test]
fn test_reports_time_and_errors() {
    let bin = FakeBin::new();
    bin.fixture("ollama-chat", "ollama-chat.ndjson", 200);
    let running = Running::start(&bin);
    running.tx.send(AiMsg::Test("local".into())).unwrap();
    assert!(matches!(
        running.wait(|e| matches!(e, Event::AiTest { .. })),
        Event::AiTest { engine, ok: true, error, .. } if engine == "local" && error.is_empty()
    ));
    running.clear();
    running.tx.send(AiMsg::Test("nube".into())).unwrap();
    assert!(matches!(
        running.wait(|e| matches!(e, Event::AiTest { .. })),
        Event::AiTest { engine, ok: false, error, .. } if engine == "nube" && error.contains("Falta la clave")
    ));
    running.stop();
}
