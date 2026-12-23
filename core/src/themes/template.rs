//! Plantillas con la sintaxis de matugen: `{{ … }}` y `<* if … *>`. Lo que no se
//! entiende queda como está y se informa; una plantilla ajena nunca rompe nada.

use super::Pal;
use super::roles::{self, Variant};

/// Un pedazo de la plantilla.
enum Token<'a> {
    Text(&'a str),
    /// `{{ … }}`.
    Expr(&'a str),
    /// `<* … *>`; `alone` si en su renglón no hay nada más.
    Block {
        raw: &'a str,
        alone: bool,
    },
}

/// Qué hacer con un bloque.
#[derive(Clone, Copy)]
enum Block {
    /// Queda como está.
    Keep,
    If(bool),
    Else,
    Endif,
}

/// La plantilla llena y lo que no entendió (queda igual en el texto), sin repetidos.
pub fn render(tpl: &str, pal: &Pal) -> (String, Vec<String>) {
    let tokens = tokenize(tpl);
    let mut unknown = Vec::new();
    let blocks = pair(&tokens, pal, &mut unknown);
    let mut blocks = blocks.into_iter();
    let mut out = String::with_capacity(tpl.len());
    // Por cada `if` abierto, si la rama en la que estamos se escribe.
    let mut open: Vec<bool> = Vec::new();
    // Falta sacar el resto del renglón de un bloque que estaba solo.
    let mut eat_line = false;
    for token in tokens {
        let shown = open.iter().all(|&on| on);
        match token {
            Token::Text(mut text) => {
                if std::mem::take(&mut eat_line) {
                    text = text.split_once('\n').map_or("", |(_, rest)| rest);
                }
                if shown {
                    out.push_str(text);
                }
            }
            Token::Expr(raw) if shown => expr(raw, pal, &mut out, &mut unknown),
            Token::Expr(_) => {}
            Token::Block { raw, alone } => {
                match blocks.next().unwrap_or(Block::Keep) {
                    Block::Keep => {
                        if shown {
                            out.push_str(raw);
                        }
                        continue;
                    }
                    Block::If(on) => open.push(on),
                    Block::Else => {
                        if let Some(on) = open.last_mut() {
                            *on = !*on;
                        }
                    }
                    Block::Endif => {
                        open.pop();
                    }
                }
                if alone {
                    out.truncate(out.trim_end_matches([' ', '\t']).len());
                    eat_line = true;
                }
            }
        }
    }
    (out, unknown)
}

/// Parte la plantilla. Una expresión o un bloque se cierran en su renglón; si no,
/// son texto.
fn tokenize(tpl: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    // Desde dónde falta guardar texto y desde dónde falta mirar.
    let (mut done, mut from) = (0, 0);
    loop {
        let rest = &tpl[from..];
        let (start, close) = match (rest.find("{{"), rest.find("<*")) {
            (Some(e), Some(b)) if b < e => (from + b, "*>"),
            (Some(e), _) => (from + e, "}}"),
            (None, Some(b)) => (from + b, "*>"),
            (None, None) => break,
        };
        let line = tpl[start..].find('\n').map_or(tpl.len(), |i| start + i);
        let Some(len) = tpl[start + 2..line].find(close) else {
            from = start + 2;
            continue;
        };
        let end = start + 2 + len + 2;
        let (start, token) = if close == "}}" {
            // En `{{{x}}` la primera llave es texto.
            let start = start + tpl[start..end - 2].rfind("{{").unwrap_or(0);
            (start, Token::Expr(&tpl[start..end]))
        } else {
            let before = tpl[..start].rsplit('\n').next().unwrap_or("");
            let alone = before.trim().is_empty() && tpl[end..line].trim().is_empty();
            let raw = &tpl[start..end];
            (start, Token::Block { raw, alone })
        };
        tokens.push(Token::Text(&tpl[done..start]));
        tokens.push(token);
        (done, from) = (end, end);
    }
    tokens.push(Token::Text(&tpl[done..]));
    tokens
}

/// Lo de adentro de `{{ … }}` o `<* … *>`.
fn inner(raw: &str) -> &str {
    raw.get(2..raw.len().saturating_sub(2)).unwrap_or("").trim()
}

/// Empareja cada `if` entendido con su `else` y su `endif`. Lo que no se entiende o
/// no cierra queda como está, así no se pierde texto.
fn pair(tokens: &[Token], pal: &Pal, unknown: &mut Vec<String>) -> Vec<Block> {
    let bodies: Vec<&str> = tokens
        .iter()
        .filter_map(|token| match token {
            Token::Block { raw, .. } => Some(inner(raw)),
            _ => None,
        })
        .collect();
    let mut blocks = vec![Block::Keep; bodies.len()];
    // Cada `if` abierto: su lugar, lo que dio su condición y el lugar de su `else`.
    let mut open: Vec<(usize, Option<bool>, Option<usize>)> = Vec::new();
    // Los que quedan como están y hay que informar.
    let mut bad = Vec::new();
    for (i, body) in bodies.iter().enumerate() {
        let (word, rest) = body.split_once(char::is_whitespace).unwrap_or((body, ""));
        match word {
            "if" => open.push((i, condition(rest, pal), None)),
            "else" if rest.is_empty() => match open.last_mut() {
                Some((_, _, other @ None)) => *other = Some(i),
                _ => bad.push(i),
            },
            "endif" if rest.is_empty() => match open.pop() {
                Some((at, Some(on), other)) => {
                    blocks[at] = Block::If(on);
                    if let Some(other) = other {
                        blocks[other] = Block::Else;
                    }
                    blocks[i] = Block::Endif;
                }
                Some((at, None, _)) => bad.push(at),
                None => bad.push(i),
            },
            _ => bad.push(i),
        }
    }
    bad.extend(open.iter().map(|&(at, ..)| at));
    bad.sort_unstable();
    for i in bad {
        report(unknown, bodies[i]);
    }
    blocks
}

/// La condición de matugen, `[not] {{ is_dark_mode }}`. Smooty suma
/// `{{mode}} == "texto"` y `{{mode}} != "texto"`.
fn condition(text: &str, pal: &Pal) -> Option<bool> {
    let text = text.trim();
    let negated = text
        .strip_prefix("not")
        .filter(|rest| rest.starts_with(|c: char| c == '{' || c.is_whitespace()));
    if variable(negated.unwrap_or(text).trim_start()) == Some("is_dark_mode") {
        return Some(pal.dark != negated.is_some());
    }
    let (lhs, rhs, equal) = match text.split_once("==") {
        Some((lhs, rhs)) => (lhs, rhs, true),
        None => {
            let (lhs, rhs) = text.split_once("!=")?;
            (lhs, rhs, false)
        }
    };
    if variable(lhs.trim()) != Some("mode") {
        return None;
    }
    let rhs = rhs.trim();
    let quoted = |q: char| rhs.strip_prefix(q)?.strip_suffix(q);
    let value = quoted('"').or_else(|| quoted('\''))?;
    Some((value == mode(pal)) == equal)
}

/// El nombre de `{{ nombre }}`, si `text` es eso y nada más.
fn variable(text: &str) -> Option<&str> {
    Some(text.strip_prefix("{{")?.strip_suffix("}}")?.trim())
}

fn mode(pal: &Pal) -> &'static str {
    if pal.dark { "dark" } else { "light" }
}

