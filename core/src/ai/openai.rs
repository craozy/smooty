//! OpenAI: Chat Completions en partes (SSE) y la creación de imágenes
//! (`/v1/images/generations`). OpenRouter usa la misma forma de chat.

use serde_json::{Value, json};

use crate::ai::curl::Http;
use crate::ai::{IMAGE_SECS, Piece, Prompt, Role, TEXT_SECS, b64, models, sse_data};

pub const URL: &str = "https://api.openai.com/v1/chat/completions";
pub const IMAGES_URL: &str = "https://api.openai.com/v1/images/generations";

/// Los mensajes en la forma de Chat Completions: texto solo, o partes con la imagen.
pub fn messages(prompt: &Prompt) -> Vec<Value> {
    let mut out = Vec::new();
    let system = prompt.instructions();
    if !system.is_empty() {
        out.push(json!({"role": "system", "content": system}));
    }
    for turn in &prompt.turns {
        let role = match turn.role {
            Role::User => "user",
            Role::Assistant => "assistant",
        };
        let content = match &turn.image {
            None => json!(turn.text),
            Some(image) => json!([
                {"type": "text", "text": turn.text},
                {"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{image}")}},
            ]),
        };
        out.push(json!({"role": role, "content": content}));
    }
    out
}

/// El cuerpo de un pedido de chat (también el de OpenRouter).
pub fn body(model: &str, prompt: &Prompt) -> Value {
    let mut body = json!({
        "model": model,
        "stream": true,
        "messages": messages(prompt),
    });
    if prompt.json {
        body["response_format"] = json!({"type": "json_object"});
    }
    body
}

pub(crate) fn bearer(key: &str) -> Vec<String> {
    vec![
        format!("Authorization: Bearer {key}"),
        "Content-Type: application/json".into(),
    ]
}

pub fn http(model: &str, key: &str, prompt: &Prompt) -> Http {
    Http {
        url: URL.into(),
        headers: bearer(key),
        body: Some(body(model, prompt).to_string()),
        secs: TEXT_SECS,
    }
}

/// Lo que trae una línea: el texto de `choices[0].delta.content`, o el `error` que
/// OpenRouter manda a mitad de camino (`who` es quién contesta).
pub fn piece(line: &str, who: &str) -> Piece {
    let Some(data) = sse_data(line) else {
        return Piece::Skip;
    };
    let Ok(v) = serde_json::from_str::<Value>(data) else {
        return Piece::Skip;
    };
    if let Some(error) = v.get("error") {
        let msg = error["message"].as_str().unwrap_or("sin detalle");
        return Piece::Error(format!("{who} contestó con un error: {msg}"));
    }
    match v["choices"][0]["delta"]["content"].as_str() {
        Some(text) if !text.is_empty() => Piece::Text(text.into()),
        _ => Piece::Skip,
    }
}

/// El tamaño que se le pide para un fondo de `w × h`: con la misma forma (entre 1:3 y 3:1),
/// lados múltiplos de 16 de hasta 3840 y entre 655.360 y 8.294.400 píxeles.
pub fn image_size(w: u32, h: u32) -> (u32, u32) {
    let (w, h) = (f64::from(w.max(1)), f64::from(h.max(1)));
    let ratio = (w / h).clamp(1.0 / 3.0, 3.0);
    let (w, h) = if ratio >= 1.0 {
        (h * ratio, h)
    } else {
        (w, w / ratio)
    };
    let mut scale = (3840.0 / w.max(h)).min((8_294_400.0 / (w * h)).sqrt());
    scale = scale.min(1.0).max((655_360.0 / (w * h)).sqrt());
    let side = |x: f64| ((x * scale / 16.0).floor() as u32 * 16).clamp(16, 3840);
    let (mut sw, mut sh) = (side(w), side(h));
    // Redondear cada lado por separado puede pasarse de 3:1.
    sw = sw.min(sh * 3 / 16 * 16);
    sh = sh.min(sw * 3 / 16 * 16);
    // Al bajar a múltiplos de 16 puede quedar por debajo del mínimo.
    while sw * sh < 655_360 {
        if sw <= sh {
            sw += 16;
        } else {
            sh += 16;
        }
    }
    (sw, sh)
}

