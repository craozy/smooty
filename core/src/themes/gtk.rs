//! Las apps GTK sin los botones de ventana (cerrar, minimizar, maximizar), con el tema de
//! GTK prendido. La barra de las apps GTK4/libadwaita queda: tiene los controles de la app
//! (volver, buscar, la ruta). Se vacía `button-layout` de `org.gnome.desktop.wm.preferences`
//! (libadwaita lo lee por el portal de ajustes) y `gtk-decoration-layout` en
//! `settings.ini` de GTK 3 y 4. Lo de antes queda anotado para volver a ponerlo al apagar
//! el tema.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::sys::files;

/// Corre `gsettings` con estos argumentos y devuelve lo que imprime.
pub type Gsettings<'a> = &'a dyn Fn(&[&str]) -> io::Result<String>;

const SCHEMA: &str = "org.gnome.desktop.wm.preferences";
const LAYOUT: &str = "button-layout";
/// La clave de `settings.ini` y su sección.
const KEY: &str = "gtk-decoration-layout";
const SECTION: &str = "[Settings]";

/// Dónde queda anotado lo de antes, mientras los botones están escondidos.
fn state_file(home: &Path) -> PathBuf {
    home.join(".config/smooty/gtk-botones.json")
}

fn ini_files(home: &Path) -> [PathBuf; 2] {
    ["3.0", "4.0"].map(|v| home.join(format!(".config/gtk-{v}/settings.ini")))
}

fn cannot(path: &Path, e: impl std::fmt::Display) -> String {
    format!(
        "no se pudieron sacar los botones de ventana de GTK: {}: {e}",
        path.display()
    )
}

/// El texto de `path`; sin el archivo, vacío.
fn read(path: &Path) -> Result<String, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(cannot(path, e)),
    }
}

/// Dónde empieza (después del encabezado) y termina `[Settings]` en `lines`.
fn section(lines: &[String]) -> Option<(usize, usize)> {
    let start = lines.iter().position(|l| l.trim() == SECTION)? + 1;
    let end = lines[start..]
        .iter()
        .position(|l| l.trim_start().starts_with('['))
        .map_or(lines.len(), |n| start + n);
    Some((start, end))
}

fn is_key(line: &str) -> bool {
    line.split_once('=').is_some_and(|(k, _)| k.trim() == KEY)
}

/// El valor de la clave en `[Settings]`, si está.
fn current(text: &str) -> Option<String> {
    let lines: Vec<String> = text.lines().map(String::from).collect();
    let (start, end) = section(&lines)?;
    lines[start..end]
        .iter()
        .find(|l| is_key(l))
        .and_then(|l| l.split_once('='))
        .map(|(_, v)| v.trim().to_string())
}