/// Escribe el valor de `{{ … }}`, o la deja como está.
fn expr(raw: &str, pal: &Pal, out: &mut String, unknown: &mut Vec<String>) {
    let text = inner(raw);
    let (base, filtered) = match text.split_once('|') {
        Some((base, _)) => (base.trim_end(), true),
        None => (text, false),
    };
    match value(base, pal) {
        Some(value) => {
            out.push_str(&value);
            // El filtro no se aplica: se informa entero.
            if filtered {
                report(unknown, text);
            }
        }
        None => {
            out.push_str(raw);
            report(unknown, base);
        }
    }
}

/// `mode`, `is_dark_mode` o `colors.<rol>.<default|dark|light>.<formato>`.
fn value(path: &str, pal: &Pal) -> Option<String> {
    match path {
        "mode" => return Some(mode(pal).into()),
        "is_dark_mode" => return Some(pal.dark.to_string()),
        _ => {}
    }
    let mut parts = path.strip_prefix("colors.")?.split('.');
    let name = parts.next()?;
    let variant = match parts.next()? {
        "default" => Variant::Default,
        "dark" => Variant::Dark,
        "light" => Variant::Light,
        _ => return None,
    };
    let format = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let hex = roles::role(pal, name, variant)?;
    let digits = hex.strip_prefix('#')?;
    let channel = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    let (r, g, b) = (channel(0)?, channel(2)?, channel(4)?);
    Some(match format {
        "hex" => hex.clone(),
        "hex_stripped" => digits.into(),
        "rgb" => format!("rgb({r}, {g}, {b})"),
        "rgba" => format!("rgba({r}, {g}, {b}, 1)"),
        "red" => r.to_string(),
        "green" => g.to_string(),
        "blue" => b.to_string(),
        // Los colores de la paleta son opacos.
        "alpha" => "1".into(),
        "hex_alpha" => format!("#{r:02X}{g:02X}{b:02X}FF"),
        "hex_alpha_stripped" => format!("{r:02X}{g:02X}{b:02X}FF"),
        _ => {
            let (h, s, l) = hsl(r, g, b);
            match format {
                "hsl" => format!("hsl({h:.0}, {s:.0}%, {l:.0}%)"),
                "hsla" => format!("hsla({h:.0}, {s:.0}%, {l:.0}%, 1)"),
                // Sueltos van truncados, como en matugen.
                "hue" => (h as u32).to_string(),
                "saturation" => (s as u32).to_string(),
                "lightness" => (l as u32).to_string(),
                _ => return None,
            }
        }
    })
}

