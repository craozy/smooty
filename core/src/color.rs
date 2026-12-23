//! Colores del fondo: oklch, extracción y paleta.

use std::collections::BTreeMap;

use image::RgbImage;
use image::imageops::{self, FilterType};

/// Convierte un color sRGB a OKLCH: `(L, C, H°)`.
pub fn oklch(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let [r, g, b] = [r, g, b].map(|v| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459269 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    let a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
    let bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
    (
        0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
        a.hypot(bb),
        (bb.atan2(a).to_degrees() + 360.0) % 360.0,
    )
}

/// Convierte OKLCH a `#rrggbb`, recortando cada canal al rango de sRGB.
pub fn hex(l: f64, c: f64, h: f64) -> String {
    let (sin, cos) = h.to_radians().sin_cos();
    let (a, b) = (c * cos, c * sin);
    let lms_l = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let lms_m = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let lms_s = (l - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    let [r, g, b] = [
        4.0767416621 * lms_l - 3.3077115913 * lms_m + 0.2309699292 * lms_s,
        -1.2684380046 * lms_l + 2.6097574011 * lms_m - 0.3413193965 * lms_s,
        -0.0041960863 * lms_l - 0.7034186147 * lms_m + 1.7076147010 * lms_s,
    ]
    .map(|v| {
        let v = if v <= 0.0031308 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        };
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    });
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Saca de la imagen hasta 4 semillas `(tono, croma)`, de la más presente a la menos.
pub fn extract(img: &RgbImage) -> Vec<(f64, f64)> {
    let small = imageops::resize(img, 96, 54, FilterType::Triangle);

    // 36 grupos de 10°: (peso total, suma de croma ponderada).
    let mut bins = [(0.0_f64, 0.0_f64); 36];
    for px in small.pixels() {
        let (l, c, h) = oklch(px[0], px[1], px[2]);
        if c < 0.03 || l < 0.12 {
            continue;
        }
        let w = c * (1.0 - (l - 0.62).abs());
        let bin = &mut bins[(h / 10.0).floor() as usize % 36];
        bin.0 += w;
        bin.1 += w * c;
    }

    // (tono, croma, peso)
    let mut sorted: Vec<(f64, f64, f64)> = bins
        .iter()
        .enumerate()
        .map(|(i, &(w, wc))| {
            let chroma = if w != 0.0 { wc / w } else { 0.0 };
            (i as f64 * 10.0 + 5.0, chroma, w)
        })
        .collect();
    sorted.sort_by(|a, b| b.2.total_cmp(&a.2));

    let top = sorted[0].2;
    let mut seeds: Vec<(f64, f64)> = Vec::new();
    for &(hue, chroma, w) in &sorted {
        let far = seeds.iter().all(|&(q, _)| {
            let d = (q - hue).abs();
            d.min(360.0 - d) >= 30.0
        });
        if w > top * 0.04 && w > 0.0 && seeds.len() < 4 && far {
            seeds.push((hue, chroma));
        }
    }
    if seeds.is_empty() {
        seeds.push((270.0, 0.006));
    }
    seeds
}

/// Estilo de la paleta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Sobrio,
    Vibrante,
    Intenso,
}

impl Style {
    /// Cualquier texto desconocido da `Vibrante`.
    pub fn parse(s: &str) -> Style {
        match s {
            "sobrio" => Style::Sobrio,
            "intenso" => Style::Intenso,
            _ => Style::Vibrante,
        }
    }
}

/// Paleta a partir de una semilla: nombre del color → `(L, C, H°)`.
pub fn palette(
    hue: f64,
    chroma: f64,
    style: Style,
    dark: bool,
) -> BTreeMap<String, (f64, f64, f64)> {
    let gray = chroma < 0.02;
    let k = match style {
        _ if gray => chroma,
        Style::Sobrio => 0.055,
        Style::Vibrante => 0.125,
        Style::Intenso => 0.18,
    };
    let n = match style {
        _ if gray => 0.003,
        Style::Sobrio => 0.01,
        _ => 0.02,
    };
    let shift = if style == Style::Intenso { 110.0 } else { 60.0 };
    let t = (hue + shift) % 360.0;
    let h = hue;

    let table = if dark {
        [
            ("surface", (0.165, n, h)),
            ("s1", (0.215, n * 1.1, h)),
            ("s2", (0.265, n * 1.25, h)),
            ("s3", (0.325, n * 1.4, h)),
            ("on", (0.94, n * 0.6, h)),
            ("dim", (0.76, n, h)),
            ("pri", (0.83, k, h)),
            ("onpri", (0.26, k * 0.7, h)),
            ("pric", (0.4, k * 0.8, h)),
            ("onpric", (0.93, k * 0.35, h)),
            ("ter", (0.84, k, t)),
            ("onter", (0.26, k * 0.7, t)),
        ]
    } else {
        [
            ("surface", (0.965, n * 0.6, h)),
            ("s1", (0.935, n * 0.9, h)),
            ("s2", (0.9, n * 1.1, h)),
            ("s3", (0.85, n * 1.4, h)),
            ("on", (0.22, n, h)),
            ("dim", (0.44, n * 1.2, h)),
            ("pri", (0.48, k * 1.15, h)),
            ("onpri", (0.985, n * 0.3, h)),
            ("pric", (0.87, k * 0.6, h)),
            ("onpric", (0.28, k * 0.8, h)),
            ("ter", (0.5, k, t)),
            ("onter", (0.985, n * 0.3, t)),
        ]
    };
    table
        .into_iter()
        .map(|(key, v)| (key.to_string(), v))
        .collect()
}

/// La misma paleta que [`palette`], con cada color en `#rrggbb`.
pub fn palette_hex(hue: f64, chroma: f64, style: Style, dark: bool) -> BTreeMap<String, String> {
    palette(hue, chroma, style, dark)
        .into_iter()
        .map(|(key, (l, c, h))| (key, hex(l, c, h)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    fn close(a: (f64, f64, f64), b: (f64, f64, f64), tol: f64) {
        let ok = (a.0 - b.0).abs() < tol && (a.1 - b.1).abs() < tol && (a.2 - b.2).abs() < tol;
        assert!(ok, "{a:?} != {b:?}");
    }

    #[test]
    fn hex_known() {
        assert_eq!(hex(0.627955, 0.257683, 29.2339), "#ff0000");
        assert_eq!(hex(1.0, 0.0, 0.0), "#ffffff");
        assert_eq!(hex(0.0, 0.0, 0.0), "#000000");
    }

    #[test]
    fn oklch_red() {
        close(oklch(255, 0, 0), (0.62796, 0.25768, 29.2339), 1e-3);
    }

    #[test]
    fn palette_dark_vibrante() {
        let p = palette(302.0, 0.14, Style::Vibrante, true);
        close(p["pri"], (0.83, 0.125, 302.0), 1e-9);
        close(p["surface"], (0.165, 0.02, 302.0), 1e-9);
        close(p["ter"], (0.84, 0.125, 2.0), 1e-9);
        let keys: Vec<&str> = p.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            [
                "dim", "on", "onpri", "onpric", "onter", "pri", "pric", "s1", "s2", "s3",
                "surface", "ter"
            ]
        );
        let h = palette_hex(302.0, 0.14, Style::Vibrante, true);
        assert_eq!(h.len(), 12);
        assert_eq!(h["pri"], hex(0.83, 0.125, 302.0));
    }

    #[test]
    fn palette_light_intenso() {
        let p = palette(22.0, 0.15, Style::parse("intenso"), false);
        close(p["pri"], (0.48, 0.18 * 1.15, 22.0), 1e-9);
        assert!((p["ter"].2 - 132.0).abs() < 1e-9);
    }

    #[test]
    fn palette_gray_seed() {
        let p = palette(270.0, 0.006, Style::Vibrante, true);
        assert!((p["pri"].1 - 0.006).abs() < 1e-9);
        assert!((p["surface"].1 - 0.003).abs() < 1e-9);
    }

    #[test]
    fn extract_two_colors() {
        let (a, b) = ([0xc8, 0x5a, 0x8e], [0x2a, 0x7d, 0x8a]);
        let img = RgbImage::from_fn(192, 108, |x, _| Rgb(if x < 96 { a } else { b }));
        let seeds = extract(&img);
        assert_eq!(seeds.len(), 2, "{seeds:?}");
        for c in [a, b] {
            let (_, _, h) = oklch(c[0], c[1], c[2]);
            let bin = (h / 10.0).floor() * 10.0 + 5.0;
            assert!(seeds.iter().any(|s| s.0 == bin), "{bin} en {seeds:?}");
        }
    }

    #[test]
    fn extract_gray_falls_back() {
        let img = RgbImage::from_pixel(192, 108, Rgb([0x80, 0x80, 0x80]));
        assert_eq!(extract(&img), vec![(270.0, 0.006)]);
    }
}
