//! Google Gemini: `streamGenerateContent` en partes (SSE) para el chat y
//! `generateContent` con salida de imagen para crear fondos. La clave va en el encabezado
//! `x-goog-api-key`, nunca en la dirección.

use serde_json::{Value, json};

use crate::ai::curl::Http;
use crate::ai::{IMAGE_SECS, Piece, Prompt, Role, TEXT_SECS, b64, models, sse_data};

pub const BASE: &str = "https://generativelanguage.googleapis.com/v1beta/models/";

/// Las proporciones que acepta al crear imágenes.
const RATIOS: [(u32, u32); 10] = [
    (1, 1),
    (2, 3),
    (3, 2),
    (3, 4),
    (4, 3),
    (4, 5),
    (5, 4),
    (9, 16),
    (16, 9),
    (21, 9),
];

fn headers(key: &str) -> Vec<String> {
    vec![
        format!("x-goog-api-key: {key}"),
        "Content-Type: application/json".into(),
    ]
}

pub fn body(prompt: &Prompt) -> Value {
    let contents: Vec<Value> = prompt
        .turns
        .iter()
        .map(|turn| {
            let mut parts = Vec::new();
            if !turn.text.is_empty() || turn.image.is_none() {
                parts.push(json!({"text": turn.text}));
            }
            if let Some(image) = &turn.image {
                parts.push(json!({"inline_data": {"mime_type": "image/png", "data": image}}));
            }
            let role = match turn.role {
                Role::User => "user",
                Role::Assistant => "model",
            };
            json!({"role": role, "parts": parts})
        })
        .collect();
    let mut body = json!({ "contents": contents });
    let system = prompt.instructions();
    if !system.is_empty() {
        body["systemInstruction"] = json!({"parts": [{"text": system}]});
    }
    if prompt.json {
        body["generationConfig"] = json!({"responseMimeType": "application/json"});
    }
    body
}

/// El modelo va en la dirección: `safe_model` ya lo miró, y acá no puede tener `/`.
pub fn http(model: &str, key: &str, prompt: &Prompt) -> Http {
    let model = model.replace('/', "");
    Http {
        url: format!("{BASE}{model}:streamGenerateContent?alt=sse"),
        headers: headers(key),
        body: Some(body(prompt).to_string()),
        secs: TEXT_SECS,
    }
}

/// El texto de los `parts` del primer candidato, sin lo que piensa.
fn text_of(v: &Value) -> String {
    v["candidates"][0]["content"]["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|part| part["thought"].as_bool() != Some(true))
        .filter_map(|part| part["text"].as_str())
        .collect()
}

pub fn piece(line: &str) -> Piece {
    let Some(v) = sse_data(line).and_then(|d| serde_json::from_str::<Value>(d).ok()) else {
        return Piece::Skip;
    };
    if let Some(msg) = v["error"]["message"].as_str() {
        return Piece::Error(format!("Google Gemini contestó con un error: {msg}"));
    }
    if let Some(reason) = v["promptFeedback"]["blockReason"].as_str() {
        return Piece::Error(format!("Google Gemini no quiso contestar ({reason})."));
    }
    match text_of(&v) {
        text if text.is_empty() => Piece::Skip,
        text => Piece::Text(text),
    }
}

/// La proporción más parecida a `w × h` de las que acepta.
pub fn aspect(w: u32, h: u32) -> String {
    let want = (f64::from(w.max(1)) / f64::from(h.max(1))).ln();
    let (a, b) = RATIOS
        .iter()
        .min_by(|x, y| {
            let d = |&&(a, b): &&(u32, u32)| (want - (f64::from(a) / f64::from(b)).ln()).abs();
            d(x).total_cmp(&d(y))
        })
        .copied()
        .unwrap_or((16, 9));
    format!("{a}:{b}")
}

/// El tamaño que se le pide para un lado más largo de `side` píxeles.
pub fn image_size(side: u32) -> &'static str {
    match side {
        0..=1024 => "1K",
        1025..=2048 => "2K",
        _ => "4K",
    }
}

/// Un pedido de una imagen (Gemini devuelve una por pedido).
pub fn image_http(key: &str, prompt: &str, w: u32, h: u32) -> Http {
    Http {
        url: format!("{BASE}{}:generateContent", models::GEMINI_IMAGE),
        headers: headers(key),
        body: Some(
            json!({
                "contents": [{"role": "user", "parts": [{"text": prompt}]}],
                "generationConfig": {
                    "responseModalities": ["IMAGE"],
                    "imageConfig": {"aspectRatio": aspect(w, h), "imageSize": image_size(w.max(h))},
                },
            })
            .to_string(),
        ),
        secs: IMAGE_SECS,
    }
}