/// Tono en grados, saturación y luminosidad en %.
fn hsl(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let [r, g, b] = [r, g, b].map(|v| f64::from(v) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (sum, delta) = (max + min, max - min);
    let light = sum / 2.0;
    if delta == 0.0 {
        return (0.0, 0.0, light * 100.0);
    }
    let saturation = delta / if light > 0.5 { 2.0 - sum } else { sum };
    let hue = if max == r {
        (g - b) / delta + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    (hue * 60.0, saturation * 100.0, light * 100.0)
}

fn report(unknown: &mut Vec<String>, what: &str) {
    if !unknown.iter().any(|seen| seen == what) {
        unknown.push(what.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Style;

    fn pal(dark: bool) -> Pal {
        Pal::smooty(302.0, 0.14, Style::Vibrante, dark)
    }

    fn ok(tpl: &str, pal: &Pal) -> String {
        let (out, unknown) = render(tpl, pal);
        assert_eq!(unknown, Vec::<String>::new(), "{tpl}");
        out
    }

    #[test]
    fn light_variant() {
        let pal = pal(true);
        assert_eq!(ok("{{colors.primary.light.hex}}", &pal), pal.other["pri"]);
        assert_eq!(
            ok("{{colors.primary.default.hex}}", &pal),
            pal.colors["pri"]
        );
        assert_eq!(ok("{{ colors.primary.dark.hex }}", &pal), pal.colors["pri"]);
    }

    #[test]
    fn formats() {
        let mut pal = pal(true);
        pal.colors.insert("pri".into(), "#aabbcc".into());
        for (format, want) in [
            ("hex", "#aabbcc"),
            ("hex_stripped", "aabbcc"),
            ("rgb", "rgb(170, 187, 204)"),
            ("rgba", "rgba(170, 187, 204, 1)"),
            ("red", "170"),
            ("green", "187"),
            ("blue", "204"),
        ] {
            let tpl = format!("a {{{{colors.primary.default.{format}}}}} b");
            assert_eq!(ok(&tpl, &pal), format!("a {want} b"));
        }
        assert_eq!(ok("{{{colors.primary.default.red}}}", &pal), "{170}");
    }

    #[test]
    fn mode() {
        assert_eq!(ok("{{mode}}", &pal(true)), "dark");
        assert_eq!(ok("{{ mode }}", &pal(false)), "light");
    }

    #[test]
    fn if_else_on_mode() {
        let tpl = "a\n<* if {{mode}} == \"dark\" *>\nnoche\n<* else *>\ndía\n<* endif *>\nz\n";
        assert_eq!(ok(tpl, &pal(true)), "a\nnoche\nz\n");
        assert_eq!(ok(tpl, &pal(false)), "a\ndía\nz\n");
        let tpl = "x: <* if {{ mode }} != 'dark' *>claro<* endif *>;";
        assert_eq!(ok(tpl, &pal(true)), "x: ;");
        assert_eq!(ok(tpl, &pal(false)), "x: claro;");
    }

    #[test]
    fn nested_if() {
        let tpl = "<* if {{mode}} == \"dark\" *>\n  <* if {{mode}} != \"dark\" *>\n1\n  <* else *>\n2\n  <* endif *>\n<* else *>\n  <* if {{mode}} == \"light\" *>\n3\n  <* else *>\n4\n  <* endif *>\n<* endif *>\n";
        assert_eq!(ok(tpl, &pal(true)), "2\n");
        assert_eq!(ok(tpl, &pal(false)), "3\n");
    }

    #[test]
    fn matugen_if_on_is_dark_mode() {
        let tpl = "a\n<* if {{ is_dark_mode }} *>\nnoche\n<* else *>\ndía\n<* endif *>\nz\n";
        assert_eq!(ok(tpl, &pal(true)), "a\nnoche\nz\n");
        assert_eq!(ok(tpl, &pal(false)), "a\ndía\nz\n");
        let tpl = "x: <* if not {{is_dark_mode}} *>claro<* endif *>;";
        assert_eq!(ok(tpl, &pal(true)), "x: ;");
        assert_eq!(ok(tpl, &pal(false)), "x: claro;");
        let tpl = "<* if {{ is_dark_mode }} *>\n<* if not {{ is_dark_mode }} *>\n1\n<* else *>\n2\n<* endif *>\n<* else *>\n<* if not {{ is_dark_mode }} *>\n3\n<* else *>\n4\n<* endif *>\n<* endif *>\n";
        assert_eq!(ok(tpl, &pal(true)), "2\n");
        assert_eq!(ok(tpl, &pal(false)), "3\n");
        assert_eq!(ok("{{ is_dark_mode }}", &pal(true)), "true");
        assert_eq!(ok("{{is_dark_mode}}", &pal(false)), "false");
    }

    #[test]
    fn hsl_and_alpha_formats_match_matugen() {
        let mut pal = pal(true);
        for (hex, wants) in [
            (
                "#aabbcc",
                [
                    "hsl(210, 25%, 73%)",
                    "hsla(210, 25%, 73%, 1)",
                    "1",
                    "#AABBCCFF",
                    "AABBCCFF",
                ],
            ),
            (
                "#d6baff",
                [
                    "hsl(264, 100%, 86%)",
                    "hsla(264, 100%, 86%, 1)",
                    "1",
                    "#D6BAFFFF",
                    "D6BAFFFF",
                ],
            ),
        ] {
            pal.colors.insert("pri".into(), hex.into());
            let formats = ["hsl", "hsla", "alpha", "hex_alpha", "hex_alpha_stripped"];
            for (format, want) in formats.iter().zip(wants) {
                let tpl = format!("{{{{colors.primary.default.{format}}}}}");
                assert_eq!(ok(&tpl, &pal), want, "{hex} {format}");
            }
        }
        // Enteros truncados, como matugen (`hsl()` en cambio redondea: 268, 27, 44).
        for (hex, want) in [("#aabbcc", "210 25 73"), ("#6e528f", "267 27 44")] {
            pal.colors.insert("pri".into(), hex.into());
            let tpl = "{{colors.primary.default.hue}} {{colors.primary.default.saturation}} {{colors.primary.default.lightness}}";
            assert_eq!(ok(tpl, &pal), want, "{hex}");
        }
    }

    #[test]
    fn unknown_role_is_left_and_reported() {
        let tpl = "{{colors.foo.default.hex}}|{{colors.foo.default.hex}}";
        let (out, unknown) = render(tpl, &pal(true));
        assert_eq!(out, tpl);
        assert_eq!(unknown, ["colors.foo.default.hex"]);
    }

    #[test]
    fn unknown_expressions_are_left() {
        for expr in [
            "colors.primary.default.cmyk",
            "colors.primary.medium.hex",
            "colors.primary.default",
            "colors.primary.default.hex.x",
            "image",
            "",
        ] {
            let tpl = format!("a {{{{{expr}}}}} b");
            let (out, unknown) = render(&tpl, &pal(true));
            assert_eq!(out, tpl);
            assert_eq!(unknown, [expr]);
        }
    }

    #[test]
    fn filter_is_ignored_and_reported() {
        let pal = pal(true);
        let (out, unknown) = render("{{colors.primary.default.hex | set_alpha 0.5}}", &pal);
        assert_eq!(out, pal.colors["pri"]);
        assert_eq!(unknown, ["colors.primary.default.hex | set_alpha 0.5"]);
        let (out, unknown) = render("{{ image | basename }}", &pal);
        assert_eq!(out, "{{ image | basename }}");
        assert_eq!(unknown, ["image"]);
    }

    #[test]
    fn unknown_blocks_are_left_and_reported() {
        for cond in [
            "{{ loop.first }}",
            "not {{ mode }}",
            "{{ is_dark_mode }} == true",
            "not {{mode}} == \"dark\"",
            "is_dark_mode",
        ] {
            let tpl = format!("<* if {cond} *>\n{{{{mode}}}}\n<* else *>\nb\n<* endif *>\n");
            let (out, unknown) = render(&tpl, &pal(true));
            assert_eq!(out, tpl.replace("\n{{mode}}\n", "\ndark\n"));
            assert_eq!(unknown, [format!("if {cond}")]);
        }

        let tpl = "<* for name, value in colors *>\n{{name}}\n<* endfor *>\n";
        let (out, unknown) = render(tpl, &pal(true));
        assert_eq!(out, tpl);
        assert_eq!(unknown, ["for name, value in colors", "endfor", "name"]);
    }

    #[test]
    fn unbalanced_blocks_lose_nothing() {
        for (tpl, want) in [
            (
                "<* if {{mode}} == \"light\" *>\nqueda\n",
                "if {{mode}} == \"light\"",
            ),
            ("a\n<* endif *>\n", "endif"),
            ("a\n<* else *>\n", "else"),
        ] {
            let (out, unknown) = render(tpl, &pal(true));
            assert_eq!(out, tpl);
            assert_eq!(unknown, [want]);
        }
        let tpl = "<* if {{mode}} == \"dark\" *>a<* else *>b<* else *>c<* endif *>";
        let (out, unknown) = render(tpl, &pal(true));
        assert_eq!(out, "a");
        assert_eq!(unknown, ["else"]);
        assert_eq!(render(tpl, &pal(false)).0, "b<* else *>c");
    }

    #[test]
    fn broken_input_never_panics() {
        let pal = pal(true);
        for tpl in [
            "{{",
            "}}",
            "<*",
            "*>",
            "{{ñ",
            "<* ñ",
            "a { b {{ c\n d }} e",
            "<* if *>",
            "<* if {{mode}} == *>",
            "<* if {{mode}} == \" *>",
            "{{colors..default.hex}}",
            "{{ {{ }} }}",
            "<**>",
            "{{<*}}*>",
        ] {
            let (out, _) = render(tpl, &pal);
            assert!(!out.is_empty(), "{tpl}");
        }
        // Lo que no se cierra en su renglón es texto.
        assert_eq!(ok("a {{ b\n}} <* c\n*>", &pal), "a {{ b\n}} <* c\n*>");
    }
}
