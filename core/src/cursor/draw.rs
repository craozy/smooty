//! Pinta los dibujos de Bibata con la paleta y arma el tema en el formato de Xcursor, que
//! leen los compositores, GTK, Qt y XWayland.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::thread;

use resvg::{tiny_skia, usvg};

use super::bibata::{GRID, Shape};
use crate::themes::Pal;

/// La sombra, sobre la grilla de Bibata.
const SHADE: &str = r##"<defs><filter id="sombra" filterUnits="userSpaceOnUse" x="-32" y="-32" width="320" height="320"><feDropShadow dx="2" dy="7" stdDeviation="8" flood-color="#000000" flood-opacity="0.34"/></filter></defs><g filter="url(#sombra)">"##;

/// Qué es cada color de Bibata: el cuerpo, el borde y los acentos de las insignias.
const ROLES: [(&str, Role); 19] = [
    ("#00FF00", Role::Body),
    ("#FF0000", Role::Body),
    ("#0000FF", Role::Ink),
    ("#FE0000", Role::Error),
    ("#32A0DA", Role::A1),
    ("#4FADDF", Role::A1),
    ("#179DD8", Role::A1),
    ("#5F3BE4", Role::A1),
    ("#0A6857", Role::A1),
    ("#F05024", Role::A2),
    ("#F1613A", Role::A2),
    ("#06B231", Role::A2),
    ("#F27400", Role::A2),
    ("#7EBA41", Role::A3),
    ("#96C865", Role::A3),
    ("#FCB813", Role::A4),
    ("#FDBE2A", Role::A4),
    ("#2C2C2C", Role::Raised),
    ("#606060", Role::Muted),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Body,
    Ink,
    Error,
    A1,
    A2,
    A3,
    A4,
    Raised,
    Muted,
}

/// Los colores del cursor, en `#rrggbb`.
#[derive(Clone, Debug, PartialEq)]
pub struct Colors {
    body: String,
    ink: String,
    error: String,
    accents: [String; 4],
    raised: String,
    muted: String,
}

impl Colors {
    /// Los de `style`: `claro` y `acento`, o el oscuro. El oscuro y el claro no cambian con
    /// el modo; el acento es como un botón: el color principal con su texto.
    pub fn new(pal: &Pal, style: &str) -> Colors {
        let (dark, light) = if pal.dark {
            (&pal.colors, &pal.other)
        } else {
            (&pal.other, &pal.colors)
        };
        let get = |map: &BTreeMap<String, String>, key: &str| {
            map.get(key).cloned().unwrap_or_else(|| "#808080".into())
        };
        let (map, body, ink) = match style {
            "claro" => (light, "surface", "pri"),
            "acento" => (&pal.colors, "pri", "onpri"),
            _ => (dark, "surface", "pri"),
        };
        // Las insignias van sobre el cuerpo: con el acento, en los tonos de su texto.
        let accents = if style == "acento" {
            ["onpri", "pric", "onpri", "onpric"]
        } else {
            ["pri", "ter", "dim", "onpric"]
        };
        Colors {
            body: get(map, body),
            ink: get(map, ink),
            error: "#e5484d".into(),
            accents: accents.map(|key| get(map, key)),
            raised: get(map, "s3"),
            muted: get(map, "dim"),
        }
    }

    fn of(&self, role: Role) -> &str {
        match role {
            Role::Body => &self.body,
            Role::Ink => &self.ink,
            Role::Error => &self.error,
            Role::A1 => &self.accents[0],
            Role::A2 => &self.accents[1],
            Role::A3 => &self.accents[2],
            Role::A4 => &self.accents[3],
            Role::Raised => &self.raised,
            Role::Muted => &self.muted,
        }
    }

    /// Para el nombre del tema: los mismos colores, el mismo texto.
    pub fn key(&self) -> String {
        let accents = self.accents.join("");
        let Colors {
            body,
            ink,
            error,
            raised,
            muted,
            ..
        } = self;
        format!("{body}{ink}{error}{accents}{raised}{muted}")
    }
}

