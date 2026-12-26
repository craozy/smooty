//! Anthropic: la API de mensajes (`POST /v1/messages`) en partes (SSE).

use serde_json::{Value, json};

use crate::ai::curl::Http;
use crate::ai::{MAX_TOKENS, Piece, Prompt, Role, TEXT_SECS, sse_data};

pub const URL: &str = "https://api.anthropic.com/v1/messages";

/// La versión de la API con la que se habla.
pub const VERSION: &str = "2026-10-21";

/// El cuerpo del pedido.
pub fn body(model: &str, prompt: &Prompt) -> Value {
    let messages: Vec<Value> = prompt
        .turns
        .iter()
        .map(|turn| {
            let mut content = Vec::new();
            if let Some(image) = &turn.image {
                content.push(json!({
                    "type": "image",
                    "source": {"type": "base64", "media_type": "image/png", "data": image},
                }));
            }
            if !turn.text.is_empty() || content.is_empty() {
                content.push(json!({"type": "text", "text": turn.text}));
            }
            let role = match turn.role {
                Role::User => "user",
                Role::Assistant => "assistant",
            };
            json!({"role": role, "content": content})
        })
        .collect();
    let mut body = json!({
        "model": model,
        "max_tokens": MAX_TOKENS,
        "stream": true,
        "messages": messages,
    });
    let system = prompt.instructions();
    if !system.is_empty() {
        body["system"] = json!(system);
    }
    body
}

pub fn http(model: &str, key: &str, prompt: &Prompt) -> Http {
    Http {
        url: URL.into(),
        headers: vec![
            format!("x-api-key: {key}"),
            format!("anthropic-version: {VERSION}"),
            "content-type: application/json".into(),
        ],
        body: Some(body(model, prompt).to_string()),
        secs: TEXT_SECS,
    }
}

/// Lo que trae una línea: el texto de `content_block_delta` (no lo que piensa) o el error.
pub fn piece(line: &str) -> Piece {
    let Some(v) = sse_data(line).and_then(|d| serde_json::from_str::<Value>(d).ok()) else {
        return Piece::Skip;
    };
    match v.get("type").and_then(Value::as_str) {
        Some("content_block_delta") => {
            let delta = &v["delta"];
            match (delta["type"].as_str(), delta["text"].as_str()) {
                (Some("text_delta"), Some(text)) => Piece::Text(text.into()),
                _ => Piece::Skip,
            }
        }
        Some("error") => Piece::Error(format!(
            "Anthropic contestó con un error: {}",
            v["error"]["message"].as_str().unwrap_or("sin detalle")
        )),
        _ => Piece::Skip,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::Turn;
    use crate::ai::testing::fixture_text;

    fn texts(fixture: &str) -> Vec<Piece> {
        fixture_text(fixture)
            .lines()
            .map(piece)
            .filter(|p| *p != Piece::Skip)
            .collect()
    }

    #[test]
    fn stream_yields_only_text() {
        assert_eq!(
            texts("anthropic-stream.sse"),
            [
                Piece::Text("¡Hola".into()),
                Piece::Text("! ¿En qué te ayudo?".into())
            ]
        );
        assert_eq!(
            texts("anthropic-overloaded.sse"),
            [Piece::Error(
                "Anthropic contestó con un error: Overloaded".into()
            )]
        );
    }

    #[test]
    fn body_has_system_image_and_turns() {
        let prompt = Prompt {
            system: "Sé breve.".into(),
            turns: vec![
                Turn {
                    role: Role::User,
                    text: "¿Qué es esto?".into(),
                    image: Some("QUJD".into()),
                },
                Turn {
                    role: Role::Assistant,
                    text: "Un gato.".into(),
                    image: None,
                },
            ],
            json: false,
        };
        assert_eq!(
            body("claude-sonnet-5-6", &prompt),
            json!({
                "model": "claude-sonnet-5-6",
                "max_tokens": 4096,
                "stream": true,
                "system": "Sé breve.",
                "messages": [
                    {"role": "user", "content": [
                        {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "QUJD"}},
                        {"type": "text", "text": "¿Qué es esto?"},
                    ]},
                    {"role": "assistant", "content": [{"type": "text", "text": "Un gato."}]},
                ],
            })
        );
        // Sin instrucciones no va `system`; con JSON, se pide en las instrucciones.
        let plain = body("m", &Prompt::text("", "hola"));
        assert!(plain.get("system").is_none(), "{plain}");
        let json_prompt = Prompt {
            json: true,
            ..Prompt::text("", "hola")
        };
        assert!(
            body("m", &json_prompt)["system"]
                .as_str()
                .unwrap()
                .contains("JSON")
        );
    }

    #[test]
    fn key_goes_in_a_header() {
        let http = http("m", "sk-ant-x", &Prompt::text("", "hola"));
        assert_eq!(http.url, URL);
        assert_eq!(
            http.headers,
            [
                "x-api-key: sk-ant-x",
                "anthropic-version: 2026-10-21",
                "content-type: application/json"
            ]
        );
        assert!(!http.body.unwrap().contains("sk-ant-x"));
    }
}
