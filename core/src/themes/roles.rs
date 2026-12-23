//! Los roles de color de matugen (Material 3) a partir de la paleta.

use std::collections::BTreeMap;

use super::Pal;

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
pub const ROLES: &[&str] = &[];

/// El color (`#rrggbb`) del rol `name` en el modo `v`, o `None` si no lo conoce.
pub fn role(_pal: &Pal, _name: &str, _v: Variant) -> Option<String> {
    None
}

/// Los 12 colores de Smooty a partir de los roles de matugen.
pub fn from_matugen(_roles: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    BTreeMap::new()
}
