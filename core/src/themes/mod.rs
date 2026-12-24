//! Temas para otras apps: plantillas con la sintaxis de matugen llenas con la paleta.

pub mod apps;
pub mod matugen;
pub mod nvim;
pub mod roles;
pub mod template;
pub mod zen;

use std::collections::BTreeMap;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use crate::color::{self, Style};
use crate::compositor::Env;
use crate::proto::{Custom, Event, Secret, Terminal};
use crate::sys::{cmd, date, panic_text};
use apps::Paths;

/// De quién son los errores de este trabajador.
const SOURCE: &str = "themes";

/// Cuánto se espera a `pkill` y `gsettings`.
const RELOAD: Duration = Duration::from_secs(5);

/// Cuánto se espera cada `sudo` (una contraseña equivocada tarda unos segundos).
const SUDO: Duration = Duration::from_secs(60);

/// La paleta en uso, con lo que hace falta para llenar plantillas.
#[derive(Clone, Debug, PartialEq)]
pub struct Pal {
    pub dark: bool,
    pub hue: f64,
    pub chroma: f64,
    pub style: Style,
    /// Los 12 colores de Smooty en `#rrggbb`, en el modo en uso.
    pub colors: BTreeMap<String, String>,
    /// Los mismos, en el otro modo.
    pub other: BTreeMap<String, String>,
    /// Solo con matugen: rol de matugen → (oscuro, claro).
    pub roles: Option<BTreeMap<String, (String, String)>>,
}

impl Pal {
    /// La paleta que calcula Smooty con una semilla.
    pub fn smooty(hue: f64, chroma: f64, style: Style, dark: bool) -> Pal {
        Pal {
            dark,
            hue,
            chroma,
            style,
            colors: color::palette_hex(hue, chroma, style, dark),
            other: color::palette_hex(hue, chroma, style, !dark),
            roles: None,
        }
    }
}

/// Pedidos para el trabajador de los temas.
#[derive(Clone, Debug, PartialEq)]
pub enum ThemeMsg {
    Palette(Pal),
    Config {
        apps: Vec<String>,
        custom: Vec<Custom>,
        terminal: Terminal,
    },
    Link(String),
    Zen(Secret),
    Nvim(bool),
}

/// Atiende los pedidos hasta que se suelta el `Sender`. Con la última paleta y la
/// última configuración escribe los temas; al arrancar, y cuando la configuración trae
/// Zen prendido, cuenta cómo está Zen.
pub fn worker(env: Env, rx: Receiver<ThemeMsg>, emit: &dyn Fn(Event)) {
    let mut themes = Themes {
        paths: Paths::from_env(&env),
        env,
        pal: None,
        config: None,
        zen: None,
    };
    themes.shielded(emit, |themes| themes.zen_status(emit));
    for msg in rx {
        themes.shielded(emit, |themes| themes.handle(msg, emit));
    }
}

/// Lo último que llegó.
struct Themes {
    env: Env,
    /// `None` sin `HOME`: no hay dónde escribir.
    paths: Option<Paths>,
    pal: Option<Pal>,
    /// Las apps prendidas, las plantillas propias y lo de la terminal.
    config: Option<(Vec<String>, Vec<Custom>, Terminal)>,
    /// El último estado de Zen emitido (`Event::Zen`).
    zen: Option<Event>,
}

