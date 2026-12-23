//! La paleta calculada por matugen.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{Pal, roles};
use crate::color::{self, Style};
use crate::sys::cmd;

/// Cuánto se espera a matugen, contando el segundo intento si lo hay.
const TIMEOUT: Duration = Duration::from_secs(20);

/// La opción de matugen 4 para elegir el color de origen.
const SOURCE_COLOR: &str = "--source-color-index";

/// El esquema de matugen que corresponde a cada estilo.
pub fn scheme(style: Style) -> &'static str {
    match style {
        Style::Sobrio => "scheme-neutral",
        Style::Vibrante => "scheme-tonal-spot",
        Style::Intenso => "scheme-vibrant",
    }
}

/// Los argumentos para pedir los colores de `path` sin que escriba nada.
pub fn args(path: &str, dark: bool, style: Style) -> Vec<String> {
    let mode = if dark { "dark" } else { "light" };
    [
        "image",
        path,
        "--json",
        "hex",
        "-m",
        mode,
        "-t",
        scheme(style),
        "--dry-run",
    ]
    .map(String::from)
    .to_vec()
}

/// `#rrggbb` en minúsculas, de un texto o de `{"color": texto}` (matugen 4).
fn hex_color(value: &Value) -> Option<String> {
    let text = value.as_str().or_else(|| value.get("color")?.as_str())?;
    let digits = text.strip_prefix('#')?;
    let valid = digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit());
    valid.then(|| text.to_ascii_lowercase())
}

/// Rol → (oscuro, claro), de cualquiera de las dos formas de la respuesta:
/// `colors.<modo>.<rol>` (matugen 2) o `colors.<rol>.<modo>` (3 y 4). Si un rol viene
/// en un solo modo, vale para los dos. `None` si no hay ningún color.
pub fn parse(json: &str) -> Option<BTreeMap<String, (String, String)>> {
    let json: Value = serde_json::from_str(json).ok()?;
    let colors = json.get("colors")?.as_object()?;
    let by_mode = colors.contains_key("dark") || colors.contains_key("light");
    let names: Vec<&String> = if by_mode {
        ["dark", "light"]
            .iter()
            .filter_map(|mode| colors.get(*mode)?.as_object())
            .flat_map(|roles| roles.keys())
            .collect()
    } else {
        colors.keys().collect()
    };
    let color = |name: &str, mode: &str| {
        let (first, second) = if by_mode { (mode, name) } else { (name, mode) };
        hex_color(colors.get(first)?.get(second)?)
    };
    let found: BTreeMap<_, _> = names
        .into_iter()
        .filter_map(|name| {
            let (dark, light) = (color(name, "dark"), color(name, "light"));
            let pair = (dark.clone().or_else(|| light.clone())?, light.or(dark)?);
            Some((name.clone(), pair))
        })
        .collect();
    (!found.is_empty()).then_some(found)
}

/// El motivo que da matugen en su error, sin colores de terminal ni la traza.
fn reason(stderr: &str) -> String {
    let mut plain = String::new();
    let mut chars = stderr.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            // Secuencia ANSI: termina en la primera letra.
            chars.find(char::is_ascii_alphabetic);
        } else {
            plain.push(c);
        }
    }
    let lines: Vec<&str> = plain
        .lines()
        .map(str::trim)
        .take_while(|line| !line.starts_with("Location:") && !line.starts_with("Backtrace"))
        // Sin el número de la causa (`0: …`); otros números son parte del texto.
        .map(|line| match line.split_once(':') {
            Some((n, rest)) if n.bytes().all(|b| b.is_ascii_digit()) => rest.trim(),
            _ => line,
        })
        .filter(|line| !line.is_empty() && *line != "Error:")
        .collect();
    lines.join(": ").chars().take(200).collect()
}

/// Corre matugen hasta `deadline`; `limit` es el plazo entero, para el mensaje.
fn run(bin: &Path, args: &[String], deadline: Instant, limit: Duration) -> Result<String, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let left = deadline.saturating_duration_since(Instant::now());
    cmd::run(bin, &args, left).map_err(|e| match e.kind() {
        ErrorKind::TimedOut => format!("tardó más de {} ms", limit.as_millis()),
        _ => e.to_string(),
    })
}