/// La imagen de una respuesta de `generateContent`.
pub fn parse_image(body: &str) -> Result<Vec<u8>, String> {
    let v: Value = serde_json::from_str(body.trim())
        .map_err(|_| "No se entendió la respuesta de Google Gemini.")?;
    if let Some(reason) = v["promptFeedback"]["blockReason"].as_str() {
        return Err(format!(
            "Google Gemini no quiso crear la imagen ({reason})."
        ));
    }
    v["candidates"][0]["content"]["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|part| {
            let data = part.get("inlineData").or_else(|| part.get("inline_data"))?;
            b64::decode(data["data"].as_str()?)
        })
        .ok_or_else(|| "Google Gemini no devolvió ninguna imagen.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::Turn;
    use crate::ai::testing::fixture_text;

    fn pieces(fixture: &str) -> Vec<Piece> {
        fixture_text(fixture)
            .lines()
            .map(piece)
            .filter(|p| *p != Piece::Skip)
            .collect()
    }

    #[test]
    fn stream_skips_thoughts() {
        assert_eq!(
            pieces("gemini-stream.sse"),
            [
                Piece::Text("¡Hola".into()),
                Piece::Text("! ¿En qué te ayudo?".into())
            ]
        );
        assert_eq!(
            pieces("gemini-blocked.sse"),
            [Piece::Error(
                "Google Gemini no quiso contestar (SAFETY).".into()
            )]
        );
    }

    #[test]
    fn request_shape() {
        let prompt = Prompt {
            system: "Sé breve.".into(),
            turns: vec![
                Turn {
                    role: Role::User,
                    text: "hola".into(),
                    image: Some("QUJD".into()),
                },
                Turn {
                    role: Role::Assistant,
                    text: "¡Hola!".into(),
                    image: None,
                },
            ],
            json: true,
        };
        let http = http("gemini-4-neon", "AIza-x", &prompt);
        assert_eq!(
            http.url,
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-4-neon:streamGenerateContent?alt=sse"
        );
        assert_eq!(http.headers[0], "x-goog-api-key: AIza-x");
        let body: Value = serde_json::from_str(http.body.as_deref().unwrap()).unwrap();
        assert_eq!(
            body["contents"],
            json!([
                {"role": "user", "parts": [{"text": "hola"}, {"inline_data": {"mime_type": "image/png", "data": "QUJD"}}]},
                {"role": "model", "parts": [{"text": "¡Hola!"}]},
            ])
        );
        assert!(
            body["systemInstruction"]["parts"][0]["text"]
                .as_str()
                .unwrap()
                .starts_with("Sé breve.")
        );
        assert_eq!(
            body["generationConfig"]["responseMimeType"],
            "application/json"
        );
        assert!(!http.url.contains("AIza") && !http.body.unwrap().contains("AIza"));
    }

    #[test]
    fn error_bodies_are_read() {
        assert_eq!(
            crate::ai::error_message(&fixture_text("gemini-400.json")).as_deref(),
            Some("API key not valid. Please pass a valid API key.")
        );
    }

    #[test]
    fn images() {
        assert_eq!(aspect(3840, 2160), "16:9");
        assert_eq!(aspect(2560, 1080), "21:9");
        assert_eq!(aspect(1080, 1920), "9:16");
        assert_eq!(aspect(1000, 1000), "1:1");
        assert_eq!(image_size(3840), "4K");
        assert_eq!(image_size(1920), "2K");
        assert_eq!(image_size(800), "1K");
        let http = image_http("AIza-x", "un faro", 3840, 2160);
        assert_eq!(
            http.url,
            format!("{BASE}gemini-nano-banana-2.1:generateContent")
        );
        let body: Value = serde_json::from_str(http.body.as_deref().unwrap()).unwrap();
        assert_eq!(
            body["generationConfig"]["responseModalities"],
            json!(["IMAGE"])
        );
        assert_eq!(
            body["generationConfig"]["imageConfig"],
            json!({"aspectRatio": "16:9", "imageSize": "4K"})
        );
        let png = parse_image(&fixture_text("gemini-image.json")).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        assert!(parse_image(r#"{"candidates":[{"content":{"parts":[{"text":"no"}]}}]}"#).is_err());
    }
}
