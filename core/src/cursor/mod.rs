//! El cursor del mouse: el de Smooty (Bibata Modern con los colores de la paleta), otro de
//! los instalados, o el que ya hubiera.
//!
//! El tema de Smooty se llama `Smooty-<huella de lo elegido>`: con otros colores es otro
//! nombre, y así los compositores y GTK, que guardan el tema por nombre, lo vuelven a leer.

pub mod bibata;
pub mod draw;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use crate::compositor::Env;
use crate::proto::Event;
use crate::sys::cmd;
use crate::themes::Pal;
use draw::Colors;

const PREFIX: &str = "Smooty-";
/// Sube cuando cambia el dibujo: los temas de antes se vuelven a hacer.
const DESIGN: u32 = 1;
const SIZES: std::ops::RangeInclusive<u32> = 16..=64;
const TOOL: Duration = Duration::from_secs(5);
const SCHEMA: &str = "org.gnome.desktop.interface";

/// Lo elegido en Ajustes → Mouse.
#[derive(serde::Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Choice {
    /// `"smooty"`, `"tema"` (uno instalado) o cualquier otra cosa: no se toca.
    pub mode: String,
    /// El instalado que se eligió.
    pub theme: String,
    /// `"oscuro"`, `"claro"` o `"acento"`.
    pub style: String,
    pub shadow: bool,
    pub size: u32,
}

/// Pedidos para el trabajador del cursor.
#[derive(Clone, Debug, PartialEq)]
pub enum CursorMsg {
    Palette(Pal),
    Choice(Choice),
}

/// Si `name` puede ir en la configuración de un compositor sin comillas ni escapes.
pub fn is_safe(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['.', '-'])
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || " -_.+".contains(c))
}

/// La carpeta de los temas de la persona.
fn icons(env: &Env) -> Option<PathBuf> {
    let absolute = |key: &str| env.get(key).map(PathBuf::from).filter(|p| p.is_absolute());
    let data = absolute("XDG_DATA_HOME").or_else(|| Some(absolute("HOME")?.join(".local/share")));
    Some(data?.join("icons"))
}

/// Los temas de cursor instalados en `dirs`, sin los que dibuja Smooty.
fn installed(dirs: &[PathBuf]) -> Vec<String> {
    let mut names: Vec<String> = dirs
        .iter()
        .filter_map(|dir| fs::read_dir(dir).ok())
        .flat_map(|entries| entries.flatten())
        .filter(|entry| entry.path().join("cursors").is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| is_safe(name) && !name.starts_with(PREFIX) && name != "default")
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup();
    names
}

/// El nombre del tema con estos colores, sombra y tamaño (FNV-1a de 64 bits).
fn name_of(colors: &Colors, shadow: bool, size: u32) -> String {
    let key = format!("{DESIGN}{}{shadow}{size}", colors.key());
    let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{PREFIX}{hash:016x}")
}

/// Atiende los pedidos hasta que se suelta el `Sender`.
pub fn worker(env: Env, rx: Receiver<CursorMsg>, emit: &dyn Fn(Event)) {
    let mut cursor = Cursor {
        env,
        pal: None,
        choice: None,
        applied: None,
    };
    while let Ok(msg) = rx.recv() {
        cursor.note(msg);
        // Dibujar tarda: de varios cambios seguidos solo vale el último.
        rx.try_iter().for_each(|msg| cursor.note(msg));
        cursor.apply(emit);
    }
}

struct Cursor {
    env: Env,
    pal: Option<Pal>,
    choice: Option<Choice>,
    /// El tema y el tamaño que ya se pusieron.
    applied: Option<(String, u32)>,
}

impl Cursor {
    fn note(&mut self, msg: CursorMsg) {
        match msg {
            CursorMsg::Palette(pal) => self.pal = Some(pal),
            CursorMsg::Choice(choice) => self.choice = Some(choice),
        }
    }

    fn path(&self) -> Option<&str> {
        self.env.get("PATH").map(String::as_str)
    }

