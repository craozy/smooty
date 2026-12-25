//! La carpeta de fondos, vigilada mientras se mira, y las miniaturas de los fondos animados.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use crate::compositor::Env;
use crate::proto::Event;
use crate::sys::cmd;

/// Quién es, en los errores.
const SOURCE: &str = "wallpapers";

/// Cada cuánto se mira si la carpeta cambió.
const TICK: Duration = Duration::from_secs(1);

/// Cuántas imágenes se listan como mucho.
const MAX: usize = 60;

/// Las imágenes de fondo.
const IMAGES: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

/// Los fondos animados: videos cortos y GIF.
const ANIMATED: [&str; 4] = ["mp4", "webm", "mkv", "gif"];

/// Cuánto puede tardar ffmpeg en sacar el primer cuadro.
const FFMPEG_TIMEOUT: Duration = Duration::from_secs(30);

/// Las miniaturas de Smooty que no son de ningún fondo de la carpeta se borran pasado este tiempo.
const PRUNE_AGE: Duration = Duration::from_secs(30 * 86400);

/// Una miniatura que se usa se renueva si tiene más que esto.
const TOUCH_AGE: Duration = Duration::from_secs(86400);

/// Cuenta para que cada temporal tenga su nombre, aunque se hagan varias a la vez.
static TEMP: AtomicU64 = AtomicU64::new(0);

/// Las miniaturas que se están haciendo en este proceso (las piden la carpeta, la vista previa y
/// la paleta, cada una en su hilo): otro que pide la misma espera y usa esa.
static MAKING: (Mutex<BTreeSet<PathBuf>>, Condvar) = (Mutex::new(BTreeSet::new()), Condvar::new());

/// Los videos con los que ffmpeg falló, con su fecha: no se intenta de nuevo hasta que cambien.
static FAILED: Mutex<BTreeMap<String, SystemTime>> = Mutex::new(BTreeMap::new());

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// El turno para hacer una miniatura: mientras está, nadie más hace la misma.
struct Turn(PathBuf);

impl Turn {
    fn take(thumb: &Path) -> Turn {
        let (lock, done) = &MAKING;
        let mut making = locked(lock);
        while making.contains(thumb) {
            making = done.wait(making).unwrap_or_else(PoisonError::into_inner);
        }
        making.insert(thumb.to_path_buf());
        Turn(thumb.to_path_buf())
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let (lock, done) = &MAKING;
        locked(lock).remove(&self.0);
        done.notify_all();
    }
}

/// Si es una miniatura de Smooty (o su temporal), por el nombre.
fn ours(name: &str) -> bool {
    let hex = |s: &str| s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit());
    match name.strip_suffix(".png") {
        Some(stem) => hex(stem),
        None => {
            name.starts_with('.')
                && name.ends_with(".tmp")
                && hex(name[1..].split('.').next().unwrap_or(""))
        }
    }
}

/// La extensión de `path`, en minúsculas.
fn extension(path: &Path) -> Option<String> {
    Some(path.extension()?.to_str()?.to_ascii_lowercase())
}

/// Si `path` es un fondo animado, por su extensión.
pub fn animated(path: &str) -> bool {
    extension(Path::new(path)).is_some_and(|e| ANIMATED.contains(&e.as_str()))
}

/// FNV-1a de 64 bits. El nombre de la miniatura sale de la ruta del video, y la shell hace la
/// misma cuenta para encontrarla (`thumbOf` en wallpapers.js).
pub fn fnv64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}

/// Las miniaturas de los fondos animados (su primer cuadro, en PNG) en `~/.cache/smooty/thumbs/`,
/// hechas con ffmpeg si está.
pub struct Thumbs {
    dir: PathBuf,
    ffmpeg: Option<PathBuf>,
}

impl Thumbs {
    pub fn new(env: &Env) -> Self {
        let home = env.get("HOME").map_or("", String::as_str);
        Thumbs {
            dir: Path::new(home).join(".cache/smooty/thumbs"),
            // Sin HOME no se sabe dónde guardarlas: no se hacen.
            ffmpeg: cmd::which("ffmpeg", env.get("PATH").map(String::as_str))
                .filter(|_| !home.is_empty()),
        }
    }