/// Un dibujo con los colores puestos y, si va, la sombra. En una sola pasada: un color ya
/// puesto no se vuelve a cambiar.
fn paint(svg: &str, colors: &Colors, shadow: bool) -> String {
    let mut out = String::with_capacity(svg.len() + 400);
    let mut rest = svg;
    while let Some(at) = rest.find('#') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let role = rest
            .get(..7)
            .and_then(|hex| ROLES.iter().find(|(c, _)| c.eq_ignore_ascii_case(hex)));
        match role {
            Some((_, role)) => {
                out.push_str(colors.of(*role));
                rest = &rest[7..];
            }
            None => {
                out.push('#');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    if !shadow {
        return out;
    }
    let start = out
        .find("<svg")
        .and_then(|at| Some(at + out[at..].find('>')? + 1));
    if let (Some(start), Some(end)) = (start, out.rfind("</svg>")) {
        out.insert_str(end, "</g>");
        out.insert_str(start, SHADE);
    }
    out
}

/// El dibujo en `side` × `side`, en RGBA premultiplicado.
fn raster(svg: &str, side: u32) -> Result<Vec<u8>, String> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).map_err(|e| e.to_string())?;
    let mut map = tiny_skia::Pixmap::new(side, side).ok_or("tamaño inválido")?;
    let scale = side as f32 / GRID as f32;
    let scale = tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, scale, &mut map.as_mut());
    Ok(map.take())
}

/// Un cuadro de un archivo de Xcursor.
struct Image {
    side: u32,
    hot: (u32, u32),
    delay: u32,
    /// BGRA premultiplicado.
    pixels: Vec<u8>,
}

/// Un archivo de Xcursor: la cabecera, el índice y los cuadros, de menor a mayor.
fn xcursor(images: &[Image]) -> Vec<u8> {
    const IMAGE: u32 = 0xfffd_0002;
    let put = |out: &mut Vec<u8>, words: &[u32]| {
        for word in words {
            out.extend_from_slice(&word.to_le_bytes());
        }
    };
    let mut out = b"Xcur".to_vec();
    put(&mut out, &[16, 0x1_0000, images.len() as u32]);
    let mut at = 16 + 12 * images.len() as u32;
    for image in images {
        put(&mut out, &[IMAGE, image.side, at]);
        at += 36 + image.pixels.len() as u32;
    }
    for i in images {
        let head = [
            36, IMAGE, i.side, 1, i.side, i.side, i.hot.0, i.hot.1, i.delay,
        ];
        put(&mut out, &head);
        out.extend_from_slice(&i.pixels);
    }
    out
}

/// Los tamaños del tema: el elegido, el doble para pantallas escaladas y los que piden por
/// su cuenta las bibliotecas.
fn sizes(size: u32) -> Vec<u32> {
    let mut all = vec![size, size * 2, 24, 32, 48];
    all.sort_unstable();
    all.dedup();
    all
}

/// Los dibujos de la muestra de Ajustes.
pub const PREVIEW: [&str; 6] = [
    "left_ptr",
    "hand2",
    "xterm",
    "wait",
    "crossed_circle",
    "bd_double_arrow",
];
const PREVIEW_SIDE: u32 = 96;

fn draw(shape: &Shape, colors: &Colors, shadow: bool, sizes: &[u32]) -> Result<Vec<u8>, String> {
    let frames: Vec<String> = shape
        .frames
        .iter()
        .map(|svg| paint(svg, colors, shadow))
        .collect();
    let mut images = Vec::new();
    for &side in sizes {
        let hot = |at: u32| (at * side / GRID as u32).min(side - 1);
        for svg in &frames {
            let mut pixels = raster(svg, side)?;
            pixels.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
            images.push(Image {
                side,
                hot: (hot(shape.hot.0), hot(shape.hot.1)),
                delay: shape.delay,
                pixels,
            });
        }
    }
    Ok(xcursor(&images))
}

fn preview(shape: &Shape, colors: &Colors, shadow: bool, out: &Path) -> Result<(), String> {
    let frame = &shape.frames[shape.frames.len() / 3];
    let mut pixels = raster(&paint(frame, colors, shadow), PREVIEW_SIDE)?;
    // PNG no va premultiplicado.
    for p in pixels.chunks_exact_mut(4) {
        let alpha = u32::from(p[3]);
        for c in &mut p[..3] {
            *c = (u32::from(*c) * 255)
                .checked_div(alpha)
                .unwrap_or(0)
                .min(255) as u8;
        }
    }
    image::save_buffer(
        out,
        &pixels,
        PREVIEW_SIDE,
        PREVIEW_SIDE,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|e| e.to_string())
}

