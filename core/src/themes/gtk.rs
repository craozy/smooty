//! Las apps GTK sin los botones de ventana (cerrar, minimizar, maximizar), con el tema de
//! GTK prendido. La barra de las apps GTK4/libadwaita queda: tiene los controles de la app
//! (volver, buscar, la ruta). Se vacía `button-layout` de `org.gnome.desktop.wm.preferences`
//! (libadwaita lo lee por el portal de ajustes) y `gtk-decoration-layout` en
//! `settings.ini` de GTK 3 y 4. Lo de antes queda anotado para volver a ponerlo al apagar
//! el tema.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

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

/// Deja las apps GTK sin botones de ventana (`on`) o como estaban antes. Al esconderlos
/// la primera vez, anota lo de antes en `~/.config/smooty/gtk-botones.json`; después se
/// asegura en cada llamada de que sigan escondidos. Los `settings.ini` que cambian se
/// copian antes con fecha. Sin `gsettings`, solo los archivos.
pub fn buttons(home: &Path, on: bool, gsettings: Gsettings, date: &str) -> Result<(), String> {
    match on {
        true => hide(home, gsettings, date),
        false => restore(home, gsettings),
    }
}

/// Lo que hay que esconder, cada vez. Lo de antes se anota apenas se conoce: la primera
/// vez y, si entonces no se pudo leer (`gsettings` no contestó, un `settings.ini` ilegible),
/// la primera vez que se pueda. Si algo falla, se sigue con lo demás y la próxima vez se
/// vuelve a probar.
fn hide(home: &Path, gsettings: Gsettings, date: &str) -> Result<(), String> {
    let mut errors = Vec::new();
    // Los `settings.ini` y su texto; `None` si no se pudo leer (no se toca).
    let texts: Vec<(PathBuf, Option<String>)> = ini_files(home)
        .into_iter()
        .map(|path| match read(&path) {
            Ok(text) => (path, Some(text)),
            Err(e) => {
                errors.push(e);
                (path, None)
            }
        })
        .collect();
    let layout = gsettings(&["get", SCHEMA, LAYOUT])
        .ok()
        .map(|out| out.trim().to_string())
        .filter(|out| !out.is_empty());
    noted(home, layout.as_deref(), &texts)?;
    for (path, old) in &texts {
        let Some(old) = old else {
            continue;
        };
        let new = with_value(old, Some(""));
        if &new != old {
            let written =
                files::backup(path, date).and_then(|_| files::write_atomic(path, new.as_bytes()));
            if let Err(e) = written {
                errors.push(cannot(path, e));
            }
        }
    }
    if layout.as_deref().is_some_and(|layout| layout != "''")
        && let Err(e) = gsettings(&["set", SCHEMA, LAYOUT, "''"])
    {
        errors.push(cannot(Path::new(SCHEMA), e));
    }
    match errors.is_empty() {
        true => Ok(()),
        false => Err(errors.join("; ")),
    }
}

/// Anota en la nota lo de antes que todavía no está: `button-layout` (si ahora se conoce) y
/// cada `settings.ini` que se pudo leer. Primero se anota: si algo se corta después, igual
/// se puede volver atrás. Una nota que no se entiende no se pisa (y no se esconde nada).
fn noted(
    home: &Path,
    layout: Option<&str>,
    texts: &[(PathBuf, Option<String>)],
) -> Result<(), String> {
    let state = state_file(home);
    let broken = || cannot(&state, "no se entiende; quedó como estaba");
    let mut note = match fs::read_to_string(&state) {
        Ok(text) => serde_json::from_str::<Value>(&text).map_err(|_| broken())?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => json!({ "layout": null, "ini": {} }),
        Err(e) => return Err(cannot(&state, e)),
    };
    if !note["ini"].is_object() || !(note["layout"].is_null() || note["layout"].is_string()) {
        return Err(broken());
    }
    let before = note.clone();
    if let (Value::Null, Some(layout)) = (&note["layout"], layout) {
        note["layout"] = json!(layout);
    }
    for (path, text) in texts {
        let key = path.display().to_string();
        if let Some(text) = text
            && note["ini"].get(&key).is_none()
        {
            note["ini"][key] = json!({ "existed": path.exists(), "value": current(text) });
        }
    }
    if note == before && state.exists() {
        return Ok(());
    }
    files::write_atomic(&state, format!("{note}\n").as_bytes()).map_err(|e| cannot(&state, e))
}

/// Lo anotado de un `settings.ini`: si existía y el valor de la clave (o `None`).
fn noted_ini(was: &Value) -> Option<(bool, Option<&str>)> {
    let existed = was["existed"].as_bool()?;
    match &was["value"] {
        Value::Null => Some((existed, None)),
        Value::String(value) => Some((existed, Some(value))),
        _ => None,
    }
}