/// `text` con la clave en `value` dentro de `[Settings]`, o sin ella (`None`). Lo demás
/// queda igual.
fn with_value(text: &str, value: Option<&str>) -> String {
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let (start, end) = match section(&lines) {
        Some(found) => found,
        None if value.is_none() => return text.to_string(),
        None => {
            lines.push(SECTION.into());
            (lines.len(), lines.len())
        }
    };
    let found = (start..end).find(|&i| is_key(&lines[i]));
    match (found, value) {
        (Some(i), Some(v)) => lines[i] = format!("{KEY}={v}"),
        (Some(i), None) => {
            lines.remove(i);
        }
        (None, Some(v)) => {
            // Antes de las líneas en blanco que separan de la sección siguiente.
            let mut at = end;
            while at > start && lines[at - 1].trim().is_empty() {
                at -= 1;
            }
            lines.insert(at, format!("{KEY}={v}"));
        }
        (None, None) => {}
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Deja las apps GTK sin botones de ventana (`on`) o como estaban antes. Al esconderlos,
/// anota lo de antes en `~/.config/smooty/gtk-botones.json`; si ya está anotado, no hace
/// nada. Los `settings.ini` que cambian se copian antes con fecha. Sin `gsettings`, solo
/// los archivos.
pub fn buttons(home: &Path, on: bool, gsettings: Gsettings, date: &str) -> Result<(), String> {
    match on {
        true => hide(home, gsettings, date),
        false => restore(home, gsettings),
    }
}

fn hide(home: &Path, gsettings: Gsettings, date: &str) -> Result<(), String> {
    let state = state_file(home);
    if state.exists() {
        return Ok(());
    }
    let mut before = Map::new();
    let mut texts = Vec::new();
    for path in ini_files(home) {
        let text = read(&path)?;
        before.insert(path.display().to_string(), json!(current(&text)));
        texts.push((path, text));
    }
    let layout = gsettings(&["get", SCHEMA, LAYOUT])
        .ok()
        .map(|out| out.trim().to_string())
        .filter(|out| !out.is_empty());
    // Primero se anota: si algo se corta después, igual se puede volver atrás.
    let note = json!({ "layout": layout, "ini": before });
    files::write_atomic(&state, format!("{note}\n").as_bytes()).map_err(|e| cannot(&state, e))?;
    if layout.is_some() {
        gsettings(&["set", SCHEMA, LAYOUT, "''"]).map_err(|e| cannot(Path::new(SCHEMA), e))?;
    }
    for (path, old) in texts {
        let new = with_value(&old, Some(""));
        if new != old {
            files::backup(&path, date).map_err(|e| cannot(&path, e))?;
            files::write_atomic(&path, new.as_bytes()).map_err(|e| cannot(&path, e))?;
        }
    }
    Ok(())
}

fn restore(home: &Path, gsettings: Gsettings) -> Result<(), String> {
    let state = state_file(home);
    let Ok(text) = fs::read_to_string(&state) else {
        return Ok(());
    };
    let note: Value = serde_json::from_str(&text).unwrap_or_default();
    if let Some(layout) = note["layout"].as_str() {
        gsettings(&["set", SCHEMA, LAYOUT, layout]).map_err(|e| cannot(Path::new(SCHEMA), e))?;
    }
    if let Some(ini) = note["ini"].as_object() {
        for (path, value) in ini {
            let path = Path::new(path);
            if !path.exists() {
                continue;
            }
            let old = read(path)?;
            let new = with_value(&old, value.as_str());
            if new != old {
                files::write_atomic(path, new.as_bytes()).map_err(|e| cannot(path, e))?;
            }
        }
    }
    fs::remove_file(&state).map_err(|e| cannot(&state, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::fs;
    use std::path::PathBuf;

    const DATE: &str = "2026-12-24";
    const LAYOUT: &str = "'appmenu:minimize,maximize,close'";

    fn put(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    fn ini(home: &Path, version: &str) -> PathBuf {
        home.join(format!(".config/gtk-{version}/settings.ini"))
    }

    /// Un `gsettings` de mentira que anota lo que le piden y contesta `layout` al `get`.
    struct Fake {
        calls: RefCell<Vec<String>>,
        layout: Option<&'static str>,
    }

    impl Fake {
        fn new(layout: Option<&'static str>) -> Fake {
            Fake {
                calls: RefCell::new(Vec::new()),
                layout,
            }
        }

        fn run(&self, args: &[&str]) -> io::Result<String> {
            let Some(layout) = self.layout else {
                return Err(io::Error::new(io::ErrorKind::NotFound, "no está gsettings"));
            };
            self.calls.borrow_mut().push(args.join(" "));
            Ok(match args[0] {
                "get" => format!("{layout}\n"),
                _ => String::new(),
            })
        }

        fn calls(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }
    }

    const GET: &str = "get org.gnome.desktop.wm.preferences button-layout";

    fn set(value: &str) -> String {
        format!("set org.gnome.desktop.wm.preferences button-layout {value}")
    }

    #[test]
    fn on_hides_the_window_buttons() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        put(&ini(home, "3.0"), "[Settings]\ngtk-theme-name=Adwaita\n");
        let fake = Fake::new(Some(LAYOUT));

        buttons(home, true, &|args| fake.run(args), DATE).unwrap();

        assert_eq!(fake.calls(), [GET.to_string(), set("''")]);
        assert_eq!(
            read(&ini(home, "3.0")),
            "[Settings]\ngtk-theme-name=Adwaita\ngtk-decoration-layout=\n"
        );
        let copy = home.join(".config/gtk-3.0/settings.ini.bak-2026-12-24");
        assert_eq!(read(&copy), "[Settings]\ngtk-theme-name=Adwaita\n");
        assert_eq!(
            read(&ini(home, "4.0")),
            "[Settings]\ngtk-decoration-layout=\n"
        );
        assert!(
            !home
                .join(".config/gtk-4.0/settings.ini.bak-2026-12-24")
                .exists()
        );

        // La segunda vez no hay nada que hacer.
        buttons(home, true, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(fake.calls().len(), 2);
        assert_eq!(
            fs::read_dir(home.join(".config/gtk-3.0")).unwrap().count(),
            2
        );
    }

    #[test]
    fn off_puts_back_what_was_there() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        put(&ini(home, "3.0"), "[Settings]\ngtk-theme-name=Adwaita\n");
        let fake = Fake::new(Some(LAYOUT));
        buttons(home, true, &|args| fake.run(args), DATE).unwrap();

        buttons(home, false, &|args| fake.run(args), DATE).unwrap();

        assert_eq!(fake.calls()[2..], [set(LAYOUT)]);
        assert_eq!(
            read(&ini(home, "3.0")),
            "[Settings]\ngtk-theme-name=Adwaita\n"
        );
        // La clave que puso Smooty se va; el archivo queda.
        assert_eq!(read(&ini(home, "4.0")), "[Settings]\n");
        // Ya está como antes: apagado otra vez, nada.
        buttons(home, false, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(fake.calls().len(), 3);
    }

    #[test]
    fn a_value_of_the_person_comes_back() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let mine = "# mío\n[Settings]\ngtk-decoration-layout=menu:close\n\n[Otra]\ngtk-decoration-layout=x\n";
        put(&ini(home, "4.0"), mine);
        let fake = Fake::new(Some(LAYOUT));
        buttons(home, true, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(
            read(&ini(home, "4.0")),
            "# mío\n[Settings]\ngtk-decoration-layout=\n\n[Otra]\ngtk-decoration-layout=x\n"
        );
        buttons(home, false, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(read(&ini(home, "4.0")), mine);
    }

    #[test]
    fn without_gsettings_only_the_files() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let fake = Fake::new(None);
        buttons(home, true, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(
            read(&ini(home, "3.0")),
            "[Settings]\ngtk-decoration-layout=\n"
        );
        buttons(home, false, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(read(&ini(home, "3.0")), "[Settings]\n");
    }

    #[test]
    fn off_without_having_been_on_touches_nothing() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let fake = Fake::new(Some(LAYOUT));
        buttons(home, false, &|args| fake.run(args), DATE).unwrap();
        assert!(fake.calls().is_empty());
        assert_eq!(fs::read_dir(home).unwrap().count(), 0);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_replaced() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let path = ini(home, "3.0");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"\xff\xfe").unwrap();
        let fake = Fake::new(Some(LAYOUT));
        let err = buttons(home, true, &|args| fake.run(args), DATE).unwrap_err();
        assert!(err.contains("settings.ini"), "{err}");
        assert_eq!(fs::read(&path).unwrap(), b"\xff\xfe");
    }
}