    /// Dónde va la miniatura de `video`.
    pub fn path(&self, video: &str) -> PathBuf {
        self.dir
            .join(format!("{:016x}.png", fnv64(video.as_bytes())))
    }

    /// La miniatura de `video`, si ya está y no es más vieja que el video.
    /// Usarla la renueva (una vez por día como mucho): así `prune` borra solo las que nadie usa,
    /// también las de fondos puestos que no están en la lista de la carpeta.
    pub fn ready(&self, video: &str) -> Option<String> {
        let changed = fs::metadata(video).and_then(|m| m.modified()).ok()?;
        let thumb = self.path(video);
        let made = fs::metadata(&thumb).and_then(|m| m.modified()).ok()?;
        if made < changed {
            return None;
        }
        let now = SystemTime::now();
        if now.duration_since(made).is_ok_and(|age| age > TOUCH_AGE) {
            let _ = fs::File::options()
                .write(true)
                .open(&thumb)
                .and_then(|f| f.set_modified(now));
        }
        Some(thumb.to_string_lossy().into_owned())
    }

    /// La miniatura de `video`: la que hay o una nueva. Sin ffmpeg, o si falla, ninguna (y no
    /// se vuelve a intentar hasta que el video cambie). De a una por video en todo el proceso.
    pub fn make(&self, video: &str) -> Option<String> {
        if let Some(thumb) = self.ready(video) {
            return Some(thumb);
        }
        let ffmpeg = self.ffmpeg.as_ref()?;
        let changed = fs::metadata(video)
            .ok()
            .filter(|m| m.is_file())?
            .modified()
            .ok()?;
        let failed = || locked(&FAILED).get(video) == Some(&changed);
        if failed() {
            return None;
        }
        let thumb = self.path(video);
        let _turn = Turn::take(&thumb);
        // Mientras se esperaba, otro pudo hacerla (o fallar).
        if let Some(thumb) = self.ready(video) {
            return Some(thumb);
        }
        if failed() {
            return None;
        }
        fs::create_dir_all(&self.dir).ok()?;
        // Se escribe a un temporal propio y se renombra: nadie ve una a medio hacer.
        let name = thumb.file_name()?.to_string_lossy().into_owned();
        let n = TEMP.fetch_add(1, Ordering::Relaxed);
        let tmp = self
            .dir
            .join(format!(".{name}.{}.{n}.tmp", std::process::id()));
        let tmp_arg = tmp.to_str()?;
        // `file:` hace que la ruta se lea entera como un archivo, aunque empiece con `-` o
        // tenga `:`. Un cuadro, sin sonido, de 1920 de ancho como mucho.
        let input = format!("file:{video}");
        let args = [
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-i",
            &input,
            "-an",
            "-frames:v",
            "1",
            "-vf",
            "scale=w=min(1920\\,iw):h=-2",
            "-f",
            "image2",
            "-c:v",
            "png",
            tmp_arg,
        ];
        let made = cmd::run(ffmpeg, &args, FFMPEG_TIMEOUT).is_ok()
            && fs::metadata(&tmp).is_ok_and(|m| m.len() > 0)
            && fs::rename(&tmp, &thumb).is_ok();
        if !made {
            let _ = fs::remove_file(&tmp);
            locked(&FAILED).insert(video.to_string(), changed);
            return None;
        }
        locked(&FAILED).remove(video);
        Some(thumb.to_string_lossy().into_owned())
    }

