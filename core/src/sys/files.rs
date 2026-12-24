//! Escribir sin perder nada: copias fechadas y escritura atómica.

use std::ffi::OsString;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// Lo que se agrega al nombre del archivo temporal.
const TMP: &str = ".smooty-tmp";

/// `path` con `suffix` pegado al final del nombre.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    // Sin la barra final que pueda traer una carpeta.
    let mut name: OsString = path.components().collect::<PathBuf>().into_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn exists(path: &Path) -> bool {
    // También cuenta un enlace roto: tampoco se pisa.
    fs::symlink_metadata(path).is_ok()
}

/// Dónde va la copia de `path`: `<nombre>.bak-<date>` y, si ya existe, `-2`, `-3`…
pub fn backup_name(path: &Path, date: &str) -> PathBuf {
    let mut name = with_suffix(path, &format!(".bak-{date}"));
    let mut n = 1;
    while exists(&name) {
        n += 1;
        name = with_suffix(path, &format!(".bak-{date}-{n}"));
    }
    name
}

/// Copia un archivo (o renombra una carpeta) a su [`backup_name`] y dice adónde.
/// `None` si no existía.
pub fn backup(path: &Path, date: &str) -> io::Result<Option<PathBuf>> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    let target = backup_name(path, date);
    if path.is_dir() {
        fs::rename(path, &target)?;
    } else {
        // Por un temporal: una copia a medias nunca queda con el nombre de la copia.
        let tmp = with_suffix(&target, TMP);
        let copied = fs::copy(path, &tmp).and_then(|_| fs::rename(&tmp, &target));
        if let Err(e) = copied {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
    }
    Ok(Some(target))
}

/// Cuántos enlaces seguidos se siguen, como mucho (el mismo límite que Linux).
const MAX_LINKS: usize = 40;

/// Adónde lleva `path` si es un enlace simbólico (aunque el destino no exista todavía);
/// si no, `path`.
fn resolve(path: &Path) -> io::Result<PathBuf> {
    let mut path = path.to_path_buf();
    for _ in 0..MAX_LINKS {
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                let target = fs::read_link(&path)?;
                // Un destino relativo cuelga de la carpeta del enlace.
                path = match path.parent() {
                    Some(dir) => dir.join(target),
                    None => target,
                };
            }
            _ => return Ok(path),
        }
    }
    Err(io::Error::other(format!(
        "demasiados enlaces seguidos: {}",
        path.display()
    )))
}

/// Escribe `bytes` en `path` sin dejarlo nunca a medias: crea las carpetas, escribe
/// `<ruta>.smooty-tmp` y lo renombra. Conserva el permiso del archivo que reemplaza.
/// Si `path` es un enlace simbólico, escribe en su destino y el enlace queda.
/// Si algo falla, el archivo viejo queda igual y el temporal se borra.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let path = &resolve(path)?;
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let tmp = with_suffix(path, TMP);
    // Uno que dejó una escritura cortada; si es otra cosa, `create_new` falla.
    let _ = fs::remove_file(&tmp);
    let written = (|| {
        let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(bytes)?;
        if let Some(old) = fs::metadata(path).ok().filter(|m| m.is_file()) {
            file.set_permissions(old.permissions())?;
        }
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

/// El error de una carpeta temporal que otro usuario podría tocar.
const NOT_PRIVATE: &str = "la carpeta temporal no es segura";

fn not_private() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, NOT_PRIVATE)
}

/// Este proceso: su usuario es el dueño de `/proc/self`.
pub(crate) fn my_uid() -> io::Result<u32> {
    Ok(fs::metadata("/proc/self")?.uid())
}

