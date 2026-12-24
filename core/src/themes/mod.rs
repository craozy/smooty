//! Temas para otras apps: plantillas con la sintaxis de matugen llenas con la paleta.

pub mod apps;
pub mod gtk;
pub mod matugen;
pub mod nvim;
pub mod roles;
pub mod template;
pub mod zen;

use std::collections::BTreeMap;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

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

    /// Los colores del modo oscuro, sea cual sea el modo en uso.
    pub fn on_black(&self) -> &BTreeMap<String, String> {
        if self.dark { &self.colors } else { &self.other }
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

/// Cada cuánto se vuelve a mirar si apareció el perfil de Zen (con Zen prendido y sin
/// perfil). Es barato: leer hasta cuatro `profiles.ini`.
const ZEN_RETRY: Duration = Duration::from_secs(10);

/// Atiende los pedidos hasta que se suelta el `Sender`. Con la última paleta y la
/// última configuración escribe los temas; al arrancar, y cuando la configuración trae
/// Zen prendido, cuenta cómo está Zen y, si su perfil está sin preparar, lo prepara solo.
/// Mientras Zen está prendido y sin perfil, lo vuelve a mirar cada [`ZEN_RETRY`].
pub fn worker(env: Env, rx: Receiver<ThemeMsg>, emit: &dyn Fn(Event)) {
    watch(env, rx, emit, ZEN_RETRY)
}

fn watch(env: Env, rx: Receiver<ThemeMsg>, emit: &dyn Fn(Event), every: Duration) {
    let mut themes = Themes {
        paths: Paths::from_env(&env),
        env,
        pal: None,
        config: None,
        zen: None,
    };
    themes.shielded(emit, |themes| {
        themes.zen_status(emit);
    });
    // Cuándo toca volver a mirar Zen: no se corre con cada pedido que llega.
    let mut next_check: Option<Instant> = None;
    loop {
        let msg = if themes.waiting_for_zen() {
            let due = *next_check.get_or_insert_with(|| Instant::now() + every);
            let left = due.saturating_duration_since(Instant::now());
            // Ya es la hora: primero se mira, aunque haya pedidos esperando.
            let msg = match left.is_zero() {
                true => Err(RecvTimeoutError::Timeout),
                false => rx.recv_timeout(left),
            };
            match msg {
                Ok(msg) => Some(msg),
                Err(RecvTimeoutError::Timeout) => {
                    next_check = None;
                    None
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            next_check = None;
            match rx.recv() {
                Ok(msg) => Some(msg),
                Err(_) => break,
            }
        };
        themes.shielded(emit, |themes| match msg {
            Some(msg) => themes.handle(msg, emit),
            // Pasó el rato sin pedidos: se vuelve a mirar Zen.
            None => {
                if themes.zen_status(emit) {
                    themes.apply(emit);
                }
            }
        });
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
                self.config = Some((apps, custom, terminal));
                // Al prender Zen se vuelve a mirar: su perfil puede haber aparecido.
                if self.zen_on() {
                    self.zen_status(emit);
                }
                self.apply(emit);
            }
            ThemeMsg::Link(id) => self.link(&id, emit),
            ThemeMsg::Zen(password) => {
                let Some(paths) = &self.paths else {
                    return emit(no_home());
                };
                let event = zen::install(
                    &paths.home,
                    &paths.config,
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

    /// Si los colores de Zen están prendidos.
    fn zen_on(&self) -> bool {
        let on = self.config.as_ref().map_or(&[][..], |(on, _, _)| on);
        on.iter().any(|app| app == "zen")
    }

    /// Si hay que seguir mirando hasta que aparezca el perfil de Zen.
    fn waiting_for_zen(&self) -> bool {
        self.zen_on() && matches!(&self.zen, Some(Event::Zen { state, .. }) if state == "sin_zen")
    }

    /// Cuenta cómo está Zen; con Zen prendido y su perfil sin preparar, antes lo prepara
    /// (sin `sudo`: si falta el cargador, queda `falta_cargador`). Emite solo si cambió el
    /// estado desde el último aviso (repetirlo borraría el error de la instalación) o si
    /// prepararlo falló. Devuelve si preparó el perfil.
    fn zen_status(&mut self, emit: &dyn Fn(Event)) -> bool {
        let Some(paths) = &self.paths else {
            return false;
        };
        let (home, config) = (paths.home.clone(), paths.config.clone());
        let prepared = match self.zen_on() && zen::needs_prepare(&home, &config) {
            true => Some(zen::prepare_found(&home, &config, &date::today())),
            false => None,
        };
        let mut event = zen::status(&home, &config, &|prog| self.which(prog));
        let state = |event: &Event| match event {
            Event::Zen { state, .. } => Some(state.clone()),
            _ => None,
        };
        let failed = match (&prepared, &mut event) {
            (Some(Err(err)), Event::Zen { msg, .. }) => {
                *msg = err.clone();
                true
            }
            _ => false,
        };
        if failed || self.zen.as_ref().and_then(state) != state(&event) {
            self.zen = Some(event.clone());
            emit(event);
        }
        matches!(prepared, Some(Ok(_)))
    }

    /// Escribe los temas, avisa a las apps que cambiaron y emite las filas. Sin paleta
    /// o sin configuración no hace nada y devuelve `false`.
    fn apply(&self, emit: &dyn Fn(Event)) -> bool {
        let (Some(paths), Some(pal), Some((on, custom, terminal))) =
            (&self.paths, &self.pal, &self.config)
        else {
            return false;
        };
        let (mut apps, changed) = apps::render_changed(paths, pal, on, custom, terminal);
        for id in changed {
            self.reload(id);
        }
        // Las apps GTK, sin botones de ventana con el tema de GTK prendido.
        let gtk_on = on.iter().any(|app| app == "gtk");
        let gsettings = |args: &[&str]| self.gsettings(args);
        if let Err(msg) = gtk::buttons(&paths.home, gtk_on, &gsettings, &date::today())
            && let Some(row) = apps.iter_mut().find(|row| row.id == "gtk")
        {
            row.msg = [row.msg.as_str(), &msg]
                .into_iter()
                .filter(|m| !m.is_empty())
                .collect::<Vec<_>>()
                .join("; ");
        }
        emit(Event::Themes { apps });
        true
    }

    fn gsettings(&self, args: &[&str]) -> io::Result<String> {
        let prog = self
            .which("gsettings")
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no está gsettings"))?;
        cmd::run(prog, args, RELOAD)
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

    fn zen_states(events: &[Event]) -> Vec<String> {
        events
            .iter()
            .filter_map(|event| match event {
                Event::Zen { state, .. } => Some(state.clone()),
                _ => None,
            })
            .collect()
    }

    /// Un perfil nativo de Zen sin preparar, en `~/.zen`.
    fn zen_profile(home: &Path) -> std::path::PathBuf {
        let profile = home.join(".zen/x.default");
        fs::create_dir_all(&profile).unwrap();
        fs::write(
            home.join(".zen/profiles.ini"),
            "[Profile0]\nName=x\nIsRelative=1\nPath=x.default\nDefault=1\n",
        )
        .unwrap();
        profile
    }

    /// Con Zen prendido, un perfil sin preparar se prepara solo (sin `sudo`).
    #[test]
    fn zen_profile_prepared_by_itself_when_on() {
        let (dir, env) = session();
        let profile = zen_profile(dir.path());
        let events = run(env.clone(), vec![config(&["kitty"])]);
        assert_eq!(zen_states(&events), ["nada"]);
        assert!(!profile.join("user.js").exists());

        let events = run(env, vec![palette(true), config(&["zen"])]);
        assert_eq!(zen_states(&events), ["nada", "falta_cargador"]);
        let user = fs::read_to_string(profile.join("user.js")).unwrap();
        assert!(user.contains("zen.welcome-screen.seen"), "{user}");
    }

    /// Con `XDG_CONFIG_HOME` propio, el perfil de Zen se busca ahí.
    #[test]
    fn zen_profile_found_in_xdg_config_home() {
        let (dir, mut env) = session();
        let conf = dir.path().join("conf");
        env.insert("XDG_CONFIG_HOME".into(), conf.display().to_string());
        let profile = conf.join("zen/x.default");
        fs::create_dir_all(&profile).unwrap();
        fs::write(
            conf.join("zen/profiles.ini"),
            "[Profile0]\nName=x\nIsRelative=1\nPath=x.default\nDefault=1\n",
        )
        .unwrap();
        let events = run(env, vec![config(&["zen"])]);
        assert_eq!(zen_states(&events), ["nada", "falta_cargador"]);
        assert!(profile.join("user.js").is_file());
    }

    /// Mientras Zen está prendido y sin perfil, se vuelve a mirar cada tanto: cuando
    /// aparece, se prepara solo.
    #[test]
    fn zen_checked_again_until_its_profile_appears() {
        let (dir, env) = session();
        let home = dir.path().to_path_buf();
        let (tx, rx) = mpsc::channel();
        tx.send(config(&["zen"])).unwrap();
        let tx = RefCell::new(Some(tx));
        let events = RefCell::new(Vec::new());
        let start = std::time::Instant::now();
        let creator = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            zen_profile(&home)
        });
        watch(
            env,
            rx,
            &|event| {
                let found = matches!(&event, Event::Zen { state, .. } if state != "sin_zen");
                events.borrow_mut().push(event);
                // Al aparecer (o si no aparece nunca), se suelta el `Sender` y termina.
                if found || start.elapsed() > Duration::from_secs(10) {
                    tx.borrow_mut().take();
                }
            },
            Duration::from_millis(20),
        );
        let profile = creator.join().unwrap();
        assert_eq!(zen_states(&events.borrow()), ["sin_zen", "falta_cargador"]);
        let user = fs::read_to_string(profile.join("user.js")).unwrap();
        assert!(
            user.contains("toolkit.legacyUserProfileCustomizations"),
            "{user}"
        );
    }

    /// Aunque lleguen pedidos más seguido que el intervalo (una paleta que cambia), el
    /// perfil se vuelve a mirar a tiempo.
    #[test]
    fn zen_checked_again_while_other_requests_arrive() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        let (dir, env) = session();
        let home = dir.path().to_path_buf();
        let (tx, rx) = mpsc::channel();
        tx.send(config(&["zen"])).unwrap();
        let found = Arc::new(AtomicBool::new(false));
        let stop = found.clone();
        let sender = std::thread::spawn(move || {
            let start = std::time::Instant::now();
            let mut profile = None;
            // Una paleta cada 20 ms, hasta que aparece el perfil (o 3 s).
            while !stop.load(Ordering::SeqCst) && start.elapsed() < Duration::from_secs(3) {
                if profile.is_none() && start.elapsed() > Duration::from_millis(50) {
                    profile = Some(zen_profile(&home));
                }
                if tx.send(palette(true)).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            profile
        });
        let events = RefCell::new(Vec::new());
        watch(
            env,
            rx,
            &|event| {
                if matches!(&event, Event::Zen { state, .. } if state != "sin_zen") {
                    found.store(true, Ordering::SeqCst);
                }
                events.borrow_mut().push(event);
            },
            Duration::from_millis(100),
        );
        sender.join().unwrap();
        assert!(
            zen_states(&events.borrow()).contains(&"falta_cargador".to_string()),
            "{:?}",
            zen_states(&events.borrow())
        );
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
        // Los botones de ventana de GTK se miran en cada vuelta: no cuentan acá.
        let reloads = || -> String {
            let log = log(&dir);
            log.lines()
                .filter(|line| !line.contains("button-layout"))
                .map(|line| format!("{line}\n"))
                .collect()
        };
        let first = "pkill -USR1 -x kitty\n\
                     gsettings set org.gnome.desktop.interface color-scheme prefer-dark\n";
        assert_eq!(reloads(), first);
        // Sin cambios no se vuelve a avisar.
        run(env, msgs);
        assert_eq!(reloads(), first);
    }

    /// Con el tema de GTK prendido, las apps GTK no muestran los botones de ventana;
    /// apagado, vuelven.
    #[test]
    fn gtk_theme_hides_the_window_buttons() {
        let (dir, env) = session();
        let ini = dir.path().join(".config/gtk-4.0/settings.ini");
        run(env.clone(), vec![palette(true), config(&["gtk"])]);
        assert!(
            log(&dir).contains("gsettings get org.gnome.desktop.wm.preferences button-layout\n"),
            "{}",
            log(&dir)
        );
        assert_eq!(
            fs::read_to_string(&ini).unwrap(),
            "[Settings]\ngtk-decoration-layout=\n"
        );
        run(env, vec![palette(true), config(&["kitty"])]);
        // No existía: lo que dejó Smooty se va.
        assert!(!ini.exists());
        assert!(!dir.path().join(".config/smooty/gtk-botones.json").exists());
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