    fn dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = icons(&self.env).into_iter().collect();
        dirs.extend(self.env.get("HOME").map(|h| Path::new(h).join(".icons")));
        dirs.push("/usr/share/icons".into());
        dirs
    }

    fn apply(&mut self, emit: &dyn Fn(Event)) {
        let Some(choice) = self.choice.clone() else {
            return;
        };
        let size = choice.size.clamp(*SIZES.start(), *SIZES.end());
        let themes = installed(&self.dirs());
        let tell = |theme: &str, preview: &Path, busy: bool, msg: &str| {
            emit(Event::Cursor {
                theme: theme.into(),
                size,
                preview: preview.display().to_string(),
                themes: themes.clone(),
                busy,
                msg: msg.into(),
            });
        };
        let none = Path::new("");
        match choice.mode.as_str() {
            "smooty" => {
                let Some(pal) = &self.pal else {
                    return;
                };
                let colors = Colors::new(pal, &choice.style);
                let name = name_of(&colors, choice.shadow, size);
                let Some(icons) = icons(&self.env) else {
                    return tell("", none, false, "no hay carpeta personal (HOME)");
                };
                let dir = icons.join(&name);
                // `index.theme` se escribe al final, y la carpeta aparece entera.
                if !dir.join("index.theme").is_file() {
                    // Mientras se dibuja sigue el de antes.
                    let old = self.applied.as_ref().map_or("", |(name, _)| name);
                    tell(old, &icons.join(old).join("muestra"), true, "");
                    if let Err(e) = self.build(&icons, &name, &colors, choice.shadow, size) {
                        return tell(old, none, false, &e);
                    }
                }
                tell(&name, &dir.join("muestra"), false, "");
                let old = self.applied.as_ref().map(|(name, _)| name.clone());
                self.put(&name, size);
                tidy(&icons, &name, old.as_deref());
            }
            "tema" if themes.contains(&choice.theme) => {
                tell(&choice.theme, none, false, "");
                self.put(&choice.theme, size);
            }
            "tema" if choice.theme.is_empty() => tell("", none, false, ""),
            "tema" => {
                let msg = format!("“{}” ya no está instalado", choice.theme);
                tell("", none, false, &msg);
            }
            _ => {
                tell("", none, false, "");
                self.release();
            }
        }
    }

    /// Dibuja el tema en una carpeta aparte y recién entero la pone en su lugar.
    fn build(
        &self,
        icons: &Path,
        name: &str,
        colors: &Colors,
        shadow: bool,
        size: u32,
    ) -> Result<(), String> {
        let cache = icons_cache(&self.env).ok_or("no hay carpeta personal (HOME)")?;
        let shapes = bibata::shapes(&cache, self.path())?;
        // Empieza con punto: nadie la lista mientras está a medias.
        let tmp = icons.join(format!(".{name}"));
        let failed = |e: std::io::Error| format!("no se pudo escribir el cursor: {e}");
        let _ = fs::remove_dir_all(&tmp);
        let done = draw::theme(&tmp, name, &shapes, colors, shadow, size).and_then(|()| {
            let dir = icons.join(name);
            let _ = fs::remove_dir_all(&dir);
            fs::rename(&tmp, &dir).map_err(failed)
        });
        if done.is_err() {
            let _ = fs::remove_dir_all(&tmp);
        }
        done
    }

    fn run(&self, prog: &str, args: &[&str]) -> Option<String> {
        cmd::run(cmd::which(prog, self.path())?, args, TOOL).ok()
    }

    /// Pone el tema en GTK y en Hyprland. A los demás compositores les llega en su
    /// configuración, que escribe la shell.
    fn put(&mut self, theme: &str, size: u32) {
        let now = (theme.to_string(), size);
        if self.applied.as_ref() == Some(&now) {
            return;
        }
        let size = size.to_string();
        self.run("gsettings", &["set", SCHEMA, "cursor-theme", theme]);
        self.run("gsettings", &["set", SCHEMA, "cursor-size", &size]);
        if self.env.contains_key("HYPRLAND_INSTANCE_SIGNATURE") {
            self.run("hyprctl", &["setcursor", theme, &size]);
        }
        self.applied = Some(now);
    }

    /// Deja de manejar el cursor: GTK vuelve al suyo, si el que tiene lo puso Smooty.
    fn release(&mut self) {
        let ours = self.applied.take().is_some()
            || self
                .run("gsettings", &["get", SCHEMA, "cursor-theme"])
                .is_some_and(|name| name.trim_matches(['\'', '\n']).starts_with(PREFIX));
        if ours {
            self.run("gsettings", &["reset", SCHEMA, "cursor-theme"]);
            self.run("gsettings", &["reset", SCHEMA, "cursor-size"]);
        }
    }
}

fn icons_cache(env: &Env) -> Option<PathBuf> {
    let absolute = |key: &str| env.get(key).map(PathBuf::from).filter(|p| p.is_absolute());
    let cache = absolute("XDG_CACHE_HOME").or_else(|| Some(absolute("HOME")?.join(".cache")));
    Some(cache?.join("smooty"))
}

