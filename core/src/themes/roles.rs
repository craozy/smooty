//! Los roles de color de matugen (Material 3) a partir de la paleta.

use std::collections::BTreeMap;

use super::Pal;
use crate::color;

/// Rol de matugen → color de Smooty.
pub const MAP: [(&str, &str); 12] = [
    ("primary", "pri"),
    ("on_primary", "onpri"),
    ("primary_container", "pric"),
    ("on_primary_container", "onpric"),
    ("tertiary", "ter"),
    ("on_tertiary", "onter"),
    ("surface", "surface"),
    ("surface_container", "s1"),
    ("surface_container_high", "s2"),
    ("surface_container_highest", "s3"),
    ("on_surface", "on"),
    ("on_surface_variant", "dim"),
];

/// Qué modo pide una plantilla: el que está en uso, el oscuro o el claro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Default,
    Dark,
    Light,
}

/// Los roles de Material 3 que usa matugen.
pub const ROLES: &[&str] = &[
    "primary",
    "on_primary",
    "primary_container",
    "on_primary_container",
    "inverse_primary",
    "primary_fixed",
    "primary_fixed_dim",
    "on_primary_fixed",
    "on_primary_fixed_variant",
    "secondary",
    "on_secondary",
    "secondary_container",
    "on_secondary_container",
    "secondary_fixed",
    "secondary_fixed_dim",
    "on_secondary_fixed",
    "on_secondary_fixed_variant",
    "tertiary",
    "on_tertiary",
    "tertiary_container",
    "on_tertiary_container",
    "tertiary_fixed",
    "tertiary_fixed_dim",
    "on_tertiary_fixed",
    "on_tertiary_fixed_variant",
    "error",
    "on_error",
    "error_container",
    "on_error_container",
    "surface_dim",
    "surface",
    "surface_tint",
    "surface_bright",
    "surface_container_lowest",
    "surface_container_low",
    "surface_container",
    "surface_container_high",
    "surface_container_highest",
    "on_surface",
    "on_surface_variant",
    "outline",
    "outline_variant",
    "inverse_surface",
    "inverse_on_surface",
    "surface_variant",
    "background",
    "on_background",
    "shadow",
    "scrim",
];

/// El color (`#rrggbb`) del rol `name` en el modo `v`, o `None` si no lo conoce.
/// Manda lo de matugen; lo que falte sale de la paleta.
pub fn role(pal: &Pal, name: &str, v: Variant) -> Option<String> {
    let dark = match v {
        Variant::Default => pal.dark,
        Variant::Dark => true,
        Variant::Light => false,
    };
    if let Some((on_dark, on_light)) = pal.roles.as_ref().and_then(|roles| roles.get(name)) {
        return Some(if dark { on_dark } else { on_light }.clone());
    }
    match MAP.iter().find(|(role, _)| *role == name) {
        Some((_, key)) => mapped(pal, key, dark),
        None => derived(pal, name, dark).or_else(|| fixed(pal, name)),
    }
}

/// Un color de Smooty en el modo pedido.
fn mapped(pal: &Pal, key: &str, dark: bool) -> Option<String> {
    let colors = if dark == pal.dark {
        &pal.colors
    } else {
        &pal.other
    };
    colors.get(key).cloned()
}