pub fn image_http(key: &str, prompt: &str, w: u32, h: u32, n: u32) -> Http {
    let (sw, sh) = image_size(w, h);
    Http {
        url: IMAGES_URL.into(),
        headers: bearer(key),
        body: Some(
            json!({
                "model": models::OPENAI_IMAGE,
                "prompt": prompt,
                "n": n,
                "size": format!("{sw}x{sh}"),
                "output_format": "png",
            })
            .to_string(),
        ),
        secs: IMAGE_SECS,
    }
}

/// Las imágenes (PNG) de una respuesta de `/v1/images/generations`.
pub fn parse_images(body: &str) -> Result<Vec<Vec<u8>>, String> {
    let v: Value =
        serde_json::from_str(body.trim()).map_err(|_| "No se entendió la respuesta de OpenAI.")?;
    let images: Vec<Vec<u8>> = v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| b64::decode(item["b64_json"].as_str()?))
        .collect();
    if images.is_empty() {
        return Err("OpenAI no devolvió ninguna imagen.".into());
    }
    Ok(images)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::Turn;
    use crate::ai::testing::fixture_text;

    #[test]
    fn stream_yields_text_until_done() {
        let pieces: Vec<Piece> = fixture_text("openai-stream.sse")
            .lines()
            .map(|line| piece(line, "OpenAI"))
            .filter(|p| *p != Piece::Skip)
            .collect();
        assert_eq!(
            pieces,
            [
                Piece::Text("¡Hola".into()),
                Piece::Text("! ¿En qué te ayudo?".into())
            ]
        );
    }

    #[test]
    fn body_uses_parts_only_with_an_image() {
        let prompt = Prompt {
            system: "Sé breve.".into(),
            turns: vec![
                Turn {
                    role: Role::User,
                    text: "hola".into(),
                    image: None,
                },
                Turn {
                    role: Role::User,
                    text: "¿y esto?".into(),
                    image: Some("QUJD".into()),
                },
            ],
            json: true,
        };
        let body = body("gpt-6.2-sol", &prompt);
        assert_eq!(body["model"], "gpt-6.2-sol");
        assert_eq!(body["stream"], true);
        assert_eq!(body["response_format"], json!({"type": "json_object"}));
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages[0]["role"], "system");
        assert!(messages[0]["content"].as_str().unwrap().contains("JSON"));
        assert_eq!(messages[1], json!({"role": "user", "content": "hola"}));
        assert_eq!(
            messages[2]["content"][1],
            json!({"type": "image_url", "image_url": {"url": "data:image/png;base64,QUJD"}})
        );
        let http = http("m", "sk-x", &prompt);
        assert_eq!(http.headers[0], "Authorization: Bearer sk-x");
        assert!(!http.body.unwrap().contains("sk-x"));
    }

    #[test]
    fn image_sizes_follow_the_api_limits() {
        assert_eq!(image_size(3840, 2160), (3840, 2160));
        assert_eq!(image_size(7680, 4320), (3840, 2160));
        assert_eq!(image_size(2560, 1440), (2560, 1440));
        assert_eq!(image_size(1920, 1080), (1920, 1072));
        // Muy chico: se agranda hasta el mínimo de píxeles.
        let (w, h) = image_size(320, 180);
        assert!(w * h >= 655_360 && w % 16 == 0 && h % 16 == 0, "{w}x{h}");
        // Muy angosto: se queda en 3:1.
        let (w, h) = image_size(5120, 1080);
        assert!(w <= 3 * h && w <= 3840, "{w}x{h}");
        // Vertical.
        let (w, h) = image_size(2160, 3840);
        assert_eq!((w, h), (2160, 3840));
    }

    #[test]
    fn images_come_back_as_png() {
        let images = parse_images(&fixture_text("openai-image.json")).unwrap();
        assert_eq!(images.len(), 2);
        assert!(images.iter().all(|i| i.starts_with(b"\x89PNG")));
        assert!(parse_images(r#"{"data":[]}"#).is_err());
        let http = image_http("sk-x", "un faro", 3840, 2160, 4);
        let body: Value = serde_json::from_str(http.body.as_deref().unwrap()).unwrap();
        assert_eq!(body["model"], models::OPENAI_IMAGE);
        assert_eq!(body["size"], "3840x2160");
        assert_eq!(body["n"], 4);
        assert_eq!(http.secs, 180);
    }
}
