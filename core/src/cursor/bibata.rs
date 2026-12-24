//! Los dibujos de Bibata Modern (github.com/ful1e5/Bibata_Cursor, GPL-3.0). No vienen con
//! Smooty: se bajan una vez, en una versión fija que se verifica, y quedan en el caché.
//!
//! Qué dibujos se cambian, los nombres que faltan y el aro de espera son de lucid
//! (github.com/Sn3akyy1/lucid, `lucidprefs/cursortheme.py`, MIT).

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

use crate::sys::{cmd, files};

const URL: &str = "https://github.com/ful1e5/Bibata_Cursor/archive/refs/tags/v2.0.7.tar.gz";
/// El sha256 de lo que se usa del paquete, no del paquete: GitHub puede volver a comprimirlo.
const SHA256: &str = "ebea0d624f95fab9a5681608b3494b417e35abff73852dada553482243442b14";
/// El nombre del paquete en el caché.
const CACHE: &str = "bibata-2.0.7.tar.gz";
const DOWNLOAD: Duration = Duration::from_secs(60);
const CONFIG: &str = "configs/normal/x.build.toml";
/// Lo más que puede pesar un archivo del paquete (el mayor pesa unos 60 KB).
const MAX_FILE: u64 = 2 << 20;

/// El lado de la grilla de los dibujos.
pub const GRID: f64 = 256.0;
const OPEN: &str = r#"<svg width="256" height="256" viewBox="0 0 256 256" fill="none" xmlns="http://www.w3.org/2000/svg">"#;

/// El cursor de texto: una línea redondeada en lugar de la de Bibata.
const TEXT: &str = r##"<rect x="116" y="26" width="24" height="204" rx="12" fill="#00FF00" stroke="#0000FF" stroke-width="17" paint-order="stroke"/></svg>"##;
const VERTICAL_TEXT: &str = r##"<rect x="26" y="116" width="204" height="24" rx="12" fill="#00FF00" stroke="#0000FF" stroke-width="17" paint-order="stroke"/></svg>"##;

const SPIN_FRAMES: usize = 48;
const SPIN_DELAY: u32 = 30;

/// Nombres de CSS que los enlaces de Bibata no traen, y el dibujo que los contesta.
const CSS: [(&str, &[&str]); 27] = [
    ("left_ptr", &["default", "arrow", "top_left_arrow"]),
    ("left_ptr_watch", &["progress", "half-busy"]),
    ("question_arrow", &["help", "whats_this", "left_ptr_help"]),
    ("hand2", &["pointer", "pointing_hand", "hand"]),
    ("hand1", &["grab", "openhand"]),
    ("grabbing", &["closedhand"]),
    ("crossed_circle", &["not-allowed", "forbidden"]),
    ("dnd_no_drop", &["no-drop", "dnd-no-drop"]),
    ("dnd-link", &["alias"]),
    ("copy", &["dnd-copy"]),
    ("move", &["all-scroll", "all-resize", "fleur", "size_all"]),
    ("sb_h_double_arrow", &["ew-resize", "col-resize"]),
    ("sb_v_double_arrow", &["ns-resize", "row-resize"]),
    ("fd_double_arrow", &["nesw-resize"]),
    ("bd_double_arrow", &["nwse-resize"]),
    ("top_side", &["n-resize"]),
    ("bottom_side", &["s-resize"]),
    ("left_side", &["w-resize"]),
    ("right_side", &["e-resize"]),
    ("top_left_corner", &["nw-resize"]),
    ("top_right_corner", &["ne-resize"]),
    ("bottom_left_corner", &["sw-resize"]),
    ("bottom_right_corner", &["se-resize"]),
    ("xterm", &["text", "ibeam"]),
    ("plus", &["cell"]),
    ("wait", &["watch"]),
    ("pencil", &["draft"]),
];

/// Un cursor: sus cuadros en SVG (uno si no se mueve), el punto que apunta en la grilla, sus
/// otros nombres y cuánto dura cada cuadro, en ms.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub name: String,
    pub hot: (u32, u32),
    pub frames: Vec<String>,
    pub aliases: Vec<String>,
    pub delay: u32,
}

/// Lo que se usa del paquete: la configuración y los dibujos por nombre.
#[derive(Debug, Default)]
struct Sources {
    config: String,
    svgs: BTreeMap<String, String>,
}