/// Los roles que Smooty no tiene, calculados en OKLCH con sus tonos y cromas.
fn derived(pal: &Pal, name: &str, dark: bool) -> Option<String> {
    // El tono, los cromas de acento y de neutro y el tono terciario de la paleta.
    let seed = color::palette(pal.hue, pal.chroma, pal.style, true);
    let (k, h) = (seed["pri"].1, pal.hue);
    let (n, t) = (seed["surface"].1, seed["ter"].2);
    let o = |l: f64, c: f64, hue: f64| Some(color::hex(l, c, hue));
    // Según el modo: (L, C) en oscuro y en claro, con el mismo tono.
    let by = |on_dark: (f64, f64), on_light: (f64, f64), hue: f64| {
        let (l, c) = if dark { on_dark } else { on_light };
        o(l, c, hue)
    };
    let same = |role: &str| {
        let v = if dark { Variant::Dark } else { Variant::Light };
        self::role(pal, role, v)
    };
    match name {
        "background" | "surface_dim" | "inverse_on_surface" => same("surface"),
        "on_background" | "inverse_surface" => same("on_surface"),
        "surface_tint" => same("primary"),
        "surface_variant" => same("surface_container_highest"),
        "surface_bright" if dark => same("surface_container_highest"),
        "surface_bright" => same("surface"),
        "surface_container_lowest" => by((0.13, n), (1.0, 0.0), h),
        "surface_container_low" => by((0.19, n * 1.05), (0.95, n * 0.75), h),
        "outline" => by((0.6, n * 1.5), (0.55, n * 1.5), h),
        "outline_variant" => by((0.4, n * 1.4), (0.8, n * 1.4), h),
        "secondary" => by((0.8, k * 0.45), (0.5, k * 0.5), h),
        "on_secondary" => by((0.26, k * 0.35), (0.985, n * 0.3), h),
        "secondary_container" => by((0.38, k * 0.4), (0.88, k * 0.35), h),
        "on_secondary_container" => by((0.92, k * 0.2), (0.28, k * 0.4), h),
        "tertiary_container" => by((0.4, k * 0.8), (0.87, k * 0.6), t),
        "on_tertiary_container" => by((0.93, k * 0.35), (0.28, k * 0.8), t),
        "error" if dark => Some("#ff8a7a".into()),
        "error" => o(0.55, 0.18, 25.0),
        "on_error" => by((0.26, 0.1), (0.985, 0.01), 25.0),
        "error_container" => by((0.4, 0.12), (0.88, 0.06), 25.0),
        "on_error_container" => by((0.93, 0.05), (0.3, 0.1), 25.0),
        "inverse_primary" => {
            let other = if dark { Variant::Light } else { Variant::Dark };
            role(pal, "primary", other)
        }
        "shadow" | "scrim" => Some("#000000".into()),
        "source_color" => o(0.65, pal.chroma, h),
        _ => None,
    }
}

/// Los roles `fixed`, que valen lo mismo en los dos modos.
fn fixed(pal: &Pal, name: &str) -> Option<String> {
    let (on, rest) = match name.strip_prefix("on_") {
        Some(rest) => ("on_", rest),
        None => ("", name),
    };
    let (family, kind) = rest.split_once("_fixed")?;
    if !["primary", "secondary", "tertiary"].contains(&family) {
        return None;
    }
    let (role_name, v) = match (on, kind) {
        ("", "") => (format!("{family}_container"), Variant::Light),
        ("", "_dim") => (family.to_string(), Variant::Dark),
        ("on_", "") => (format!("on_{family}_container"), Variant::Light),
        ("on_", "_variant") => (format!("on_{family}"), Variant::Light),
        _ => return None,
    };
    role(pal, &role_name, v)
}