impl Themes {
    /// Corre `job`; si entra en pánico, lo cuenta y se sigue atendiendo.
    fn shielded(&mut self, emit: &dyn Fn(Event), job: impl FnOnce(&mut Themes)) {
        if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(|| job(self))) {
            let text = panic_text(&*payload);
            emit(Event::error_from(
                SOURCE,
                format!("fallaron los temas: {text}"),
            ));
        }
    }

    fn handle(&mut self, msg: ThemeMsg, emit: &dyn Fn(Event)) {
        match msg {
            ThemeMsg::Palette(pal) => {
                self.pal = Some(pal);
                self.apply(emit);
            }
            ThemeMsg::Config {
                apps,
                custom,
                terminal,
            } => {
                // Al prender Zen se vuelve a mirar: su perfil puede haber aparecido.
                if apps.iter().any(|app| app == "zen") {
                    self.zen_status(emit);
                }
                self.config = Some((apps, custom, terminal));
                self.apply(emit);
            }
            ThemeMsg::Link(id) => self.link(&id, emit),
            ThemeMsg::Zen(password) => {
                let Some(paths) = &self.paths else {
                    return emit(no_home());
                };
                let event = zen::install(
                    &paths.home,
                    &password,
                    &|prog| self.which(prog),
                    &|args, input| self.sudo(args, input),
                    &date::today(),
                );
                self.zen = Some(event.clone());
                emit(event);
                // En flatpak, la copia de los colores dentro del perfil recién preparado.
                self.apply(emit);
            }
            ThemeMsg::Nvim(force) => {
                let Some(paths) = &self.paths else {
                    return emit(no_home());
                };
                let event = nvim::install(&paths.home, force, &date::today());
                let installed = matches!(&event, Event::Nvim { state, .. } if state == "instalado");
                emit(event);
                if installed {
                    self.apply(emit);
                }
            }
        }
    }

    /// Emite cómo está Zen solo si cambió el estado desde el último aviso: repetirlo
    /// borraría el error de la instalación.
    fn zen_status(&mut self, emit: &dyn Fn(Event)) {
        let Some(paths) = &self.paths else {
            return;
        };
        let event = zen::status(&paths.home, &|prog| self.which(prog));
        let state = |event: &Event| match event {
            Event::Zen { state, .. } => Some(state.clone()),
            _ => None,
        };
        if self.zen.as_ref().and_then(state) != state(&event) {
            self.zen = Some(event.clone());
            emit(event);
        }
    }

    /// Escribe los temas, avisa a las apps que cambiaron y emite las filas. Sin paleta
    /// o sin configuración no hace nada y devuelve `false`.
    fn apply(&self, emit: &dyn Fn(Event)) -> bool {
        let (Some(paths), Some(pal), Some((on, custom, terminal))) =
            (&self.paths, &self.pal, &self.config)
        else {
            return false;
        };
        let (apps, changed) = apps::render_changed(paths, pal, on, custom, terminal);
        for id in changed {
            self.reload(id);
        }
        emit(Event::Themes { apps });
        true
    }

    fn link(&self, id: &str, emit: &dyn Fn(Event)) {
        let Some(paths) = &self.paths else {
            return emit(no_home());
        };
        match apps::link(id, paths, &date::today()) {
            Ok(()) => self.reload(id),
            Err(msg) => emit(Event::error_from(SOURCE, msg)),
        }
        if !self.apply(emit) {
            let on = self.config.as_ref().map_or(&[][..], |(on, _, _)| on);
            emit(Event::Themes {
                apps: apps::status(paths, on),
            });
        }
    }

    /// Hace que la app `id` tome los colores nuevos. Si el programa falta o falla, los
    /// toma al reabrirse.
    fn reload(&self, id: &str) {
        let (prog, args): (&str, Vec<&str>) = match (id, &self.pal) {
            ("kitty", _) => ("pkill", vec!["-USR1", "-x", "kitty"]),
            ("gtk", Some(pal)) => {
                let scheme = if pal.dark {
                    "prefer-dark"
                } else {
                    "prefer-light"
                };
                let key = ["set", "org.gnome.desktop.interface", "color-scheme"];
                ("gsettings", [&key[..], &[scheme]].concat())
            }
            _ => return,
        };
        if let Some(prog) = self.which(prog) {
            let _ = cmd::run(prog, &args, RELOAD);
        }
    }

    fn which(&self, prog: &str) -> Option<PathBuf> {
        cmd::which(prog, self.env.get("PATH").map(String::as_str))
    }

    /// `sudo` con sus mensajes en inglés, para reconocer una contraseña equivocada.
    fn sudo(&self, args: &[&str], input: &[u8]) -> io::Result<Vec<u8>> {
        let sudo = self
            .which("sudo")
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no está sudo"))?;
        let sudo = sudo.to_string_lossy();
        let mut all = vec!["LC_ALL=C", &sudo];
        all.extend_from_slice(args);
        cmd::pipe("env", &all, input, SUDO)
    }
}