/// Vuelve a lo anotado: primero los archivos (un `settings.ini` que creó Smooty se
/// borra), después `gsettings`. La nota se borra solo si todo salió bien; una nota que
/// no se entiende no se toca.
fn restore(home: &Path, gsettings: Gsettings) -> Result<(), String> {
    let state = state_file(home);
    let Ok(text) = fs::read_to_string(&state) else {
        return Ok(());
    };
    let broken = || cannot(&state, "no se entiende; quedó como estaba");
    let note: Value = serde_json::from_str(&text).map_err(|_| broken())?;
    let layout = match &note["layout"] {
        Value::Null => None,
        Value::String(layout) => Some(layout.as_str()),
        _ => return Err(broken()),
    };
    let ini = note["ini"].as_object().ok_or_else(broken)?;
    let ini: Vec<(&String, (bool, Option<&str>))> = ini
        .iter()
        .map(|(path, was)| Some((path, noted_ini(was)?)))
        .collect::<Option<_>>()
        .ok_or_else(broken)?;
    for (path, (existed, value)) in ini {
        let path = Path::new(path);
        if !path.exists() {
            continue;
        }
        let old = read(path)?;
        let new = with_value(&old, value);
        // Lo que dejó Smooty en un archivo que no existía: se va.
        if !existed && new.trim() == SECTION {
            fs::remove_file(path).map_err(|e| cannot(path, e))?;
        } else if new != old {
            files::write_atomic(path, new.as_bytes()).map_err(|e| cannot(path, e))?;
        }
    }
    if let Some(layout) = layout {
        gsettings(&["set", SCHEMA, LAYOUT, layout]).map_err(|e| cannot(Path::new(SCHEMA), e))?;
    }
    fs::remove_file(&state).map_err(|e| cannot(&state, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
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

    /// Un `gsettings` de mentira: anota lo que le piden, recuerda el valor y contesta
    /// con él al `get`. Los primeros `fail` `set` fallan.
    struct Fake {
        calls: RefCell<Vec<String>>,
        value: RefCell<Option<String>>,
        fail: Cell<usize>,
        /// Los primeros `fail_get` `get` fallan.
        fail_get: Cell<usize>,
    }

    impl Fake {
        /// Con `None`, no está `gsettings`.
        fn new(layout: Option<&str>) -> Fake {
            Fake {
                calls: RefCell::new(Vec::new()),
                value: RefCell::new(layout.map(String::from)),
                fail: Cell::new(0),
                fail_get: Cell::new(0),
            }
        }

        fn run(&self, args: &[&str]) -> io::Result<String> {
            let Some(value) = self.value.borrow().clone() else {
                return Err(io::Error::new(io::ErrorKind::NotFound, "no está gsettings"));
            };
            self.calls.borrow_mut().push(args.join(" "));
            match args[0] {
                "get" if self.fail_get.get() > 0 => {
                    self.fail_get.set(self.fail_get.get() - 1);
                    Err(io::Error::other("dbus: no responde"))
                }
                "get" => Ok(format!("{value}\n")),
                _ if self.fail.get() > 0 => {
                    self.fail.set(self.fail.get() - 1);
                    Err(io::Error::other("dconf: no se pudo escribir"))
                }
                _ => {
                    *self.value.borrow_mut() = Some(args[3].to_string());
                    Ok(String::new())
                }
            }
        }

        fn calls(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }

        fn value(&self) -> Option<String> {
            self.value.borrow().clone()
        }
    }

    const GET: &str = "get org.gnome.desktop.wm.preferences button-layout";

    fn set(value: &str) -> String {
        format!("set org.gnome.desktop.wm.preferences button-layout {value}")
    }

    fn note(home: &Path) -> PathBuf {
        home.join(".config/smooty/gtk-botones.json")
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

        // La segunda vez solo se mira: ya está todo.
        buttons(home, true, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(fake.calls()[2..], [GET.to_string()]);
        assert_eq!(
            fs::read_dir(home.join(".config/gtk-3.0")).unwrap().count(),
            2
        );
    }

    /// Si algo falla (o la persona lo cambia), la próxima vez se vuelve a poner; lo de
    /// antes queda como se anotó la primera vez.
    #[test]
    fn hiding_is_enforced_on_every_apply() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let fake = Fake::new(Some(LAYOUT));
        fake.fail.set(1);
        let err = buttons(home, true, &|args| fake.run(args), DATE).unwrap_err();
        assert!(err.contains("no se pudo escribir"), "{err}");
        // Los archivos igual quedaron.
        assert_eq!(
            read(&ini(home, "3.0")),
            "[Settings]\ngtk-decoration-layout=\n"
        );

        buttons(home, true, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(fake.value().as_deref(), Some("''"));

        // La persona sacó la clave: vuelve.
        put(&ini(home, "4.0"), "[Settings]\n");
        buttons(home, true, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(
            read(&ini(home, "4.0")),
            "[Settings]\ngtk-decoration-layout=\n"
        );

        // Al apagar, vuelve lo de la primera vez.
        buttons(home, false, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(fake.value().as_deref(), Some(LAYOUT));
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
        // El archivo que creó Smooty se va.
        assert!(!ini(home, "4.0").exists());
        assert!(!note(home).exists());
        // Ya está como antes: apagado otra vez, nada.
        buttons(home, false, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(fake.calls().len(), 3);
    }

    /// Al apagar, primero los archivos y después `gsettings`: si falla, la nota queda
    /// para volver a probar.
    #[test]
    fn off_restores_the_files_first_and_keeps_the_note_on_failure() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        put(&ini(home, "3.0"), "[Settings]\ngtk-theme-name=Adwaita\n");
        let fake = Fake::new(Some(LAYOUT));
        buttons(home, true, &|args| fake.run(args), DATE).unwrap();
        fake.fail.set(1);
        assert!(buttons(home, false, &|args| fake.run(args), DATE).is_err());
        assert_eq!(
            read(&ini(home, "3.0")),
            "[Settings]\ngtk-theme-name=Adwaita\n"
        );
        assert!(note(home).exists());
        buttons(home, false, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(fake.value().as_deref(), Some(LAYOUT));
        assert!(!note(home).exists());
    }

    /// Una nota que no se entiende no se borra: lo de antes se perdería.
    #[test]
    fn a_broken_note_is_kept_and_reported() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        put(&note(home), "{roto");
        put(&ini(home, "3.0"), "[Settings]\ngtk-decoration-layout=\n");
        let fake = Fake::new(Some("''"));
        let err = buttons(home, false, &|args| fake.run(args), DATE).unwrap_err();
        assert!(err.contains("gtk-botones.json"), "{err}");
        assert_eq!(read(&note(home)), "{roto");
        assert_eq!(
            read(&ini(home, "3.0")),
            "[Settings]\ngtk-decoration-layout=\n"
        );
        assert!(fake.calls().is_empty());
        // Prendido, tampoco se pisa ni se esconde nada.
        let err = buttons(home, true, &|args| fake.run(args), DATE).unwrap_err();
        assert!(err.contains("gtk-botones.json"), "{err}");
        assert_eq!(read(&note(home)), "{roto");
        assert!(!fake.calls().iter().any(|call| call.starts_with("set")));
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
        put(&ini(home, "4.0"), "[Settings]\ngtk-theme-name=Adwaita\n");
        let fake = Fake::new(None);
        buttons(home, true, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(
            read(&ini(home, "3.0")),
            "[Settings]\ngtk-decoration-layout=\n"
        );
        buttons(home, false, &|args| fake.run(args), DATE).unwrap();
        assert!(!ini(home, "3.0").exists());
        assert_eq!(
            read(&ini(home, "4.0")),
            "[Settings]\ngtk-theme-name=Adwaita\n"
        );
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

    /// Si el primer `get` falla, lo de antes se anota cuando por fin contesta: al apagar,
    /// vuelve.
    #[test]
    fn the_layout_is_noted_when_gsettings_answers_later() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let fake = Fake::new(Some(LAYOUT));
        fake.fail_get.set(1);
        buttons(home, true, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(fake.value().as_deref(), Some(LAYOUT));
        buttons(home, true, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(fake.value().as_deref(), Some("''"));
        buttons(home, false, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(fake.value().as_deref(), Some(LAYOUT));
    }

    /// Un archivo que no se puede leer no se toca, pero lo demás (el otro archivo y
    /// `gsettings`) sí. Cuando se puede leer, se anota y se cambia.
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
        assert_eq!(fake.value().as_deref(), Some("''"));
        assert_eq!(
            read(&ini(home, "4.0")),
            "[Settings]\ngtk-decoration-layout=\n"
        );

        fs::write(&path, "[Settings]\ngtk-theme-name=Adwaita\n").unwrap();
        buttons(home, true, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(
            read(&path),
            "[Settings]\ngtk-theme-name=Adwaita\ngtk-decoration-layout=\n"
        );
        buttons(home, false, &|args| fake.run(args), DATE).unwrap();
        assert_eq!(read(&path), "[Settings]\ngtk-theme-name=Adwaita\n");
        assert_eq!(fake.value().as_deref(), Some(LAYOUT));
    }
}