/// Los 12 colores de Smooty a partir de los roles de matugen.
pub fn from_matugen(roles: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    MAP.iter()
        .filter_map(|(role, key)| Some((key.to_string(), roles.get(*role)?.clone())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::{self, Style};

    fn pal(dark: bool) -> Pal {
        Pal::smooty(302.0, 0.14, Style::Vibrante, dark)
    }

    #[test]
    fn map_round_trip() {
        let roles: BTreeMap<String, String> = MAP
            .iter()
            .enumerate()
            .map(|(i, (role, _))| (role.to_string(), format!("#0000{i:02x}")))
            .collect();
        let got = from_matugen(&roles);
        assert_eq!(got.len(), 12);
        for (i, (_, name)) in MAP.iter().enumerate() {
            assert_eq!(got[*name], format!("#0000{i:02x}"), "{name}");
        }
        assert_eq!(
            got.keys().collect::<Vec<_>>(),
            pal(true).colors.keys().collect::<Vec<_>>()
        );
    }

    #[test]
    fn every_matugen_role_resolves() {
        assert_eq!(ROLES.len(), 49);
        assert_eq!(
            ROLES
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            49
        );
        for dark in [true, false] {
            let pal = pal(dark);
            for name in ROLES {
                for v in [Variant::Dark, Variant::Light] {
                    let color = role(&pal, name, v).unwrap_or_else(|| panic!("{name} {v:?}"));
                    assert!(
                        color.len() == 7 && color.starts_with('#'),
                        "{name}: {color}"
                    );
                }
            }
        }
        assert_eq!(role(&pal(true), "foo", Variant::Default), None);
        assert_eq!(role(&pal(true), "foo_fixed", Variant::Default), None);
        assert_eq!(role(&pal(true), "on_error_fixed", Variant::Default), None);
    }

    #[test]
    fn mapped_roles_follow_the_variant() {
        let pal = pal(false);
        let pri = |v| role(&pal, "primary", v).unwrap();
        assert_eq!(pri(Variant::Default), pal.colors["pri"]);
        assert_eq!(pri(Variant::Light), pal.colors["pri"]);
        assert_eq!(pri(Variant::Dark), pal.other["pri"]);
    }

    #[test]
    fn derived_roles_follow_the_table() {
        let pal = pal(true);
        let (h, k, n, t) = (302.0, 0.125, 0.02, 2.0);
        let o = color::hex;
        let dark = |name| role(&pal, name, Variant::Dark).unwrap();
        let light = |name| role(&pal, name, Variant::Light).unwrap();
        assert_eq!(dark("surface_container_lowest"), o(0.13, n, h));
        assert_eq!(light("surface_container_lowest"), o(1.0, 0.0, h));
        assert_eq!(dark("secondary"), o(0.8, k * 0.45, h));
        assert_eq!(light("on_tertiary_container"), o(0.28, k * 0.8, t));
        assert_eq!(dark("surface_bright"), pal.colors["s3"]);
        assert_eq!(light("surface_bright"), pal.other["surface"]);
        assert_eq!(dark("error"), "#ff8a7a");
        assert_eq!(light("error"), o(0.55, 0.18, 25.0));
        assert_eq!(dark("inverse_primary"), pal.other["pri"]);
        assert_eq!(light("inverse_primary"), pal.colors["pri"]);
        assert_eq!(dark("inverse_surface"), pal.colors["on"]);
        assert_eq!(dark("surface_tint"), pal.colors["pri"]);
        assert_eq!(dark("shadow"), "#000000");
        assert_eq!(dark("source_color"), o(0.65, 0.14, h));
        assert_eq!(dark("secondary_fixed"), light("secondary_container"));
        assert_eq!(light("tertiary_fixed_dim"), dark("tertiary"));
        assert_eq!(dark("on_primary_fixed"), light("on_primary_container"));
        assert_eq!(dark("on_primary_fixed_variant"), light("on_primary"));
    }

    #[test]
    fn matugen_roles_win() {
        let mut pal = pal(false);
        pal.roles = Some(BTreeMap::from([
            ("primary".into(), ("#111111".into(), "#222222".into())),
            ("surface".into(), ("#333333".into(), "#444444".into())),
        ]));
        assert_eq!(role(&pal, "primary", Variant::Default).unwrap(), "#222222");
        assert_eq!(role(&pal, "primary", Variant::Dark).unwrap(), "#111111");
        // Lo que matugen no trae sale de la paleta, apoyado en lo que sí trae.
        assert_eq!(role(&pal, "background", Variant::Light).unwrap(), "#444444");
        assert_eq!(
            role(&pal, "tertiary", Variant::Light).unwrap(),
            pal.colors["ter"]
        );
    }
}