fn no_home() -> Event {
    Event::error_from(SOURCE, "no hay carpeta personal (HOME)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooty_pal_has_both_modes() {
        let pal = Pal::smooty(302.0, 0.14, Style::Vibrante, false);
        assert_eq!(
            pal.colors,
            color::palette_hex(302.0, 0.14, Style::Vibrante, false)
        );
        assert_eq!(
            pal.other,
            color::palette_hex(302.0, 0.14, Style::Vibrante, true)
        );
        assert_eq!((pal.dark, pal.hue, pal.chroma), (false, 302.0, 0.14));
        assert_eq!(pal.roles, None);
    }
}
#[cfg(test)]
mod worker_tests {
    use super::*;
    use crate::proto::ThemeApp;
    use std::cell::RefCell;
    use std::fs;
    use std::path::Path;
    use std::process::Command;
    use std::sync::mpsc;

    /// Un programa de mentira que anota cómo lo llamaron. Se escribe desde un
    /// subproceso para que ningún `fork` herede el archivo abierto.
    fn fake(bin: &Path, name: &str, log: &Path) {
        let status = Command::new("sh")
            .args([
                "-c",
                "printf '#!/bin/sh\\necho \"%s $*\" >> \"%s\"\\n' \"$1\" \"$2\" > \"$0\" && chmod +x \"$0\"",
            ])
            .arg(bin.join(name))
            .arg(name)
            .arg(log)
            .status()
            .unwrap();
        assert!(status.success());
    }

    fn session() -> (tempfile::TempDir, Env) {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        fs::create_dir(&bin).unwrap();
        for name in ["pkill", "gsettings"] {
            fake(&bin, name, &dir.path().join("log"));
        }
        let env = Env::from([
            ("HOME".into(), dir.path().display().to_string()),
            ("PATH".into(), format!("{}:/bin:/usr/bin", bin.display())),
        ]);
        (dir, env)
    }

    fn run(env: Env, msgs: Vec<ThemeMsg>) -> Vec<Event> {
        let (tx, rx) = mpsc::channel();
        for msg in msgs {
            tx.send(msg).unwrap();
        }
        drop(tx);
        let events = RefCell::new(Vec::new());
        worker(env, rx, &|event| events.borrow_mut().push(event));
        events.into_inner()
    }

    fn themes(events: &[Event]) -> Vec<&Vec<ThemeApp>> {
        events
            .iter()
            .filter_map(|event| match event {
                Event::Themes { apps } => Some(apps),
                _ => None,
            })
            .collect()
    }

    fn config(apps: &[&str]) -> ThemeMsg {
        ThemeMsg::Config {
            apps: apps.iter().map(|a| a.to_string()).collect(),
            custom: Vec::new(),
            terminal: Terminal::default(),
        }
    }

    fn palette(dark: bool) -> ThemeMsg {
        ThemeMsg::Palette(Pal::smooty(302.0, 0.14, Style::Vibrante, dark))
    }

    fn log(dir: &tempfile::TempDir) -> String {
        fs::read_to_string(dir.path().join("log")).unwrap_or_default()
    }

    #[test]
    fn starts_with_zen_status() {
        let (_dir, env) = session();
        let events = run(env, Vec::new());
        assert!(matches!(&events[..], [Event::Zen { .. }]), "{events:?}");
    }