/// Corre matugen con la imagen `path`; `which` busca el programa.
pub fn palette(
    path: &str,
    style: Style,
    dark: bool,
    which: &dyn Fn(&str) -> Option<PathBuf>,
) -> Result<Pal, String> {
    palette_within(path, style, dark, which, TIMEOUT)
}

/// [`palette`] con el plazo que se le dé.
fn palette_within(
    path: &str,
    style: Style,
    dark: bool,
    which: &dyn Fn(&str) -> Option<PathBuf>,
    limit: Duration,
) -> Result<Pal, String> {
    let bin = which("matugen").ok_or("no está instalado matugen")?;
    let deadline = Instant::now() + limit;
    let mut args = args(path, dark, style);
    // Desde matugen 4, si la imagen tiene varios colores de origen hay que decir
    // cuál (el 0 es el más presente). Se pide de entrada, así no procesa la imagen
    // dos veces; las versiones anteriores rechazan la opción al instante.
    let without = args.len();
    args.extend([SOURCE_COLOR.into(), "0".into()]);
    let mut out = run(&bin, &args, deadline, limit);
    if out.as_ref().is_err_and(|e| e.contains(SOURCE_COLOR)) {
        args.truncate(without);
        out = run(&bin, &args, deadline, limit);
    }
    let found = parse(&out.map_err(|e| reason(&e))?).ok_or("no entendí su respuesta")?;

    let side = |dark: bool| {
        let roles = found
            .iter()
            .map(|(name, (d, l))| (name.clone(), if dark { d } else { l }.clone()))
            .collect();
        roles::from_matugen(&roles)
    };
    let (colors, other) = (side(dark), side(!dark));
    if colors.len() < roles::MAP.len() {
        return Err("le faltan colores a su respuesta".into());
    }
    // La semilla, para los roles que matugen no traiga.
    let seed = found.get("source_color").or_else(|| found.get("primary"));
    let seed = seed.and_then(|(d, _)| u32::from_str_radix(d.strip_prefix('#')?, 16).ok());
    let [_, r, g, b] = seed.unwrap_or_default().to_be_bytes();
    let (_, chroma, hue) = color::oklch(r, g, b);
    Ok(Pal {
        dark,
        hue,
        chroma,
        style,
        colors,
        other,
        roles: Some(found),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    const V2: &str = include_str!("../../tests/fixtures/matugen/v2.json");
    const V3: &str = include_str!("../../tests/fixtures/matugen/v3.json");

    /// Un `matugen` de mentira que corre `script`.
    fn fake(script: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("matugen");
        fs::write(&bin, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
        (dir, bin)
    }

    fn run(bin: &Path, dark: bool) -> Result<Pal, String> {
        palette("/f.jpg", Style::Sobrio, dark, &|_| Some(bin.to_path_buf()))
    }

    fn v3_path() -> String {
        format!(
            "{}/tests/fixtures/matugen/v3.json",
            env!("CARGO_MANIFEST_DIR")
        )
    }

    #[test]
    fn scheme_by_style() {
        assert_eq!(scheme(Style::Sobrio), "scheme-neutral");
        assert_eq!(scheme(Style::Vibrante), "scheme-tonal-spot");
        assert_eq!(scheme(Style::Intenso), "scheme-vibrant");
        assert_eq!(
            args("/f.jpg", false, Style::Intenso),
            [
                "image",
                "/f.jpg",
                "--json",
                "hex",
                "-m",
                "light",
                "-t",
                "scheme-vibrant",
                "--dry-run"
            ]
        );
        assert_eq!(args("/f.jpg", true, Style::Intenso)[5], "dark");
    }

    #[test]
    fn parse_v2_and_v3() {
        let (v2, v3) = (parse(V2).unwrap(), parse(V3).unwrap());
        let primary = ("#d6baff".to_string(), "#6e528f".to_string());
        assert_eq!(v2["primary"], primary);
        assert_eq!(v3["primary"], primary);
        assert_eq!(v2, v3);
        // En v2 `source_color` viene solo en claro.
        assert_eq!(v2["source_color"].0, "#7b5ea7");
    }

    #[test]
    fn parse_v4() {
        let json =
            r##"{"colors":{"primary":{"dark":{"color":"#D6BAFF"},"light":{"color":"#6e528f"}}}}"##;
        assert_eq!(
            parse(json).unwrap()["primary"],
            ("#d6baff".to_string(), "#6e528f".to_string())
        );
    }

    #[test]
    fn parse_rejects_what_it_does_not_understand() {
        for json in [
            "",
            "hola",
            "[]",
            "{}",
            r#"{"colors":{}}"#,
            r#"{"colors":{"primary":{"dark":"rojo","light":"ñññ"}}}"#,
            r#"{"colors":{"dark":5,"light":[]}}"#,
        ] {
            assert_eq!(parse(json), None, "{json}");
        }
    }

    #[test]
    fn palette_takes_both_modes_from_matugen() {
        let (_dir, bin) = fake(&format!("cat '{}'", v3_path()));
        let pal = run(&bin, false).unwrap();
        assert_eq!((pal.dark, pal.style), (false, Style::Sobrio));
        assert_eq!(pal.colors["pri"], "#6e528f");
        assert_eq!(pal.other["pri"], "#d6baff");
        assert_eq!(pal.colors.len(), 12);
        assert_eq!(pal.roles, parse(V3));
        let (_, chroma, hue) = color::oklch(0x7b, 0x5e, 0xa7);
        assert_eq!((pal.hue, pal.chroma), (hue, chroma));
        assert_eq!(run(&bin, true).unwrap().colors["pri"], "#d6baff");
    }

    #[test]
    fn missing_matugen_is_error() {
        let err = palette("/f.jpg", Style::Sobrio, true, &|_| None).unwrap_err();
        assert_eq!(err, "no está instalado matugen");
    }

    #[test]
    fn picks_first_source_color_up_front() {
        // matugen 4 pide elegir el color de origen y sin terminal falla.
        let (_dir, bin) = fake(&format!(
            "case \"$*\" in *'--source-color-index 0') cat '{}';; *) echo 'Use --prefer=PREFERENCE' >&2; exit 1;; esac",
            v3_path()
        ));
        assert_eq!(run(&bin, true).unwrap().colors["pri"], "#d6baff");
    }

    #[test]
    fn old_matugen_runs_without_the_source_color_option() {
        let (_dir, bin) = fake(&format!(
            "case \"$*\" in *--source-color-index*) echo \"error: unexpected argument '--source-color-index' found\" >&2; exit 2;; *) cat '{}';; esac",
            v3_path()
        ));
        assert_eq!(run(&bin, true).unwrap().colors["pri"], "#d6baff");
    }

    #[test]
    fn both_runs_share_one_deadline() {
        let limit = Duration::from_millis(900);
        let timed = |script: &str| {
            let (_dir, bin) = fake(script);
            let start = Instant::now();
            let which = |_: &str| Some(bin.clone());
            let err = palette_within("/f.jpg", Style::Sobrio, true, &which, limit).unwrap_err();
            assert!(
                start.elapsed() < Duration::from_millis(1400),
                "{:?}",
                start.elapsed()
            );
            err
        };
        assert_eq!(timed("exec sleep 5"), "tardó más de 900 ms");
        // El primer intento gasta parte del plazo: al segundo le queda el resto.
        assert_eq!(
            timed(
                "case \"$*\" in *--source-color-index*) sleep 0.7; echo '--source-color-index' >&2; exit 2;; *) exec sleep 5;; esac"
            ),
            "tardó más de 900 ms"
        );
    }

    #[test]
    fn failures_are_short_messages() {
        let (_dir, bin) = fake(
            "printf 'Error: \\n   0: \\033[91mno se pudo abrir\\033[0m\\n   1: no existe\\n\\nLocation:\\n   src/x.rs:1\\n' >&2; exit 1",
        );
        assert_eq!(run(&bin, true).unwrap_err(), "no se pudo abrir: no existe");
        let (_dir, bin) = fake("echo '0: 4 colores, 2: mal' >&2; exit 1");
        assert_eq!(run(&bin, true).unwrap_err(), "4 colores, 2: mal");
        let (_dir, bin) = fake("echo '4 colores' >&2; exit 1");
        assert_eq!(run(&bin, true).unwrap_err(), "4 colores");
        let (_dir, bin) = fake("echo '{}'");
        assert_eq!(run(&bin, true).unwrap_err(), "no entendí su respuesta");
        let (_dir, bin) = fake(r##"echo '{"colors":{"primary":{"dark":"#000000"}}}'"##);
        assert_eq!(
            run(&bin, true).unwrap_err(),
            "le faltan colores a su respuesta"
        );
    }
}
