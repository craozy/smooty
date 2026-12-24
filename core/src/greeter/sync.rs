//! Lo que el núcleo le deja a la pantalla de inicio: `greeter.json`, `wallpaper.jpg` y
//! `host`.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use serde_json::{Value, json};

use super::{Look, can_write};
use crate::compositor::Kind;
use crate::themes::Pal;

/// El fondo achicado.
pub const WALLPAPER: &str = "wallpaper.jpg";

/// El ancho máximo del fondo: la pantalla de inicio lo desenfoca, no hace falta más.
const MAX_WIDTH: u32 = 1920;

/// La calidad del JPEG del fondo.
const QUALITY: u8 = 85;

/// Escribe en `dir` el aspecto, los colores (si `look.same`) y el fondo `wall`. Sin
/// `wall` (y con `look.same`), el fondo que estaba sigue; sin `look.same`, se borra.
/// Si `dir` no existe o no se puede escribir, no crea nada.
pub fn write(
    dir: &Path,
    look: &Look,
    pal: Option<&Pal>,
    wall: Option<&Path>,
) -> Result<(), String> {
    if !can_write(dir) {
        return Err(format!("no se puede escribir en {}", dir.display()));
    }
    let failed = |e: io::Error| format!("no se puede escribir en {}: {e}", dir.display());
    let target = dir.join(WALLPAPER);
    // Un fondo que no se pudo leer no frena lo demás: se avisa al final.
    let mut problem = None;
    match wall.filter(|_| look.same) {
        Some(wall) => match shrink(wall) {
            Ok(bytes) => put(&target, &bytes).map_err(failed)?,
            Err(msg) => problem = Some(msg),
        },
        None if !look.same => match fs::remove_file(&target) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(failed(e)),
            _ => {}
        },
        None => {}
    }
    let host =
        Kind::parse(&look.session).map_or(String::new(), |kind| format!("{}\n", kind.name()));
    put(&dir.join("host"), host.as_bytes()).map_err(failed)?;
    let data = data(look, pal, look.same && target.exists());
    let text = serde_json::to_string_pretty(&data).expect("JSON serializable") + "\n";
    put(&dir.join("greeter.json"), text.as_bytes()).map_err(failed)?;
    problem.map_or(Ok(()), Err)
}

/// El contenido de `greeter.json`.
fn data(look: &Look, pal: Option<&Pal>, wallpaper: bool) -> Value {
    let pal = pal.filter(|_| look.same);
    json!({
        "version": 1,
        "dark": pal.is_none_or(|pal| pal.dark),
        "colors": pal.map(|pal| &pal.colors),
        "wallpaper": if wallpaper { WALLPAPER } else { "" },
        "font": look.font,
        "redondez": look.redondez,
        "rebote": look.rebote,
        "velocidad": look.velocidad,
        "calma": look.calma,
        "session": look.session,
        "remember": look.remember,
        "layout": look.layout,
        "lang": look.lang,
    })
}

/// La imagen `wall` como JPEG de `MAX_WIDTH` de ancho como mucho.
fn shrink(wall: &Path) -> Result<Vec<u8>, String> {
    let fail = |e: image::ImageError| format!("no se pudo leer el fondo {}: {e}", wall.display());
    let mut img = image::open(wall).map_err(fail)?;
    if img.width() > MAX_WIDTH {
        img = img.resize(MAX_WIDTH, u32::MAX, FilterType::Triangle);
    }
    let mut bytes = Vec::new();
    img.to_rgb8()
        .write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, QUALITY))
        .map_err(fail)?;
    Ok(bytes)
}

/// Escribe `bytes` en `path` sin dejarlo a medias (`<ruta>.smooty-tmp` + `rename`),
/// legible para el usuario `greeter`. El permiso 0644 se pone en el temporal antes
/// del `rename`: con una `umask` 077 el archivo nunca queda, ni un momento, en 0600.
fn put(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".smooty-tmp");
    let tmp = Path::new(&tmp);
    // Uno que dejó una escritura cortada.
    let _ = fs::remove_file(tmp);
    let written = (|| {
        let mut file = OpenOptions::new().write(true).create_new(true).open(tmp)?;
        file.set_permissions(fs::Permissions::from_mode(0o644))?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(tmp, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(tmp);
    }
    written
}
