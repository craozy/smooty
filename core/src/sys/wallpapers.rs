//! La carpeta de fondos, vigilada mientras se mira.

use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, SystemTime};

use crate::compositor::Env;
use crate::proto::Event;

/// Quién es, en los errores.
const SOURCE: &str = "wallpapers";

/// Cada cuánto se mira si la carpeta cambió.
const TICK: Duration = Duration::from_secs(1);

/// Cuántas imágenes se listan como mucho.
const MAX: usize = 60;

/// Pedidos para el trabajador de la carpeta de fondos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WallMsg {
    /// Empieza o deja de mirar la carpeta.
    Watch(bool),
    /// La carpeta elegida (`""` es la de fábrica).
    Dir(String),
}

/// La carpeta de fábrica: `Wallpapers` dentro de la de imágenes que diga `user_dirs`
/// (el texto de `user-dirs.dirs`), o de `~/Pictures`.
pub fn default_dir(home: &Path, user_dirs: &str) -> PathBuf {
    pictures(home, user_dirs)
        .unwrap_or_else(|| home.join("Pictures"))
        .join("Wallpapers")
}

/// La carpeta de imágenes de `user_dirs`, como la lee la shell (`core/dirs.js`): una
/// que apunta a `home` está apagada.
fn pictures(home: &Path, user_dirs: &str) -> Option<PathBuf> {
    let value = user_dirs.lines().rev().find_map(|line| {
        let rest = line.trim_start().strip_prefix("XDG_PICTURES_DIR")?;
        let quoted = rest.trim_start().strip_prefix('=')?.trim_start();
        Some(quoted.strip_prefix('"')?.split_once('"')?.0)
    })?;
    let dir = match value
        .strip_prefix("$HOME")
        .or_else(|| value.strip_prefix("${HOME}"))
    {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => home.join(value),
    };
    (dir != home).then_some(dir)
}

/// Las imágenes de `dir`, de la más nueva a la más vieja, hasta 60.
pub fn list(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut images: Vec<(SystemTime, String)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let extension = path.extension()?.to_str()?.to_ascii_lowercase();
            if !matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "webp") {
                return None;
            }
            // Sigue los enlaces: vale lo que haya del otro lado.
            let meta = fs::metadata(&path).ok().filter(|meta| meta.is_file())?;
            Some((
                meta.modified().ok()?,
                path.into_os_string().into_string().ok()?,
            ))
        })
        .collect();
    images.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    images.into_iter().take(MAX).map(|(_, path)| path).collect()
}

/// La carpeta que nombra `chosen`: `""` es la de fábrica y `~/` es `home`.
pub(crate) fn resolve(home: &Path, chosen: &str) -> PathBuf {
    if chosen.is_empty() {
        let user_dirs = fs::read_to_string(home.join(".config/user-dirs.dirs"));
        return default_dir(home, &user_dirs.unwrap_or_default());
    }
    match chosen.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => home.join(chosen),
    }
}

/// Lo que sabe el trabajador.
struct Folder {
    home: PathBuf,
    dir: PathBuf,
    watched: bool,
    /// La fecha de la carpeta cuando se listó; `None` si hay que listarla igual.
    seen: Option<Option<SystemTime>>,
}

impl Folder {
    fn handle(&mut self, msg: WallMsg, emit: &dyn Fn(Event)) {
        match msg {
            WallMsg::Watch(watched) => {
                self.watched = watched;
                self.seen = None;
            }
            WallMsg::Dir(chosen) => {
                self.dir = resolve(&self.home, &chosen);
                self.seen = None;
                if let Err(e) = fs::create_dir_all(&self.dir) {
                    emit(Event::error_from(
                        SOURCE,
                        format!("no se pudo crear la carpeta de fondos: {e}"),
                    ));
                }
            }
        }
    }

