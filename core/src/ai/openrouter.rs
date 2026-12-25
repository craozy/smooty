//! OpenRouter: la misma forma de chat que OpenAI (`/api/v1/chat/completions`), con sus
//! comentarios de espera (`: OPENROUTER PROCESSING`) y errores a mitad de camino.

use crate::ai::curl::Http;
use crate::ai::{Prompt, TEXT_SECS, openai};

pub const URL: &str = "https://openrouter.ai/api/v1/chat/completions";

/// Sin los encabezados opcionales de atribución: no se le cuenta a nadie quién pregunta.
pub fn http(model: &str, key: &str, prompt: &Prompt) -> Http {
    Http {
        url: URL.into(),
        headers: openai::bearer(key),
        body: Some(openai::body(model, prompt).to_string()),
        secs: TEXT_SECS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::Piece;
    use crate::ai::testing::fixture_text;

    fn pieces(fixture: &str) -> Vec<Piece> {
        fixture_text(fixture)
            .lines()
            .map(|line| openai::piece(line, "OpenRouter"))
            .filter(|p| *p != Piece::Skip)
            .collect()
    }

    #[test]
    fn comments_are_skipped_and_errors_reported() {
        assert_eq!(
            pieces("openrouter-stream.sse"),
            [
                Piece::Text("¡Hola".into()),
                Piece::Text("! ¿En qué te ayudo?".into())
            ]
        );
        assert_eq!(
            pieces("openrouter-midstream-error.sse"),
            [Piece::Error(
                "OpenRouter contestó con un error: Provider disconnected unexpectedly".into()
            )]
        );
    }

    #[test]
    fn request_has_no_attribution_headers() {
        let http = http(
            "anthropic/claude-sonnet-5.6",
            "sk-or-x",
            &Prompt::text("", "hola"),
        );
        assert_eq!(http.url, URL);
        assert_eq!(
            http.headers,
            [
                "Authorization: Bearer sk-or-x",
                "Content-Type: application/json"
            ]
        );
        assert!(
            http.body
                .unwrap()
                .contains("\"model\":\"anthropic/claude-sonnet-5.6\"")
        );
    }
}