/// Los cursores, del caché o recién bajados.
pub fn shapes(cache: &Path, path: Option<&str>) -> Result<Vec<Shape>, String> {
    let file = cache.join(CACHE);
    if let Ok(data) = fs::read(&file)
        && let Ok(sources) = verified(&data, path)
    {
        return parse(&sources);
    }
    let curl = cmd::which("curl", path).ok_or("hace falta curl para bajar los cursores")?;
    let args = ["-fsSL", "--proto", "=https", "--max-time", "50", URL];
    let data = cmd::pipe(curl, &args, b"", DOWNLOAD)
        .map_err(|e| format!("no se pudieron bajar los cursores de Bibata: {e}"))?;
    let sources = verified(&data, path)?;
    files::write_atomic(&file, &data)
        .map_err(|e| format!("no se pudo guardar {}: {e}", file.display()))?;
    parse(&sources)
}

fn verified(data: &[u8], path: Option<&str>) -> Result<Sources, String> {
    let sources = unpack(data).map_err(|e| format!("el paquete de Bibata no se lee: {e}"))?;
    if digest(&sources, path)? != SHA256 {
        return Err("lo que se bajó de Bibata no es lo que Smooty espera".into());
    }
    Ok(sources)
}

fn digest(sources: &Sources, path: Option<&str>) -> Result<String, String> {
    let mut all = format!("{}\0", sources.config);
    for (name, svg) in &sources.svgs {
        all += &format!("{name}\0{svg}\0");
    }
    let prog = cmd::which("sha256sum", path).ok_or("falta sha256sum")?;
    let out = cmd::pipe(prog, &[], all.as_bytes(), Duration::from_secs(10))
        .map_err(|e| format!("sha256sum: {e}"))?;
    let out = String::from_utf8_lossy(&out);
    Ok(out.split_whitespace().next().unwrap_or_default().into())
}

/// Lee el paquete en memoria: no se escribe nada de lo que trae. Los dibujos de `svg/modern`
/// son enlaces a los de `svg/groups`.
fn unpack(data: &[u8]) -> std::io::Result<Sources> {
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(data));
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    let mut links: BTreeMap<String, String> = BTreeMap::new();
    for entry in archive.entries()? {
        let mut entry = entry?;
        let name = entry.path()?.to_string_lossy().into_owned();
        let Some((_, rel)) = name.split_once('/') else {
            continue;
        };
        if rel != CONFIG && !(rel.starts_with("svg/") && rel.ends_with(".svg")) {
            continue;
        }
        let rel = rel.to_string();
        if entry.header().entry_type().is_symlink() {
            if let Some(to) = entry.link_name()? {
                links.insert(rel, to.to_string_lossy().into_owned());
            }
        } else if entry.header().entry_type().is_file() {
            let mut text = String::new();
            entry.by_ref().take(MAX_FILE).read_to_string(&mut text)?;
            texts.insert(rel, text);
        }
    }
    let mut sources = Sources {
        config: texts.remove(CONFIG).unwrap_or_default(),
        ..Sources::default()
    };
    let direct = texts.keys().cloned().map(|rel| (rel.clone(), rel));
    let linked = links
        .iter()
        .map(|(rel, to)| (rel.clone(), to.replacen("..", "svg", 1)));
    for (rel, target) in direct.chain(linked) {
        let name = rel
            .strip_prefix("svg/modern/")
            .and_then(|n| n.strip_suffix(".svg"));
        if let (Some(name), Some(text)) = (name.filter(|n| !n.contains('/')), texts.get(&target)) {
            sources.svgs.insert(name.into(), text.clone());
        }
    }
    Ok(sources)
}

/// Una sección `[cursors.<nombre>]` de la configuración.
#[derive(Default)]
struct Entry {
    png: String,
    name: String,
    hot: (Option<u32>, Option<u32>),
    aliases: Vec<String>,
}

/// Lee lo que hace falta de la configuración, que es siempre la misma (está verificada).
fn entries(config: &str) -> Vec<Entry> {
    let unquote = |s: &str| s.trim().trim_matches(['\'', '"']).to_string();
    let mut found = Vec::new();
    for section in config.split("\n[cursors.").skip(1) {
        let mut entry = Entry::default();
        let mut lines = section.lines();
        while let Some(line) = lines.next() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "png" => entry.png = unquote(value),
                "x11_name" => entry.name = unquote(value),
                "x_hotspot" => entry.hot.0 = value.parse().ok(),
                "y_hotspot" => entry.hot.1 = value.parse().ok(),
                "x11_symlinks" => {
                    // La lista puede seguir en los renglones de abajo.
                    let mut list = value.to_string();
                    while !list.contains(']') {
                        let Some(more) = lines.next() else { break };
                        list += more;
                    }
                    let list = list.trim_matches(['[', ']', ' ']).split(',');
                    entry.aliases = list.map(unquote).filter(|a| !a.is_empty()).collect();
                }
                _ => {}
            }
        }
        if !entry.png.is_empty() && !entry.name.is_empty() {
            found.push(entry);
        }
    }
    found
}