    /// Si se está mirando y la carpeta cambió, emite lo que tiene.
    fn check(&mut self, emit: &dyn Fn(Event)) {
        if !self.watched {
            return;
        }
        // La fecha se lee antes que la lista: lo que cambie en el medio se ve después.
        let modified = fs::metadata(&self.dir)
            .and_then(|meta| meta.modified())
            .ok();
        if self.seen == Some(modified) {
            return;
        }
        self.seen = Some(modified);
        emit(Event::Wallpapers {
            dir: self.dir.to_string_lossy().into_owned(),
            files: list(&self.dir),
        });
    }
}

/// Atiende los pedidos hasta que se suelta el `Sender`.
pub fn worker(env: Env, rx: Receiver<WallMsg>, emit: &dyn Fn(Event)) {
    let home = PathBuf::from(env.get("HOME").map_or("", String::as_str));
    let mut folder = Folder {
        dir: resolve(&home, ""),
        home,
        watched: false,
        seen: None,
    };
    loop {
        let msg = match rx.recv_timeout(TICK) {
            Ok(msg) => Some(msg),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let job = AssertUnwindSafe(|| {
            if let Some(msg) = msg {
                folder.handle(msg, emit);
            }
            folder.check(emit);
        });
        if panic::catch_unwind(job).is_err() {
            emit(Event::error_from(SOURCE, "falló la carpeta de fondos"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::sync::mpsc::{self, Sender};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, UNIX_EPOCH};

    /// Crea `name` en `dir` con `secs` como fecha de modificación.
    fn put(dir: &Path, name: &str, secs: u64) {
        let file = File::create(dir.join(name)).unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_secs(secs))
            .unwrap();
    }

    fn path(dir: &Path, name: &str) -> String {
        dir.join(name).to_str().unwrap().to_string()
    }

    #[test]
    fn default_dir_from_user_dirs() {
        let home = Path::new("/h");
        let at = |text: &str| default_dir(home, text);
        assert_eq!(
            at("# x\nXDG_PICTURES_DIR=\"$HOME/Imágenes\"\n"),
            Path::new("/h/Imágenes/Wallpapers")
        );
        assert_eq!(
            at("XDG_PICTURES_DIR=\"${HOME}/Fotos/\""),
            Path::new("/h/Fotos/Wallpapers")
        );
        assert_eq!(
            at("XDG_PICTURES_DIR=\"/datos/fotos\""),
            Path::new("/datos/fotos/Wallpapers")
        );
        // Sin línea, comentada o apuntando a home (así se apaga): la de siempre.
        for text in [
            "",
            "XDG_VIDEOS_DIR=\"$HOME/V\"",
            "#XDG_PICTURES_DIR=\"$HOME/X\"",
            "XDG_PICTURES_DIR=\"$HOME/\"",
        ] {
            assert_eq!(at(text), Path::new("/h/Pictures/Wallpapers"), "{text}");
        }
    }

    #[test]
    fn list_filters_and_orders() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        put(dir, "vieja.jpg", 100);
        put(dir, "nueva.PNG", 400);
        put(dir, "media.Jpeg", 300);
        put(dir, "otra.webp", 200);
        put(dir, "notas.txt", 500);
        put(dir, "sin_extension", 500);
        std::fs::create_dir(dir.join("carpeta.png")).unwrap();
        assert_eq!(
            list(dir),
            ["nueva.PNG", "media.Jpeg", "otra.webp", "vieja.jpg"].map(|n| path(dir, n))
        );
        for i in 0..70 {
            put(dir, &format!("{i:02}.png"), 1000 + i);
        }
        let files = list(dir);
        assert_eq!(files.len(), 60);
        assert_eq!(files[0], path(dir, "69.png"));
        assert_eq!(files[59], path(dir, "10.png"));
        assert_eq!(list(&dir.join("no-existe")), Vec::<String>::new());
    }

    /// El trabajador en su hilo, con `home` como HOME, y los eventos que emite.
    fn start(home: &Path) -> (Sender<WallMsg>, Receiver<Event>, JoinHandle<()>) {
        let env = Env::from([("HOME".to_string(), home.to_str().unwrap().to_string())]);
        let (tx, rx) = mpsc::channel();
        let (events, got) = mpsc::channel();
        let thread = thread::spawn(move || {
            worker(env, rx, &|e| {
                let _ = events.send(e);
            });
        });
        (tx, got, thread)
    }

    fn next(got: &Receiver<Event>) -> (String, Vec<String>) {
        match got.recv_timeout(Duration::from_secs(3)) {
            Ok(Event::Wallpapers { dir, files }) => (dir, files),
            other => panic!("esperaba la carpeta, llegó {other:?}"),
        }
    }

    #[test]
    fn worker_emits_on_change() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("fondos");
        std::fs::create_dir(&dir).unwrap();
        put(&dir, "a.png", 100);
        let (tx, got, thread) = start(tmp.path());
        tx.send(WallMsg::Dir(dir.to_str().unwrap().into())).unwrap();
        tx.send(WallMsg::Watch(true)).unwrap();
        assert_eq!(
            next(&got),
            (dir.to_str().unwrap().into(), vec![path(&dir, "a.png")])
        );
        // Sin cambios no repite.
        assert!(got.recv_timeout(Duration::from_millis(1500)).is_err());
        std::fs::copy(dir.join("a.png"), dir.join("b.png")).unwrap();
        assert_eq!(next(&got).1, [path(&dir, "b.png"), path(&dir, "a.png")]);

        // Al dejar de mirar no emite; al volver, emite aunque no haya cambiado.
        tx.send(WallMsg::Watch(false)).unwrap();
        put(&dir, "c.png", 1);
        assert!(got.recv_timeout(Duration::from_millis(1500)).is_err());
        tx.send(WallMsg::Watch(true)).unwrap();
        assert_eq!(next(&got).1.len(), 3);
        drop(tx);
        thread.join().unwrap();
    }

    #[test]
    fn worker_resolves_and_creates_the_chosen_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        std::fs::create_dir(home.join(".config")).unwrap();
        std::fs::write(
            home.join(".config/user-dirs.dirs"),
            "XDG_PICTURES_DIR=\"$HOME/Fotos\"\n",
        )
        .unwrap();
        let (tx, got, thread) = start(home);
        tx.send(WallMsg::Watch(true)).unwrap();
        // Mirar sola no crea nada.
        assert_eq!(next(&got), (path(home, "Fotos/Wallpapers"), vec![]));
        assert!(!home.join("Fotos").exists());

        tx.send(WallMsg::Dir(String::new())).unwrap();
        // La carpeta apareció: cambió su fecha.
        assert_eq!(next(&got), (path(home, "Fotos/Wallpapers"), vec![]));
        assert!(home.join("Fotos/Wallpapers").is_dir());

        tx.send(WallMsg::Dir("~/mios".into())).unwrap();
        assert_eq!(next(&got), (path(home, "mios"), vec![]));
        assert!(home.join("mios").is_dir());
        drop(tx);
        thread.join().unwrap();
    }

    #[test]
    fn worker_reports_a_dir_it_cannot_create() {
        let tmp = tempfile::tempdir().unwrap();
        put(tmp.path(), "archivo", 1);
        let (tx, got, thread) = start(tmp.path());
        tx.send(WallMsg::Dir("~/archivo/fondos".into())).unwrap();
        let event = got.recv_timeout(Duration::from_secs(3)).unwrap();
        let Event::Error { msg, source } = event else {
            panic!("esperaba un error, llegó {event:?}");
        };
        assert!(
            msg.starts_with("no se pudo crear la carpeta de fondos: "),
            "{msg}"
        );
        assert_eq!(source.as_deref(), Some("wallpapers"));
        drop(tx);
        thread.join().unwrap();
    }
}