    #[test]
    fn zen_status_again_when_config_turns_zen_on() {
        let (dir, env) = session();
        let states = |events: &[Event]| -> Vec<String> {
            events
                .iter()
                .filter_map(|event| match event {
                    Event::Zen { state, .. } => Some(state.clone()),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(
            states(&run(env.clone(), vec![config(&["kitty"])])),
            ["sin_zen"]
        );
        // El perfil aparece después de que el núcleo arrancó.
        let (tx, rx) = std::sync::mpsc::channel();
        let root = dir.path().join(".var/app/app.zen_browser.zen/.zen");
        let events = std::cell::RefCell::new(Vec::new());
        tx.send(config(&["zen"])).unwrap();
        drop(tx);
        worker(env, rx, &|event| {
            // Con el primer estado ya emitido, la persona abre Zen.
            fs::create_dir_all(root.join("x.default")).unwrap();
            fs::write(root.join("profiles.ini"), "[Install1]\nDefault=x.default\n").unwrap();
            events.borrow_mut().push(event);
        });
        assert_eq!(states(&events.borrow()), ["sin_zen", "flatpak"]);
    }

    #[test]
    fn zen_error_survives_the_next_config() {
        let (dir, env) = session();
        let root = dir.path().join(".var/app/app.zen_browser.zen/.zen");
        // Una carpeta donde va `user.js`: el perfil no se puede preparar.
        fs::create_dir_all(root.join("x.default/user.js")).unwrap();
        fs::write(root.join("profiles.ini"), "[Install1]\nDefault=x.default\n").unwrap();
        let msgs = vec![ThemeMsg::Zen(Secret(String::new())), config(&["zen"])];
        let events = run(env, msgs);
        let last = events.iter().rev().find_map(|event| match event {
            Event::Zen { state, msg } => Some((state.as_str(), msg.as_str())),
            _ => None,
        });
        let (state, msg) = last.expect("sin estado de Zen");
        assert_eq!(state, "flatpak");
        assert!(msg.contains("user.js"), "{events:?}");
    }

    #[test]
    fn needs_palette_and_config() {
        let (dir, env) = session();
        assert!(themes(&run(env.clone(), vec![config(&["kitty"])])).is_empty());
        assert!(themes(&run(env.clone(), vec![palette(true)])).is_empty());
        assert!(!dir.path().join(".config").exists());
        let events = run(env, vec![palette(true), config(&["kitty"])]);
        assert_eq!(themes(&events).len(), 1, "{events:?}");
    }

    #[test]
    fn after_actions_run_for_what_changed() {
        let (dir, env) = session();
        let msgs = vec![config(&["kitty", "gtk"]), palette(true)];
        run(env.clone(), msgs.clone());
        let first = "pkill -USR1 -x kitty\n\
                     gsettings set org.gnome.desktop.interface color-scheme prefer-dark\n";
        assert_eq!(log(&dir), first);
        // Sin cambios no se vuelve a avisar.
        run(env, msgs);
        assert_eq!(log(&dir), first);
    }

    #[test]
    fn link_adds_the_line_and_reports_it() {
        let (dir, env) = session();
        let events = run(env.clone(), vec![ThemeMsg::Link("kitty".into())]);
        let rows = themes(&events);
        assert!(rows[0][0].linked, "{events:?}");
        assert!(dir.path().join(".config/kitty/kitty.conf").is_file());
        assert_eq!(log(&dir), "pkill -USR1 -x kitty\n");

        let events = run(env, vec![ThemeMsg::Link("zen".into())]);
        assert!(
            events.iter().any(|event| matches!(
                event,
                Event::Error { source: Some(source), .. } if source == "themes"
            )),
            "{events:?}"
        );
    }

    #[test]
    fn zen_flatpak_install_writes_colors_in_profile() {
        let (dir, env) = session();
        let root = dir.path().join(".var/app/app.zen_browser.zen/.zen");
        fs::create_dir_all(root.join("x.default")).unwrap();
        fs::write(root.join("profiles.ini"), "[Install1]\nDefault=x.default\n").unwrap();
        let msgs = vec![
            palette(true),
            config(&["zen"]),
            ThemeMsg::Zen(Secret("clave".into())),
        ];
        let events = run(env, msgs);
        assert!(
            events.iter().any(
                |event| matches!(event, Event::Zen { state, msg } if state == "flatpak" && msg.is_empty())
            ),
            "{events:?}"
        );
        let copy = root.join("x.default/chrome/smooty/userChrome.css");
        let theme = dir.path().join(".config/smooty/themes/zen/userChrome.css");
        assert_eq!(fs::read(copy).unwrap(), fs::read(theme).unwrap());
    }

    #[test]
    fn zen_and_nvim_answer() {
        let (_dir, env) = session();
        let events = run(
            env,
            vec![ThemeMsg::Zen(Secret("clave".into())), ThemeMsg::Nvim(false)],
        );
        assert!(
            matches!(
                &events[..],
                [Event::Zen { .. }, Event::Zen { .. }, Event::Nvim { .. }]
            ),
            "{events:?}"
        );
    }
}