fn parse(sources: &Sources) -> Result<Vec<Shape>, String> {
    let entries = entries(&sources.config);
    let mut taken: BTreeSet<String> = entries
        .iter()
        .flat_map(|e| e.aliases.iter().chain([&e.name]).cloned())
        .collect();
    let arrow = sources
        .svgs
        .get("left_ptr")
        .ok_or("falta la flecha en el paquete de Bibata")?;
    let mut shapes = Vec::new();
    for entry in entries {
        let mut hot = (entry.hot.0.unwrap_or(128), entry.hot.1.unwrap_or(128));
        let mut delay = 50;
        let frames = match entry.name.as_str() {
            "xterm" => vec![format!("{OPEN}{TEXT}")],
            "vertical-text" => vec![format!("{OPEN}{VERTICAL_TEXT}")],
            // La X de Bibata es blanca y negra, fuera de la paleta.
            "crossed_circle" | "X_cursor" => vec![cross()],
            "wait" => {
                delay = SPIN_DELAY;
                spin("", 128.0, 128.0, 84.0, 38.0)
            }
            // La flecha de siempre con el aro al lado: nada salta cuando una app se ocupa.
            "left_ptr_watch" => {
                delay = SPIN_DELAY;
                hot = (55, 17);
                spin(inner(arrow), 203.0, 203.0, 31.0, 22.0)
            }
            _ => match sources.svgs.get(entry.png.trim_end_matches(".png")) {
                Some(svg) => vec![svg.clone()],
                None => continue,
            },
        };
        let mut aliases = entry.aliases;
        let more = CSS.iter().find(|(name, _)| *name == entry.name);
        for alias in more.map_or(&[][..], |(_, list)| list) {
            if taken.insert(alias.to_string()) {
                aliases.push(alias.to_string());
            }
        }
        shapes.push(Shape {
            name: entry.name,
            hot,
            frames,
            aliases,
            delay,
        });
    }
    Ok(shapes)
}

/// Lo que dibuja un SVG, sin su propio elemento `svg`.
fn inner(svg: &str) -> &str {
    let start = svg
        .find("<svg")
        .and_then(|at| Some(at + svg[at..].find('>')? + 1));
    match (start, svg.rfind("</svg>")) {
        (Some(start), Some(end)) if start <= end => &svg[start..end],
        _ => "",
    }
}

