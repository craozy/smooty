//! Ollama, el motor local: `/api/chat` en partes (una línea JSON por pedazo) y
//! `/api/tags` para los modelos bajados. Solo en `127.0.0.1:11434`.

use std::sync::atomic::AtomicBool;

use serde_json::{Value, json};

use crate::ai::curl::{self, Http, Net, OLLAMA};
use crate::ai::{Ai, Fail, Piece, Prompt, Role, TEXT_SECS, error_message, run_stream, safe_model};

/// Segundos para pedir la lista de modelos.
const TAGS_SECS: u64 = 5;

const NOT_INSTALLED: &str = "Falta Ollama: instalalo con «sudo pacman -S ollama» y bajá un modelo con «ollama pull llama3.2:3b».";
const NOT_RUNNING: &str =
    "Ollama no está prendido: prendelo con «sudo systemctl enable --now ollama».";

pub fn body(model: &str, prompt: &Prompt) -> Value {
    let mut messages = Vec::new();
    let system = prompt.instructions();
    if !system.is_empty() {
        messages.push(json!({"role": "system", "content": system}));
    }
    for turn in &prompt.turns {
        let role = match turn.role {
            Role::User => "user",
            Role::Assistant => "assistant",
        };
        let mut message = json!({"role": role, "content": turn.text});
        if let Some(image) = &turn.image {
            message["images"] = json!([image]);
        }
        messages.push(message);
    }
    let mut body = json!({"model": model, "messages": messages, "stream": true});
    if prompt.json {
        body["format"] = json!("json");
    }
    body
}

pub fn http(model: &str, prompt: &Prompt) -> Http {
    Http {
        url: format!("{OLLAMA}api/chat"),
        headers: vec!["Content-Type: application/json".into()],
        body: Some(body(model, prompt).to_string()),
        secs: TEXT_SECS,
    }
}

/// Lo que trae una línea: `message.content` (no lo que piensa) o `error`.
pub fn piece(line: &str) -> Piece {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return Piece::Skip;
    };
    if let Some(error) = v["error"].as_str() {
        return Piece::Error(format!("Ollama contestó con un error: {error}"));
    }
    match v["message"]["content"].as_str() {
        Some(text) if !text.is_empty() => Piece::Text(text.into()),
        _ => Piece::Skip,
    }
}

/// Los nombres de los modelos de una respuesta de `/api/tags`.
/// Los que no son de la nube de Ollama (ver `is_cloud_model`).
pub fn parse_tags(body: &str) -> Option<Vec<String>> {
    let v: Value = serde_json::from_str(body.trim()).ok()?;
    let remote = |m: &Value| {
        ["remote_host", "remote_model"]
            .iter()
            .any(|key| m[key].as_str().is_some_and(|s| !s.is_empty()))
    };
    Some(
        v["models"]
            .as_array()?
            .iter()
            .filter(|m| !remote(m))
            .filter_map(|m| m["name"].as_str())
            .filter(|name| !is_cloud_model(name))
            .map(String::from)
            .collect(),
    )
}

/// Si `model` corre en la nube de Ollama aunque se le pida al Ollama de esta PC: la
/// etiqueta `cloud` (`gemma4:cloud`) o un nombre o etiqueta que termina en `-cloud`
/// (`gpt-oss:120b-cloud`).
pub fn is_cloud_model(model: &str) -> bool {
    let model = model.trim().to_ascii_lowercase();
    let (name, tag) = model.split_once(':').unwrap_or((&model, ""));
    tag == "cloud" || tag.ends_with("-cloud") || name.ends_with("-cloud")
}

/// Por qué no se pudo hablar con Ollama.
fn net(ai: &Ai, net: Net) -> Fail {
    match net {
        Net::Cancelled => Fail::Cancelled,
        Net::NoCurl => Fail::Unavailable("Falta curl.".into()),
        Net::TimedOut | Net::Curl(28, _) => {
            Fail::Unavailable("Ollama no respondió a tiempo.".into())
        }
        Net::Curl(7, _) if ai.which("ollama").is_none() => Fail::Unavailable(NOT_INSTALLED.into()),
        Net::Curl(7, _) => Fail::Unavailable(NOT_RUNNING.into()),
        Net::Curl(_, msg) | Net::Bad(msg) => {
            Fail::Unavailable(format!("No se pudo hablar con Ollama: {msg}"))
        }
    }
}

/// Le pregunta a Ollama con `model`.
pub fn chat(
    ai: &Ai,
    model: &str,
    prompt: &Prompt,
    cancel: &AtomicBool,
    on_delta: &mut dyn FnMut(&str),
) -> Result<String, Fail> {
    if !safe_model(model) {
        return Err(Fail::Failed(format!("El modelo «{model}» no es válido.")));
    }
    let curl = ai.curl()?;
    run_stream(
        &curl,
        &http(model, prompt),
        cancel,
        &piece,
        &|e| net(ai, e),
        &|code, body| {
            Fail::Failed(match code {
                404 => format!("Falta el modelo «{model}»: bajalo con «ollama pull {model}»."),
                _ => match error_message(body) {
                    Some(msg) => format!("Ollama contestó con un error: {msg}"),
                    None => format!("Ollama contestó con un error ({code})."),
                },
            })
        },
        on_delta,
    )
}