    /// Borra las miniaturas de Smooty (y temporales) de más de 30 días que no son de los
    /// fondos de `keep`. Las que hagan falta de nuevo se vuelven a hacer.
    pub fn prune(&self, keep: &[String], now: SystemTime) {
        let keep: HashSet<PathBuf> = keep
            .iter()
            .filter(|f| animated(f))
            .map(|f| self.path(f))
            .collect();
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !ours(&entry.file_name().to_string_lossy()) || keep.contains(&path) {
                continue;
            }
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age > PRUNE_AGE));
            if old {
                let _ = fs::remove_file(&path);
            }
        }
    }

    /// Lo que se mira de un fondo para sacarle los colores: la imagen misma o, si es animado, su
    /// primer cuadro (el GIF mismo si no hay miniatura; un video sin miniatura, ninguno).
    pub fn still(&self, path: &str) -> Option<String> {
        if !animated(path) {
            return Some(path.to_string());
        }
        // Un GIF también se lee directo (su primer cuadro), aunque no haya ffmpeg.
        self.make(path).or_else(|| {
            (extension(Path::new(path)).as_deref() == Some("gif")).then(|| path.to_string())
        })
    }
}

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

/// Las imágenes y los fondos animados de `dir`, del más nuevo al más viejo, hasta 60.
pub fn list(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut images: Vec<(SystemTime, String)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let ext = extension(&path)?;
            if !IMAGES.contains(&ext.as_str()) && !ANIMATED.contains(&ext.as_str()) {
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
    thumbs: Thumbs,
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

    /// Si se está mirando y la carpeta cambió, emite lo que tiene. Entre miniatura y miniatura
    /// mira si llegó un pedido: si llegó, deja las que faltan para después y lo devuelve.
    fn check(&mut self, emit: &dyn Fn(Event), rx: &Receiver<WallMsg>) -> Option<WallMsg> {
        if !self.watched {
            return None;
        }
        // La fecha se lee antes que la lista: lo que cambie en el medio se ve después.
        let modified = fs::metadata(&self.dir)
            .and_then(|meta| meta.modified())
            .ok();
        if self.seen == Some(modified) {
            return None;
        }
        self.seen = Some(modified);
        let dir = self.dir.to_string_lossy().into_owned();
        let files = list(&self.dir);
        let mut thumbs: BTreeMap<String, String> = files
            .iter()
            .filter(|f| animated(f))
            .filter_map(|f| Some((f.clone(), self.thumbs.ready(f)?)))
            .collect();
        emit(Event::Wallpapers {
            dir: dir.clone(),
            files: files.clone(),
            thumbs: thumbs.clone(),
        });
        // Las miniaturas que faltan se hacen después de mostrar la lista, y se manda de nuevo.
        let missing: Vec<&String> = files
            .iter()
            .filter(|f| animated(f) && !thumbs.contains_key(*f))
            .collect();
        let mut made = false;
        let mut asked = None;
        for file in missing {
            match rx.try_recv() {
                Ok(msg) => {
                    asked = Some(msg);
                    break;
                }
                Err(TryRecvError::Disconnected) => break,
                Err(TryRecvError::Empty) => {}
            }
            if let Some(thumb) = self.thumbs.make(file) {
                thumbs.insert(file.clone(), thumb);
                made = true;
            }
        }
        // Una lista vacía (o una carpeta que no se pudo leer) no dice qué sobra.
        if asked.is_none() && !files.is_empty() {
            self.thumbs.prune(&files, SystemTime::now());
        }
        if made {
            emit(Event::Wallpapers { dir, files, thumbs });
        }
        asked
    }
}

/// Atiende los pedidos hasta que se suelta el `Sender`.
pub fn worker(env: Env, rx: Receiver<WallMsg>, emit: &dyn Fn(Event)) {
    let home = PathBuf::from(env.get("HOME").map_or("", String::as_str));
    let mut folder = Folder {
        thumbs: Thumbs::new(&env),
        dir: resolve(&home, ""),
        home,
        watched: false,
        seen: None,
    };
    // Un pedido que llegó mientras se hacían las miniaturas.
    let mut asked: Option<WallMsg> = None;
    loop {
        let msg = match asked.take() {
            Some(msg) => Some(msg),
            None => match rx.recv_timeout(TICK) {
                Ok(msg) => Some(msg),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            },
        };
        let job = AssertUnwindSafe(|| {
            if let Some(msg) = msg {
                folder.handle(msg, emit);
            }
            folder.check(emit, &rx)
        });
        match panic::catch_unwind(job) {
            Ok(next) => asked = next,
            Err(_) => emit(Event::error_from(SOURCE, "falló la carpeta de fondos")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys::cmd;
    use std::collections::BTreeMap;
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
    fn list_takes_short_videos_and_gifs() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        put(dir, "mar.mp4", 100);
        put(dir, "humo.WEBM", 200);
        put(dir, "lluvia.mkv", 300);
        put(dir, "gato.gif", 400);
        put(dir, "viejo.avi", 500);
        put(dir, "foto.png", 50);
        assert_eq!(
            list(dir),
            ["gato.gif", "lluvia.mkv", "humo.WEBM", "mar.mp4", "foto.png"].map(|n| path(dir, n))
        );
        for p in ["/a/mar.mp4", "/a/b.WebM", "/a/c.mkv", "/a/d.GIF"] {
            assert!(animated(p), "{p}");
        }
        for p in ["/a/mar.png", "/a/b.jpg", "/a/mp4", "/a/c.avi", ""] {
            assert!(!animated(p), "{p}");
        }
    }

    #[test]
    fn thumb_name_is_the_fnv_of_the_path() {
        // La misma cuenta que hace la shell (wallpapers.js), con la ruta en UTF-8.
        assert_eq!(fnv64(b""), 0xcbf29ce484222325);
        assert_eq!(fnv64(b"a"), 0xaf63dc4c8601ec8c);
        let thumbs = Thumbs::new(&Env::from([("HOME".into(), "/home/ana".into())]));
        assert_eq!(
            thumbs.path("/home/ana/Imágenes/Wallpapers/mar #1.mp4"),
            Path::new("/home/ana/.cache/smooty/thumbs/a30c352aba59a9c5.png")
        );
    }

    /// Un ffmpeg de mentira que anota sus argumentos (uno por línea) en `args` y deja en la
    /// salida (el último) una copia de `png`; con `fail`, deja algo a medias y falla.
    fn fake_ffmpeg(bin: &Path, png: &Path, fail: bool) {
        fake_ffmpeg_after(bin, png, fail, "");
    }

    /// Como `fake_ffmpeg`, pero corre `before` (un `sleep`, por ejemplo) antes de escribir.
    fn fake_ffmpeg_after(bin: &Path, png: &Path, fail: bool, before: &str) {
        std::fs::create_dir_all(bin).unwrap();
        let end = if fail {
            "echo roto > \"$out\"; exit 1".to_string()
        } else {
            format!("cp '{}' \"$out\"", png.display())
        };
        let body = format!(
            "for a; do out=$a; printf '%s\\n' \"$a\" >> '{}/args'; done\necho . >> '{}/runs'\n{before}\n{end}",
            bin.display(),
            bin.display()
        );
        let path = bin.join("ffmpeg");
        let status = std::process::Command::new("sh")
            .args([
                "-c",
                "printf '#!/bin/sh\\n%s\\n' \"$1\" > \"$0\" && chmod +x \"$0\"",
            ])
            .arg(&path)
            .arg(body)
            .status()
            .unwrap();
        assert!(status.success());
    }

    fn runs(bin: &Path) -> usize {
        std::fs::read_to_string(bin.join("runs"))
            .map(|s| s.lines().count())
            .unwrap_or(0)
    }

    fn env_with(home: &Path, bin: &Path) -> Env {
        Env::from([
            ("HOME".into(), home.display().to_string()),
            ("PATH".into(), bin.display().to_string()),
        ])
    }

    const PNG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/clip/punto.png");

    #[test]
    fn thumb_with_ffmpeg_is_the_first_frame() {
        let tmp = tempfile::tempdir().unwrap();
        let (home, bin) = (tmp.path().join("home"), tmp.path().join("bin"));
        fake_ffmpeg(&bin, Path::new(PNG), false);
        let video = tmp.path().join("-raro $(x).mp4");
        put(tmp.path(), "-raro $(x).mp4", 100);
        let video = video.to_str().unwrap();
        let thumbs = Thumbs::new(&env_with(&home, &bin));
        assert_eq!(thumbs.ready(video), None);
        let made = thumbs.make(video).unwrap();
        assert_eq!(Path::new(&made), thumbs.path(video));
        assert_eq!(std::fs::read(&made).unwrap(), std::fs::read(PNG).unwrap());
        // La ruta va entera y como archivo (no la lee como una opción), sin sonido, un cuadro.
        let args = std::fs::read_to_string(bin.join("args")).unwrap();
        let args: Vec<&str> = args.lines().collect();
        assert!(args.contains(&format!("file:{video}").as_str()), "{args:?}");
        for a in ["-nostdin", "-frames:v", "1", "-an", "-y"] {
            assert!(args.contains(&a), "{a}: {args:?}");
        }
        // Se escribe a un temporal y se renombra: no queda nada más en la carpeta.
        assert!(args.last().unwrap().ends_with(".tmp"), "{args:?}");
        let names: Vec<_> = std::fs::read_dir(home.join(".cache/smooty/thumbs"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
        // Ya hecha, no se vuelve a hacer; si el video cambia, sí.
        assert_eq!(thumbs.ready(video).as_deref(), Some(made.as_str()));
        assert_eq!(thumbs.make(video).as_deref(), Some(made.as_str()));
        assert_eq!(runs(&bin), 1);
        let later = SystemTime::now() + Duration::from_secs(60);
        File::options()
            .write(true)
            .open(video)
            .unwrap()
            .set_modified(later)
            .unwrap();
        assert_eq!(thumbs.ready(video), None);
        assert_eq!(thumbs.make(video).as_deref(), Some(made.as_str()));
        assert_eq!(runs(&bin), 2);
    }

    #[test]
    fn without_ffmpeg_or_when_it_fails_there_is_no_thumb() {
        let tmp = tempfile::tempdir().unwrap();
        let (home, bin) = (tmp.path().join("home"), tmp.path().join("bin"));
        put(tmp.path(), "mar.webm", 100);
        let video = path(tmp.path(), "mar.webm");
        std::fs::create_dir_all(&bin).unwrap();
        let sin = Thumbs::new(&env_with(&home, &bin));
        assert_eq!(sin.make(&video), None);
        assert!(!home.join(".cache").exists());
        fake_ffmpeg(&bin, Path::new(PNG), true);
        let falla = Thumbs::new(&env_with(&home, &bin));
        assert_eq!(falla.make(&video), None);
        // Lo que dejó a medias se borra.
        let left: Vec<_> = std::fs::read_dir(home.join(".cache/smooty/thumbs"))
            .unwrap()
            .collect();
        assert!(left.is_empty(), "{left:?}");
        // Un video que no existe, tampoco.
        assert_eq!(falla.make("/no/existe.mp4"), None);
    }

    #[test]
    fn one_ffmpeg_per_video_at_a_time() {
        let tmp = tempfile::tempdir().unwrap();
        let (home, bin) = (tmp.path().join("home"), tmp.path().join("bin"));
        fake_ffmpeg_after(&bin, Path::new(PNG), false, "sleep 0.4");
        put(tmp.path(), "mar.mp4", 100);
        let video = path(tmp.path(), "mar.mp4");
        // Tres que la piden a la vez (la carpeta, la vista previa y la paleta): se hace una vez.
        let env = env_with(&home, &bin);
        let got: Vec<Option<String>> = thread::scope(|s| {
            let hilos: Vec<_> = (0..3)
                .map(|_| s.spawn(|| Thumbs::new(&env).make(&video)))
                .collect();
            hilos.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let want = Thumbs::new(&env).path(&video);
        for g in &got {
            assert_eq!(g.as_deref(), want.to_str());
        }
        assert_eq!(runs(&bin), 1);
        assert_eq!(std::fs::read(&want).unwrap(), std::fs::read(PNG).unwrap());
    }

    #[test]
    fn temp_names_are_not_shared() {
        let tmp = tempfile::tempdir().unwrap();
        let (home, bin) = (tmp.path().join("home"), tmp.path().join("bin"));
        fake_ffmpeg(&bin, Path::new(PNG), false);
        let thumbs = Thumbs::new(&env_with(&home, &bin));
        for name in ["a.mp4", "b.mp4"] {
            put(tmp.path(), name, 100);
            thumbs.make(&path(tmp.path(), name)).unwrap();
        }
        let args = std::fs::read_to_string(bin.join("args")).unwrap();
        let temps: Vec<&str> = args.lines().filter(|a| a.ends_with(".tmp")).collect();
        assert_eq!(temps.len(), 2);
        assert_ne!(temps[0], temps[1]);
        // Uno nuevo para el mismo video tampoco repite el nombre.
        let again = Thumbs::new(&env_with(&home, &bin));
        File::options()
            .write(true)
            .open(tmp.path().join("a.mp4"))
            .unwrap()
            .set_modified(SystemTime::now() + Duration::from_secs(60))
            .unwrap();
        again.make(&path(tmp.path(), "a.mp4")).unwrap();
        let args = std::fs::read_to_string(bin.join("args")).unwrap();
        let temps: Vec<&str> = args.lines().filter(|a| a.ends_with(".tmp")).collect();
        assert_eq!(temps.len(), 3);
        assert!(temps[2] != temps[0] && temps[2] != temps[1], "{temps:?}");
    }

    #[test]
    fn a_failure_is_remembered_until_the_video_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let (home, bin) = (tmp.path().join("home"), tmp.path().join("bin"));
        fake_ffmpeg(&bin, Path::new(PNG), true);
        put(tmp.path(), "roto.mkv", 100);
        let video = path(tmp.path(), "roto.mkv");
        let env = env_with(&home, &bin);
        assert_eq!(Thumbs::new(&env).make(&video), None);
        // Otro que la pide (otro hilo, otro `Thumbs`) no lo vuelve a intentar.
        assert_eq!(Thumbs::new(&env).make(&video), None);
        assert_eq!(runs(&bin), 1);
        // Cambió el video: sí.
        put(tmp.path(), "roto.mkv", 200);
        assert_eq!(Thumbs::new(&env).make(&video), None);
        assert_eq!(runs(&bin), 2);
    }

    #[test]
    fn a_thumb_in_use_is_not_pruned() {
        // La de un fondo puesto (la pide la paleta) que no está entre los listados: usarla la
        // renueva, así no se borra.
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let thumbs = Thumbs::new(&Env::from([("HOME".into(), home.display().to_string())]));
        put(tmp.path(), "puesto.mp4", 100);
        let video = path(tmp.path(), "puesto.mp4");
        let thumb = thumbs.path(&video);
        std::fs::create_dir_all(thumb.parent().unwrap()).unwrap();
        let now = SystemTime::now();
        File::create(&thumb)
            .unwrap()
            .set_modified(now - Duration::from_secs(40 * 86400))
            .unwrap();
        assert!(thumbs.ready(&video).is_some());
        thumbs.prune(&[], now);
        assert!(thumb.exists());
    }

    #[test]
    fn an_empty_listing_prunes_nothing() {
        // La carpeta vacía (o que no se pudo leer, por ejemplo un disco sin montar) no dice qué
        // miniaturas sobran.
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let dir = tmp.path().join("fondos");
        std::fs::create_dir(&dir).unwrap();
        let viejo = home.join(".cache/smooty/thumbs/0123456789abcdef.png");
        std::fs::create_dir_all(viejo.parent().unwrap()).unwrap();
        File::create(&viejo)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(40 * 86400))
            .unwrap();
        let (tx, got, thread) = start(&home);
        tx.send(WallMsg::Dir(dir.to_str().unwrap().into())).unwrap();
        tx.send(WallMsg::Watch(true)).unwrap();
        assert!(next(&got).1.is_empty());
        // Lo que se limpia va después de mandar la lista.
        thread::sleep(Duration::from_millis(300));
        assert!(viejo.exists());
        // Con algo en la carpeta, sí.
        put(&dir, "a.png", 100);
        assert_eq!(next(&got).1.len(), 1);
        drop(tx);
        thread.join().unwrap();
        assert!(!viejo.exists());
    }

    #[test]
    fn old_thumbs_of_videos_that_are_gone_are_pruned() {
        let tmp = tempfile::tempdir().unwrap();
        let (home, bin) = (tmp.path().join("home"), tmp.path().join("bin"));
        std::fs::create_dir_all(&bin).unwrap();
        let thumbs = Thumbs::new(&env_with(&home, &bin));
        let dir = home.join(".cache/smooty/thumbs");
        std::fs::create_dir_all(&dir).unwrap();
        let now = SystemTime::now();
        let day = Duration::from_secs(86400);
        let aged = |name: &str, age: Duration| {
            let p = dir.join(name);
            File::create(&p).unwrap().set_modified(now - age).unwrap();
            p
        };
        let kept = thumbs.path("/f/sigue.mp4");
        File::create(&kept)
            .unwrap()
            .set_modified(now - 90 * day)
            .unwrap();
        let viejo = aged("0123456789abcdef.png", 31 * day);
        let nuevo = aged("fedcba9876543210.png", 2 * day);
        let tmp_viejo = aged(".0123456789abcdef.png.1.2.tmp", 31 * day);
        let otro = aged("notas.txt", 90 * day);
        thumbs.prune(
            &["/f/sigue.mp4".to_string(), "/f/foto.png".to_string()],
            now,
        );
        assert!(kept.exists());
        assert!(!viejo.exists());
        assert!(nuevo.exists());
        assert!(!tmp_viejo.exists());
        // Lo que no es de Smooty no se toca.
        assert!(otro.exists());
    }

    #[test]
    fn worker_stops_making_thumbs_when_asked_something() {
        let tmp = tempfile::tempdir().unwrap();
        let (home, bin) = (tmp.path().join("home"), tmp.path().join("bin"));
        let dir = tmp.path().join("fondos");
        std::fs::create_dir(&dir).unwrap();
        fake_ffmpeg_after(&bin, Path::new(PNG), false, "sleep 0.5");
        for (i, name) in ["a.mp4", "b.mp4", "c.mp4", "d.mp4"].iter().enumerate() {
            put(&dir, name, 100 + i as u64);
        }
        let (tx, got, thread) = start_with(env_with(&home, &bin));
        tx.send(WallMsg::Dir(dir.to_str().unwrap().into())).unwrap();
        tx.send(WallMsg::Watch(true)).unwrap();
        assert_eq!(next_thumbs(&got).1.len(), 4);
        // Dejar de mirar corta las que faltan (la que se estaba haciendo termina).
        tx.send(WallMsg::Watch(false)).unwrap();
        thread::sleep(Duration::from_millis(2500));
        assert!(runs(&bin) <= 2, "{}", runs(&bin));
        drop(tx);
        thread.join().unwrap();
    }

    #[test]
    fn still_is_the_image_or_the_first_frame() {
        let tmp = tempfile::tempdir().unwrap();
        let (home, bin) = (tmp.path().join("home"), tmp.path().join("bin"));
        fake_ffmpeg(&bin, Path::new(PNG), false);
        put(tmp.path(), "mar.mkv", 100);
        let video = path(tmp.path(), "mar.mkv");
        let thumbs = Thumbs::new(&env_with(&home, &bin));
        assert_eq!(thumbs.still("/f/a.png").as_deref(), Some("/f/a.png"));
        assert_eq!(
            thumbs.still(&video),
            Some(thumbs.path(&video).to_str().unwrap().to_string())
        );
        let sin = Thumbs::new(&Env::from([("HOME".into(), home.display().to_string())]));
        // Sin ffmpeg, un GIF se mira a sí mismo (se lee su primer cuadro); un video, nada.
        put(tmp.path(), "otro.gif", 100);
        let gif = path(tmp.path(), "otro.gif");
        assert_eq!(sin.still(&gif).as_deref(), Some(gif.as_str()));
        put(tmp.path(), "otro.webm", 100);
        assert_eq!(sin.still(&path(tmp.path(), "otro.webm")), None);
    }

    #[test]
    fn real_ffmpeg_makes_a_png_of_the_first_frame() {
        let path_var = std::env::var("PATH").ok();
        let Some(ffmpeg) = cmd::which("ffmpeg", path_var.as_deref()) else {
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let video = tmp.path().join("prueba.webm");
        let status = std::process::Command::new(&ffmpeg)
            .args(["-nostdin", "-loglevel", "error", "-f", "lavfi"])
            .args(["-i", "color=c=red:size=64x48:rate=5", "-t", "1"])
            .arg(&video)
            .status()
            .unwrap();
        assert!(status.success());
        let thumbs = Thumbs::new(&Env::from([
            ("HOME".into(), tmp.path().display().to_string()),
            ("PATH".into(), path_var.unwrap()),
        ]));
        let made = thumbs.make(video.to_str().unwrap()).unwrap();
        let img = image::open(&made).unwrap().to_rgb8();
        assert_eq!(img.dimensions(), (64, 48));
        let px = img.get_pixel(32, 24);
        assert!(px[0] > 200 && px[1] < 60 && px[2] < 60, "{px:?}");
    }

    #[test]
    fn worker_sends_thumbs_and_makes_the_missing_ones() {
        let tmp = tempfile::tempdir().unwrap();
        let (home, bin) = (tmp.path().join("home"), tmp.path().join("bin"));
        let dir = tmp.path().join("fondos");
        std::fs::create_dir(&dir).unwrap();
        fake_ffmpeg(&bin, Path::new(PNG), false);
        put(&dir, "a.png", 100);
        put(&dir, "mar.mp4", 200);
        let (tx, got, thread) = start_with(env_with(&home, &bin));
        tx.send(WallMsg::Dir(dir.to_str().unwrap().into())).unwrap();
        tx.send(WallMsg::Watch(true)).unwrap();
        // Primero la lista, enseguida; después, con la miniatura que faltaba.
        let (_, files, thumbs) = next_thumbs(&got);
        assert_eq!(files, [path(&dir, "mar.mp4"), path(&dir, "a.png")]);
        assert!(thumbs.is_empty(), "{thumbs:?}");
        let (_, files, thumbs) = next_thumbs(&got);
        assert_eq!(files.len(), 2);
        let video = path(&dir, "mar.mp4");
        let want = Thumbs::new(&env_with(&home, &bin)).path(&video);
        assert_eq!(
            thumbs,
            BTreeMap::from([(video, want.to_str().unwrap().to_string())])
        );
        // Con todas hechas, una sola vez.
        put(&dir, "b.png", 300);
        assert_eq!(next_thumbs(&got).2.len(), 1);
        assert!(got.recv_timeout(Duration::from_millis(1500)).is_err());
        assert_eq!(runs(&bin), 1);
        drop(tx);
        thread.join().unwrap();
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
        start_with(Env::from([(
            "HOME".to_string(),
            home.to_str().unwrap().to_string(),
        )]))
    }

    fn start_with(env: Env) -> (Sender<WallMsg>, Receiver<Event>, JoinHandle<()>) {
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
        let (dir, files, _) = next_thumbs(got);
        (dir, files)
    }

    fn next_thumbs(got: &Receiver<Event>) -> (String, Vec<String>, BTreeMap<String, String>) {
        match got.recv_timeout(Duration::from_secs(3)) {
            Ok(Event::Wallpapers { dir, files, thumbs }) => (dir, files, thumbs),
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