/// Un trazo del color del cuerpo dentro del borde de 17 de Bibata.
fn outlined(d: &str, width: f64) -> String {
    let line = |color: &str, w: f64| {
        format!(r#"<path d="{d}" stroke="{color}" stroke-width="{w}" stroke-linecap="round"/>"#)
    };
    line("#0000FF", width + 17.0) + &line("#00FF00", width)
}

fn cross() -> String {
    let (a, b) = (66, 190);
    let x = outlined(&format!("M{a} {a}L{b} {b}M{b} {a}L{a} {b}"), 40.0);
    format!("{OPEN}{x}</svg>")
}

/// La curva cúbica (.4, 0, .2, 1) en `x`.
fn ease(x: f64) -> f64 {
    let at = |t: f64, a: f64, b: f64| {
        3.0 * (1.0 - t).powi(2) * t * a + 3.0 * (1.0 - t) * t * t * b + t.powi(3)
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..30 {
        let mid = (low + high) / 2.0;
        if at(mid, 0.4, 0.2) < x {
            low = mid;
        } else {
            high = mid;
        }
    }
    at(low, 0.0, 1.0)
}

/// Los cuadros del aro de espera sobre `under`: la punta se adelanta, la cola la alcanza y
/// todo da una vuelta justa, así el último cuadro sigue en el primero.
fn spin(under: &str, cx: f64, cy: f64, r: f64, width: f64) -> Vec<String> {
    const MIN: f64 = 30.0;
    const SPAN: f64 = 230.0;
    let frame = |i: usize| {
        let t = i as f64 / SPIN_FRAMES as f64;
        let base = (360.0 - SPAN) * t;
        let head = base + MIN + SPAN * ease((t / 0.5).min(1.0));
        let tail = base + SPAN * ease(((t - 0.5) / 0.5).max(0.0));
        let point = |deg: f64| {
            let a = (deg - 90.0) * PI / 180.0;
            format!("{:.2} {:.2}", cx + r * a.cos(), cy + r * a.sin())
        };
        let large = u8::from(head - tail > 180.0);
        let arc = format!("M{}A{r} {r} 0 {large} 1 {}", point(tail), point(head));
        format!("{OPEN}{under}{}</svg>", outlined(&arc, width))
    };
    (0..SPIN_FRAMES).map(frame).collect()
}

/// Un paquete chico con la forma del de verdad, para las pruebas.
#[cfg(test)]
pub(super) mod tests {
    use super::*;

    const CONFIG_TEXT: &str = "[theme]\nname = 'x'\n\n[cursors]\n[cursors.fallback_settings]\nx_hotspot = 128\n\n\
        [cursors.left_ptr]\npng = 'left_ptr.png'\nx_hotspot = 55\ny_hotspot = 17\nx11_name = 'left_ptr'\nx11_symlinks = [\"arrow\"]\n\n\
        [cursors.left_ptr_watch]\npng = 'left_ptr_watch-*.png'\nx11_name = 'left_ptr_watch'\n\n\
        [cursors.hand2]\npng = 'hand2.png'\nx11_name = 'hand2'\nx11_symlinks = [\n  \"pointer\",\n  'e29285e634086352946a0e7090d73106'\n]\n\n\
        [cursors.xterm]\npng = 'xterm.png'\nx11_name = 'xterm'\n\n\
        [cursors.wait]\npng = 'wait-*.png'\nx11_name = 'wait'\n\n\
        [cursors.falta]\npng = 'falta.png'\nx11_name = 'falta'\n";

    fn svg(color: &str) -> String {
        format!(r#"{OPEN}<rect width="200" height="200" fill="{color}"/></svg>"#)
    }

    fn package() -> Vec<u8> {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        let mut file = |name: &str, text: &str| {
            let mut head = tar::Header::new_gnu();
            head.set_size(text.len() as u64);
            head.set_mode(0o644);
            tar.append_data(&mut head, format!("B-1/{name}"), text.as_bytes())
                .unwrap();
        };
        file(CONFIG, CONFIG_TEXT);
        file("svg/groups/a/left_ptr.svg", &svg("#00FF00"));
        file("svg/groups/a/hand2.svg", &svg("#FE0000"));
        file("README.md", "no se usa");
        for name in ["left_ptr", "hand2"] {
            let mut head = tar::Header::new_gnu();
            head.set_entry_type(tar::EntryType::Symlink);
            head.set_size(0);
            let to = format!("../groups/a/{name}.svg");
            tar.append_link(&mut head, format!("B-1/svg/modern/{name}.svg"), to)
                .unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    pub fn sample() -> Vec<Shape> {
        parse(&unpack(&package()).unwrap()).unwrap()
    }

    #[test]
    fn reads_the_shapes_through_the_links() {
        let shapes = sample();
        let names: Vec<&str> = shapes.iter().map(|s| s.name.as_str()).collect();
        // `falta` no tiene dibujo: se saltea.
        assert_eq!(
            names,
            ["left_ptr", "left_ptr_watch", "hand2", "xterm", "wait"]
        );
        let arrow = &shapes[0];
        assert_eq!((arrow.hot, arrow.frames.len()), ((55, 17), 1));
        assert_eq!(arrow.aliases, ["arrow", "default", "top_left_arrow"]);
        let hand = &shapes[2];
        assert_eq!(hand.hot, (128, 128));
        assert_eq!(
            hand.aliases,
            [
                "pointer",
                "e29285e634086352946a0e7090d73106",
                "pointing_hand",
                "hand"
            ]
        );
        // El aro lleva la flecha, y apunta donde ella.
        assert_eq!((shapes[1].hot, shapes[1].frames.len()), ((55, 17), 48));
        assert!(shapes[1].frames[0].contains("#00FF00"));
        assert_eq!(shapes[4].frames.len(), 48);
    }

    #[test]
    fn no_alias_is_used_twice() {
        let mut seen = BTreeSet::new();
        for shape in sample() {
            assert!(seen.insert(shape.name.clone()), "{}", shape.name);
            for alias in shape.aliases {
                assert!(seen.insert(alias.clone()), "{alias}");
            }
        }
    }

    #[test]
    fn another_package_is_refused() {
        let path = std::env::var("PATH").ok();
        let e = verified(&package(), path.as_deref()).unwrap_err();
        assert!(e.contains("no es lo que Smooty espera"), "{e}");
        assert!(verified(b"basura", path.as_deref()).is_err());
    }

    /// Con el paquete de verdad en `BIBATA`, lo que se usa de él es lo esperado.
    #[test]
    fn the_real_package_matches() {
        let Ok(file) = std::env::var("BIBATA") else {
            return;
        };
        let path = std::env::var("PATH").ok();
        let sources = unpack(&fs::read(file).unwrap()).unwrap();
        assert_eq!(digest(&sources, path.as_deref()).unwrap(), SHA256);
        let shapes = parse(&sources).unwrap();
        // Todas las secciones de la configuración menos `fallback_settings`.
        assert_eq!(
            shapes.len(),
            sources.config.matches("\n[cursors.").count() - 1
        );
    }
}