/// Borra los temas viejos de Smooty, menos el de antes: hay apps abiertas que lo usan.
fn tidy(icons: &Path, now: &str, old: Option<&str>) {
    let Ok(entries) = fs::read_dir(icons) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let ours = name
            .strip_prefix(PREFIX)
            .is_some_and(|hash| hash.len() == 16 && hash.chars().all(|c| c.is_ascii_hexdigit()));
        if ours && name != now && Some(&*name) != old {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Style;
    use std::cell::RefCell;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::mpsc;

    struct Session {
        dir: tempfile::TempDir,
        env: Env,
    }

    impl Session {
        fn new() -> Session {
            let dir = tempfile::tempdir().unwrap();
            let bin = dir.path().join("bin");
            fs::create_dir(&bin).unwrap();
            let log = dir.path().join("log");
            for name in ["gsettings", "hyprctl"] {
                let file = bin.join(name);
                let text = format!("#!/bin/sh\necho \"{name} $*\" >> '{}'\n", log.display());
                fs::write(&file, text).unwrap();
                fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
            }
            let env = Env::from([
                ("HOME".into(), dir.path().display().to_string()),
                ("PATH".into(), bin.display().to_string()),
            ]);
            Session { dir, env }
        }

        fn icons(&self) -> PathBuf {
            self.dir.path().join(".local/share/icons")
        }

        fn install(&self, name: &str) {
            fs::create_dir_all(self.icons().join(name).join("cursors")).unwrap();
        }

        /// Un tema de Smooty ya dibujado, para no bajar nada.
        fn drawn(&self, pal: &Pal, choice: &Choice) -> String {
            let colors = Colors::new(pal, &choice.style);
            let name = name_of(&colors, choice.shadow, choice.size);
            self.install(&name);
            fs::write(self.icons().join(&name).join("index.theme"), "").unwrap();
            name
        }

        fn run(&self, msgs: Vec<CursorMsg>) -> Vec<(String, bool, String)> {
            let (tx, rx) = mpsc::channel();
            let seen = RefCell::new(Vec::new());
            for msg in msgs {
                tx.send(msg).unwrap();
            }
            drop(tx);
            worker(self.env.clone(), rx, &|event| {
                if let Event::Cursor {
                    theme, busy, msg, ..
                } = event
                {
                    seen.borrow_mut().push((theme, busy, msg));
                }
            });
            seen.into_inner()
        }

        fn log(&self) -> String {
            fs::read_to_string(self.dir.path().join("log")).unwrap_or_default()
        }
    }

    fn pal(dark: bool) -> Pal {
        Pal::smooty(302.0, 0.14, Style::Vibrante, dark)
    }

    fn choice(mode: &str, theme: &str) -> Choice {
        Choice {
            mode: mode.into(),
            theme: theme.into(),
            style: "acento".into(),
            shadow: true,
            size: 24,
        }
    }

    #[test]
    fn by_default_nothing_is_touched() {
        let s = Session::new();
        assert_eq!(s.run(vec![CursorMsg::Palette(pal(true))]), []);
        let seen = s.run(vec![CursorMsg::Choice(Choice::default())]);
        assert_eq!(seen, [(String::new(), false, String::new())]);
        assert!(!s.log().contains("set "), "{}", s.log());
    }

    #[test]
    fn an_installed_theme_is_applied_once_and_can_go_missing() {
        let s = Session::new();
        s.install("Hackneyed");
        let msg = CursorMsg::Choice(choice("tema", "Hackneyed"));
        assert_eq!(s.run(vec![msg])[0].0, "Hackneyed");
        assert_eq!(
            s.log(),
            "gsettings set org.gnome.desktop.interface cursor-theme Hackneyed\n\
             gsettings set org.gnome.desktop.interface cursor-size 24\n"
        );
        let seen = s.run(vec![CursorMsg::Choice(choice("tema", "Otro"))]);
        assert_eq!(seen[0].0, "");
        assert!(seen[0].2.contains("“Otro” ya no está instalado"));
    }

    #[test]
    fn hyprland_is_told_at_once() {
        let mut s = Session::new();
        s.install("Hackneyed");
        s.env
            .insert("HYPRLAND_INSTANCE_SIGNATURE".into(), "x".into());
        s.run(vec![CursorMsg::Choice(choice("tema", "Hackneyed"))]);
        assert!(s.log().contains("hyprctl setcursor Hackneyed 24\n"));
    }

    #[test]
    fn a_drawn_theme_is_reused_and_old_ones_go() {
        let s = Session::new();
        let c = choice("smooty", "");
        let name = s.drawn(&pal(true), &c);
        s.install("Smooty-00000000000000aa");
        s.install("Smooty-mio");
        s.install("Hackneyed");
        let seen = s.run(vec![
            CursorMsg::Palette(pal(true)),
            CursorMsg::Choice(c.clone()),
        ]);
        assert_eq!(seen, [(name.clone(), false, String::new())]);
        assert!(s.icons().join(&name).is_dir());
        assert!(!s.icons().join("Smooty-00000000000000aa").exists());
        assert!(s.icons().join("Smooty-mio").is_dir());
        assert!(s.icons().join("Hackneyed").is_dir());
        // Otros colores, otro nombre.
        assert_ne!(name, name_of(&Colors::new(&pal(false), "acento"), true, 24));
    }

    #[test]
    fn without_curl_it_says_so_and_leaves_nothing_half_done() {
        let s = Session::new();
        let seen = s.run(vec![
            CursorMsg::Palette(pal(true)),
            CursorMsg::Choice(choice("smooty", "")),
        ]);
        assert_eq!(seen[0], (String::new(), true, String::new()));
        assert!(seen[1].2.contains("curl"), "{seen:?}");
        assert!(!s.log().contains("set "));
    }

    #[test]
    fn installed_lists_cursor_themes_only() {
        let s = Session::new();
        for name in [
            "b",
            "A",
            "default",
            "Smooty-00000000000000aa",
            "con\"comilla",
        ] {
            s.install(name);
        }
        fs::create_dir_all(s.icons().join("solo-iconos/apps")).unwrap();
        assert_eq!(installed(&[s.icons(), s.icons()]), ["A", "b"]);
    }
}