/// Si `dir` es una carpeta de verdad (no un enlace) de `uid`. Con `fix`, le saca el
/// permiso a los demás si lo tenía; sin `fix`, ese permiso la hace insegura.
fn check_private(dir: &Path, uid: u32, fix: bool) -> io::Result<()> {
    let meta = fs::symlink_metadata(dir)?;
    if !meta.file_type().is_dir() || meta.uid() != uid {
        return Err(not_private());
    }
    if meta.mode() & 0o077 != 0 {
        if !fix {
            return Err(not_private());
        }
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// `$XDG_RUNTIME_DIR/smooty/<sub>`, creada si falta, cuando nadie más que la persona
/// puede tocarla: lo que se deja ahí para que `sudo` lo copie no lo puede cambiar otro.
/// Ver [`private_dir_in`].
pub fn private_runtime_dir(sub: &str) -> io::Result<PathBuf> {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|dir| !dir.is_empty())
        .ok_or_else(not_private)?;
    private_dir_in(Path::new(&base), sub, my_uid()?)
}

/// `<base>/smooty/<sub>` si `base` es una carpeta de verdad (no un enlace) de `uid`
/// sin permisos para los demás (`0700`). `smooty` y `<sub>` se crean con `0700` y tienen
/// que ser también carpetas de `uid` (si tenían permisos para los demás, se los saca:
/// dentro de `base` nadie más pudo entrar). Si no, el error es "la carpeta temporal no
/// es segura".
pub fn private_dir_in(base: &Path, sub: &str, uid: u32) -> io::Result<PathBuf> {
    // `sub` es un nombre solo: nada de `/`, `.` ni `..`.
    let plain = !sub.is_empty() && sub != "." && sub != ".." && !sub.contains('/');
    if !base.is_absolute() || !plain {
        return Err(not_private());
    }
    check_private(base, uid, false)?;
    let mut dir = base.to_path_buf();
    for name in ["smooty", sub] {
        dir.push(name);
        match DirBuilder::new().mode(0o700).create(&dir) {
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
            _ => {}
        }
        check_private(&dir, uid, true)?;
    }
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    const DATE: &str = "2026-12-23";

    #[test]
    fn backup_name_skips_existing() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.conf");
        assert_eq!(
            backup_name(&file, DATE),
            dir.path().join("a.conf.bak-2026-12-23")
        );
        fs::write(dir.path().join("a.conf.bak-2026-12-23"), "1").unwrap();
        assert_eq!(
            backup_name(&file, DATE),
            dir.path().join("a.conf.bak-2026-12-23-2")
        );
        fs::write(dir.path().join("a.conf.bak-2026-12-23-2"), "2").unwrap();
        assert_eq!(
            backup_name(&file, DATE),
            dir.path().join("a.conf.bak-2026-12-23-3")
        );
    }

    #[test]
    fn backup_copies_and_renames_dirs() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(backup(&dir.path().join("no-existe"), DATE).unwrap(), None);

        let file = dir.path().join("a.conf");
        fs::write(&file, "viejo").unwrap();
        let copy = backup(&file, DATE).unwrap().unwrap();
        assert_eq!(copy, dir.path().join("a.conf.bak-2026-12-23"));
        assert_eq!(fs::read_to_string(&copy).unwrap(), "viejo");
        assert_eq!(fs::read_to_string(&file).unwrap(), "viejo");

        let nvim = dir.path().join("nvim");
        fs::create_dir_all(nvim.join("lua")).unwrap();
        fs::write(nvim.join("lua/init.lua"), "mío").unwrap();
        let moved = backup(&nvim, DATE).unwrap().unwrap();
        assert_eq!(moved, dir.path().join("nvim.bak-2026-12-23"));
        assert!(!nvim.exists());
        assert_eq!(
            fs::read_to_string(moved.join("lua/init.lua")).unwrap(),
            "mío"
        );
    }

    #[test]
    fn write_atomic_creates_dirs_and_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a/b/c.conf");
        write_atomic(&file, b"uno").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "uno");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        write_atomic(&file, b"dos").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "dos");
        // Conserva el permiso del archivo que reemplaza.
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(!dir.path().join("a/b/c.conf.smooty-tmp").exists());
    }

    #[test]
    fn write_atomic_follows_symlinks() {
        // La configuración en un repositorio de dotfiles (stow): se escribe el destino y
        // el enlace sigue siendo un enlace.
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("dotfiles/sway/config");
        fs::create_dir_all(real.parent().unwrap()).unwrap();
        fs::write(&real, "viejo").unwrap();
        let link = dir.path().join(".config/sway/config");
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink("../../dotfiles/sway/config", &link).unwrap();

        write_atomic(&link, b"nuevo").unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(&real).unwrap(), "nuevo");
        assert!(!dir.path().join("dotfiles/sway/config.smooty-tmp").exists());
        assert!(!dir.path().join(".config/sway/config.smooty-tmp").exists());

        // Un enlace a otro enlace, con ruta absoluta.
        let second = dir.path().join("otro");
        std::os::unix::fs::symlink(&link, &second).unwrap();
        write_atomic(&second, b"tercero").unwrap();
        assert!(
            fs::symlink_metadata(&second)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(&real).unwrap(), "tercero");
    }

    #[test]
    fn write_atomic_keeps_old_on_error() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("conf");
        fs::create_dir(&target).unwrap();
        let mut file = target.join("a.conf");
        fs::write(&file, "viejo").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o555)).unwrap();
        // Con privilegios (root) la carpeta de solo lectura igual se escribe: entonces la
        // falla sale de un nombre temporal demasiado largo para el sistema de archivos.
        if fs::write(target.join("prueba"), "").is_ok() {
            fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).unwrap();
            fs::remove_file(target.join("prueba")).unwrap();
            file = target.join("x".repeat(250));
            fs::write(&file, "viejo").unwrap();
        }
        let tmp = PathBuf::from(format!("{}.smooty-tmp", file.display()));

        assert!(write_atomic(&file, b"nuevo").is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "viejo");
        assert!(!tmp.exists());
        fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn write_atomic_cleans_up_when_rename_fails() {
        let dir = tempfile::tempdir().unwrap();
        // Una carpeta con algo adentro no se puede reemplazar con un archivo.
        let target = dir.path().join("ocupado");
        fs::create_dir_all(target.join("adentro")).unwrap();
        assert!(write_atomic(&target, b"nuevo").is_err());
        assert!(target.join("adentro").is_dir());
        assert!(!dir.path().join("ocupado.smooty-tmp").exists());
    }

    fn uid() -> u32 {
        my_uid().unwrap()
    }

    fn private(path: &Path) {
        fs::create_dir_all(path).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }

    #[test]
    fn private_dir_is_created_0700() {
        let dir = tempfile::tempdir().unwrap();
        let run = dir.path().join("run");
        private(&run);
        // Una `smooty/` que otro trabajador creó con 0755 queda en 0700.
        fs::create_dir(run.join("smooty")).unwrap();
        fs::set_permissions(run.join("smooty"), fs::Permissions::from_mode(0o755)).unwrap();

        let zen = private_dir_in(&run, "zen", uid()).unwrap();

        assert_eq!(zen, run.join("smooty/zen"));
        for dir in [run.join("smooty"), zen.clone()] {
            assert_eq!(fs::metadata(&dir).unwrap().mode() & 0o777, 0o700, "{dir:?}");
        }
        // Otra vez, con todo hecho.
        assert_eq!(private_dir_in(&run, "zen", uid()).unwrap(), zen);
    }

    fn refused(result: io::Result<PathBuf>) {
        let err = result.unwrap_err();
        assert_eq!(err.to_string(), "la carpeta temporal no es segura");
    }

    #[test]
    fn private_dir_refuses_open_base() {
        let dir = tempfile::tempdir().unwrap();
        let run = dir.path().join("run");
        private(&run);
        fs::set_permissions(&run, fs::Permissions::from_mode(0o755)).unwrap();
        refused(private_dir_in(&run, "zen", uid()));
        fs::set_permissions(&run, fs::Permissions::from_mode(0o1777)).unwrap();
        refused(private_dir_in(&run, "zen", uid()));
        assert!(!run.join("smooty").exists());
        refused(private_dir_in(Path::new("relativa"), "zen", uid()));
        fs::set_permissions(&run, fs::Permissions::from_mode(0o700)).unwrap();
        for sub in ["", ".", "..", "a/b"] {
            refused(private_dir_in(&run, sub, uid()));
        }
    }

    #[test]
    fn private_dir_refuses_links() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        private(&real);
        let link = dir.path().join("run");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        refused(private_dir_in(&link, "zen", uid()));

        // Un `smooty` o un `zen` que es un enlace, tampoco.
        let other = dir.path().join("otra");
        private(&other);
        std::os::unix::fs::symlink(&other, real.join("smooty")).unwrap();
        refused(private_dir_in(&real, "zen", uid()));
        fs::remove_file(real.join("smooty")).unwrap();
        private(&real.join("smooty"));
        std::os::unix::fs::symlink(&other, real.join("smooty/zen")).unwrap();
        refused(private_dir_in(&real, "zen", uid()));
    }

    #[test]
    fn private_dir_refuses_other_owner() {
        let dir = tempfile::tempdir().unwrap();
        let run = dir.path().join("run");
        private(&run);
        // De otro usuario: con otro uid esperado (vale también sin ser root)...
        refused(private_dir_in(&run, "zen", uid() + 1));
        // ...y, si se puede cambiar el dueño (root), una `smooty/` ajena.
        fs::create_dir(run.join("smooty")).unwrap();
        fs::set_permissions(run.join("smooty"), fs::Permissions::from_mode(0o700)).unwrap();
        if std::os::unix::fs::chown(run.join("smooty"), Some(54321), None).is_ok() {
            refused(private_dir_in(&run, "zen", uid()));
            assert!(!run.join("smooty/zen").exists());
        }
    }
}