/// Cómo está Ollama (`"ok"`, `"sin_ollama"` o `"apagado"`) y sus modelos.
pub fn status(ai: &Ai) -> (&'static str, Vec<String>) {
    let tags = ai.curl().ok().and_then(|curl| {
        let http = Http {
            url: format!("{OLLAMA}api/tags"),
            secs: TAGS_SECS,
            ..Http::default()
        };
        match curl::fetch(&curl, &http, &AtomicBool::new(false)) {
            Ok((200, body)) => parse_tags(&body),
            _ => None,
        }
    });
    match tags {
        Some(models) => ("ok", models),
        None if ai.which("ollama").is_some() => ("apagado", Vec::new()),
        None => ("sin_ollama", Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::Turn;
    use crate::ai::testing::{FakeBin, fixture_text};

    #[test]
    fn ndjson_yields_text() {
        let pieces: Vec<Piece> = fixture_text("ollama-chat.ndjson")
            .lines()
            .map(piece)
            .filter(|p| *p != Piece::Skip)
            .collect();
        assert_eq!(
            pieces,
            [
                Piece::Text("¡Hola".into()),
                Piece::Text("! ¿En qué te ayudo?".into())
            ]
        );
        assert_eq!(
            piece(&fixture_text("ollama-404.json")),
            Piece::Error(
                "Ollama contestó con un error: model \"llama3.2:3b\" not found, try pulling it first"
                    .into()
            )
        );
    }

    #[test]
    fn body_has_images_and_json_format() {
        let prompt = Prompt {
            system: String::new(),
            turns: vec![Turn {
                role: Role::User,
                text: "¿qué ves?".into(),
                image: Some("QUJD".into()),
            }],
            json: true,
        };
        let body = body("llama3.2:3b", &prompt);
        assert_eq!(body["model"], "llama3.2:3b");
        assert_eq!(body["stream"], true);
        assert_eq!(body["format"], "json");
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(
            body["messages"][1],
            json!({"role": "user", "content": "¿qué ves?", "images": ["QUJD"]})
        );
        assert_eq!(http("m", &prompt).url, "http://127.0.0.1:11434/api/chat");
    }

    #[test]
    fn cloud_models_are_recognized() {
        for name in [
            "gemma4:cloud",
            "GEMMA4:Cloud",
            "gpt-oss:120b-cloud",
            "qwen3-coder:480b-cloud",
            "deepseek-v4-cloud",
        ] {
            assert!(is_cloud_model(name), "{name}");
        }
        for name in ["llama3.2:3b", "qwen2.5vl:7b", "cloudy:7b", "llama3.2"] {
            assert!(!is_cloud_model(name), "{name}");
        }
    }

    #[test]
    fn tags_list_model_names() {
        assert_eq!(
            parse_tags(&fixture_text("ollama-tags.json")).unwrap(),
            ["llama3.2:3b", "qwen2.5vl:7b"]
        );
        assert_eq!(parse_tags("no"), None);
    }

    #[test]
    fn status_tells_missing_from_off() {
        let bin = FakeBin::new();
        bin.fixture("ollama-tags", "ollama-tags.json", 200);
        assert_eq!(
            status(&bin.ai()),
            (
                "ok",
                vec!["llama3.2:3b".to_string(), "qwen2.5vl:7b".to_string()]
            )
        );
        bin.down("ollama-tags");
        assert_eq!(status(&bin.ai()), ("sin_ollama", vec![]));
        bin.script("ollama", "#!/bin/sh\n");
        assert_eq!(status(&bin.ai()), ("apagado", vec![]));
    }

    #[test]
    fn chat_explains_each_failure() {
        let bin = FakeBin::new();
        let ai = bin.ai();
        let ask = || {
            chat(
                &ai,
                "llama3.2:3b",
                &Prompt::text("", "hola"),
                &AtomicBool::new(false),
                &mut |_| {},
            )
        };
        bin.fixture("ollama-chat", "ollama-chat.ndjson", 200);
        assert_eq!(ask(), Ok("¡Hola! ¿En qué te ayudo?".into()));
        bin.fixture("ollama-chat", "ollama-404.json", 404);
        assert_eq!(
            ask(),
            Err(Fail::Failed(
                "Falta el modelo «llama3.2:3b»: bajalo con «ollama pull llama3.2:3b».".into()
            ))
        );
        bin.down("ollama-chat");
        assert_eq!(ask(), Err(Fail::Unavailable(NOT_INSTALLED.into())));
        bin.script("ollama", "#!/bin/sh\n");
        assert_eq!(ask(), Err(Fail::Unavailable(NOT_RUNNING.into())));
        assert_eq!(
            chat(
                &ai,
                "x y",
                &Prompt::text("", "hola"),
                &AtomicBool::new(false),
                &mut |_| {}
            ),
            Err(Fail::Failed("El modelo «x y» no es válido.".into()))
        );
    }
}