/// Escribe el tema entero en `dir`, una carpeta nueva.
pub fn theme(
    dir: &Path,
    name: &str,
    shapes: &[Shape],
    colors: &Colors,
    shadow: bool,
    size: u32,
) -> Result<(), String> {
    let failed = |e: io::Error| format!("no se pudo escribir el cursor: {e}");
    let cursors = dir.join("cursors");
    let previews = dir.join("muestra");
    fs::create_dir_all(&cursors).map_err(failed)?;
    fs::create_dir_all(&previews).map_err(failed)?;
    let sizes = sizes(size);
    let workers = thread::available_parallelism().map_or(2, |n| n.get().div_ceil(2));
    // Los que giran tardan mucho más: repartidos de a uno quedan parejos.
    let one = |shape: &Shape| -> Result<(), String> {
        let data = draw(shape, colors, shadow, &sizes)?;
        fs::write(cursors.join(&shape.name), data).map_err(failed)?;
        for alias in &shape.aliases {
            symlink(&shape.name, cursors.join(alias)).map_err(failed)?;
        }
        if PREVIEW.contains(&shape.name.as_str()) {
            let out = previews.join(format!("{}.png", shape.name));
            preview(shape, colors, shadow, &out)?;
        }
        Ok(())
    };
    thread::scope(|scope| {
        let one = &one;
        let hands: Vec<_> = (0..workers)
            .map(|n| scope.spawn(move || shapes.iter().skip(n).step_by(workers).try_for_each(one)))
            .collect();
        hands
            .into_iter()
            .try_for_each(|h| h.join().unwrap_or_else(|_| Err("falló el dibujo".into())))
    })?;
    let index = format!(
        "[Icon Theme]\nName={name}\nComment=Bibata Modern (GPL-3.0, github.com/ful1e5/Bibata_Cursor) con los colores de Smooty\n"
    );
    fs::write(dir.join("index.theme"), index).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::super::bibata::tests::sample;
    use super::*;
    use crate::color::Style;

    fn pal(dark: bool) -> Pal {
        Pal::smooty(302.0, 0.14, Style::Vibrante, dark)
    }

    #[test]
    fn dark_and_light_do_not_follow_the_mode() {
        for style in ["oscuro", "claro"] {
            let (night, day) = (
                Colors::new(&pal(true), style),
                Colors::new(&pal(false), style),
            );
            assert_eq!(night, day, "{style}");
        }
        let accent = |dark| Colors::new(&pal(dark), "acento");
        assert_ne!(accent(true), accent(false));
        assert_eq!(accent(true).body, pal(true).colors["pri"]);
        assert_eq!(
            Colors::new(&pal(true), "oscuro").body,
            pal(true).colors["surface"]
        );
        assert_eq!(
            Colors::new(&pal(true), "claro").body,
            pal(false).colors["surface"]
        );
    }

    #[test]
    fn paint_changes_each_color_once() {
        let mut colors = Colors::new(&pal(true), "oscuro");
        // El cuerpo queda del color que en Bibata es el borde: no se vuelve a cambiar.
        colors.body = "#0000FF".into();
        colors.ink = "#123456".into();
        let svg = r##"<svg><a fill="#00ff00" b="#0000FF" c="url(#id)" d="#FFFFFF"/>ñ#</svg>"##;
        assert_eq!(
            paint(svg, &colors, false),
            r##"<svg><a fill="#0000FF" b="#123456" c="url(#id)" d="#FFFFFF"/>ñ#</svg>"##
        );
        let shaded = paint(svg, &colors, true);
        assert!(shaded.starts_with("<svg><defs>") && shaded.ends_with("</g></svg>"));
    }

    fn word(data: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn theme_has_every_name_size_and_frame() {
        let dir = tempfile::tempdir().unwrap();
        let colors = Colors::new(&pal(true), "oscuro");
        theme(dir.path(), "Prueba", &sample(), &colors, false, 20).unwrap();
        let cursors = dir.path().join("cursors");
        let arrow = fs::read(cursors.join("left_ptr")).unwrap();
        assert_eq!(&arrow[..4], b"Xcur");
        // 20, 24, 32, 40 y 48.
        assert_eq!(word(&arrow, 12), 5);
        let toc: Vec<u32> = (0..5).map(|i| word(&arrow, 16 + 12 * i + 4)).collect();
        assert_eq!(toc, [20, 24, 32, 40, 48]);
        let at = word(&arrow, 16 + 8) as usize;
        assert_eq!(word(&arrow, at + 16), 20);
        // La punta de la flecha (55, 17) en 20 píxeles.
        assert_eq!((word(&arrow, at + 24), word(&arrow, at + 28)), (4, 1));
        // El primer píxel es del cuerpo, en BGRA.
        let body = u32::from_str_radix(&colors.body[1..], 16).unwrap();
        assert_eq!(word(&arrow, at + 36), 0xff00_0000 | body);
        let end = word(&arrow, 16 + 12 * 4 + 8) as usize + 36 + 48 * 48 * 4;
        assert_eq!(arrow.len(), end);
        assert_eq!(word(&fs::read(cursors.join("wait")).unwrap(), 12), 5 * 48);
        assert_eq!(fs::read(cursors.join("default")).unwrap(), arrow);
        assert!(dir.path().join("index.theme").is_file());
        assert!(dir.path().join("muestra/hand2.png").is_file());
    }
}
