//! La configuración de Neovim de Omarchy, con los colores de Smooty.

use std::io;
use std::path::{Path, PathBuf};

use crate::proto::Event;
use crate::sys::files;

/// Lo que dice que `~/.config/nvim` es de Smooty.
const MARKER: &str = ".smooty";
/// El tema: después de instalado es de la persona y del trabajador de los temas.
const THEME: &str = "lua/plugins/theme.lua";

macro_rules! file {
    ($path:literal) => {
        ($path, include_str!(concat!("../../assets/nvim/", $path)))
    };
}

/// Ruta relativa a `~/.config/nvim` → contenido. La marca va primero: una
/// instalación cortada queda como de Smooty y se completa al reintentar.
pub const FILES: &[(&str, &str)] = &[
    file!(".smooty"),
    file!("LICENSE"),
    file!("LICENSE-LazyVim-starter"),
    file!("init.lua"),
    file!("lazyvim.json"),
    file!(".gitignore"),
    file!(".neoconf.json"),
    file!("stylua.toml"),
    file!("lua/config/lazy.lua"),
    file!("lua/config/options.lua"),
    file!("lua/config/remote_clipboard.lua"),
    file!("lua/config/keymaps.lua"),
    file!("lua/config/autocmds.lua"),
    file!("lua/plugins/aether.lua"),
    file!("lua/plugins/disable-news-alert.lua"),
    file!("lua/plugins/lualine-transparent.lua"),
    file!("lua/plugins/snacks-animated-scrolling-off.lua"),
    file!("lua/plugins/theme-hotreload.lua"),
    file!("lua/plugins/theme.lua"),
    file!("plugin/after/transparency.lua"),
];

/// Instala la configuración; sin `force`, pregunta antes de reemplazar una ajena.
pub fn install(home: &Path, force: bool, date: &str) -> Event {
    let dir = home.join(".config/nvim");
    let mut backup = None;
    let done = place(&dir, force, date, &mut backup);
    let backup = backup.map_or_else(String::new, |path| path.display().to_string());
    let (state, msg) = match done {
        Ok(state) => (state, String::new()),
        Err(e) => ("error", format!("No se pudo instalar Neovim: {e}")),
    };
    Event::Nvim {
        state: state.into(),
        backup,
        msg,
    }
}

/// Hace lo que toca según lo que haya en `dir` y dice el estado. `backup` queda
/// puesto aunque después falle: la persona tiene que saber dónde está lo suyo.
fn place(
    dir: &Path,
    force: bool,
    date: &str,
    backup: &mut Option<PathBuf>,
) -> io::Result<&'static str> {
    let ours = dir.join(MARKER).try_exists()?;
    if !ours {
        match dir.symlink_metadata() {
            Ok(_) if !force => return Ok("preguntar"),
            Ok(_) => *backup = files::backup(dir, date)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    for (rel, text) in FILES {
        write(&dir.join(rel), rel, text, date)?;
    }
    Ok("instalado")
}

/// Escribe un archivo de la configuración; lo que la persona haya cambiado se
/// copia antes. El tema no se toca si ya existe.
fn write(path: &Path, rel: &str, text: &str, date: &str) -> io::Result<()> {
    match std::fs::read(path) {
        Ok(old) if rel == THEME || old == text.as_bytes() => return Ok(()),
        Ok(_) => {
            files::backup(path, date)?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    files::write_atomic(path, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    const DATE: &str = "2026-12-23";

    fn done(backup: &str) -> Event {
        Event::Nvim {
            state: "instalado".into(),
            backup: backup.into(),
            msg: String::new(),
        }
    }

    /// Una casa temporal y su `~/.config/nvim`.
    fn home() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let nvim = dir.path().join(".config/nvim");
        (dir, nvim)
    }

    fn content(rel: &str) -> &'static str {
        FILES.iter().find(|(path, _)| *path == rel).expect(rel).1
    }

    fn read(path: PathBuf) -> String {
        fs::read_to_string(path).unwrap()
    }

    fn own_config(nvim: &std::path::Path) {
        fs::create_dir_all(nvim).unwrap();
        fs::write(nvim.join("init.lua"), "lo mío").unwrap();
    }

    #[test]
    fn fresh_install() {
        let (dir, nvim) = home();
        assert_eq!(install(dir.path(), false, DATE), done(""));
        for (rel, text) in FILES {
            assert_eq!(read(nvim.join(rel)), *text, "{rel}");
        }
    }

    #[test]
    fn existing_config_asks() {
        let (dir, nvim) = home();
        own_config(&nvim);
        assert_eq!(
            install(dir.path(), false, DATE),
            Event::Nvim {
                state: "preguntar".into(),
                backup: String::new(),
                msg: String::new(),
            }
        );
        assert_eq!(read(nvim.join("init.lua")), "lo mío");
        assert_eq!(fs::read_dir(&nvim).unwrap().count(), 1);
    }

    #[test]
    fn force_moves_old_aside() {
        let (dir, nvim) = home();
        own_config(&nvim);
        let backup = dir.path().join(".config/nvim.bak-2026-12-23");
        assert_eq!(
            install(dir.path(), true, DATE),
            done(backup.to_str().unwrap())
        );
        assert_eq!(read(backup.join("init.lua")), "lo mío");
        assert_eq!(read(nvim.join("init.lua")), content("init.lua"));
        assert!(nvim.join(".smooty").is_file());
    }

    #[test]
    fn update_keeps_theme() {
        let (dir, nvim) = home();
        install(dir.path(), false, DATE);
        let theme = nvim.join("lua/plugins/theme.lua");
        fs::write(&theme, "X").unwrap();
        assert_eq!(install(dir.path(), false, DATE), done(""));
        assert_eq!(read(theme), "X");
    }

    #[test]
    fn update_copies_what_the_person_changed() {
        let (dir, nvim) = home();
        install(dir.path(), false, DATE);
        let keymaps = nvim.join("lua/config/keymaps.lua");
        fs::write(&keymaps, "mis atajos").unwrap();
        fs::remove_file(nvim.join("init.lua")).unwrap();
        assert_eq!(install(dir.path(), false, DATE), done(""));
        assert_eq!(read(keymaps), content("lua/config/keymaps.lua"));
        let copy = nvim.join("lua/config/keymaps.lua.bak-2026-12-23");
        assert_eq!(read(copy), "mis atajos");
        assert_eq!(read(nvim.join("init.lua")), content("init.lua"));
        // Lo que no cambió no deja copias.
        assert!(!nvim.join("lazyvim.json.bak-2026-12-23").exists());
    }

    #[test]
    fn errors_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(".config"), "no es una carpeta").unwrap();
        let Event::Nvim { state, msg, .. } = install(dir.path(), false, DATE) else {
            panic!("no es un evento de Neovim");
        };
        assert_eq!(state, "error");
        assert!(!msg.is_empty());
    }

    #[test]
    fn files_have_license_and_marker() {
        assert_eq!(FILES[0].0, ".smooty", "la marca se escribe primero");
        let mit = content("LICENSE");
        assert!(mit.contains("David Heinemeier Hansson"));
        assert!(mit.contains("Permission is hereby granted"));
        assert!(content("LICENSE-LazyVim-starter").contains("Apache License"));
        assert!(content("lazyvim.json").contains("lazyvim.plugins.extras.editor.neo-tree"));
        assert!(content("lua/config/lazy.lua").contains("version = \"16.1.0\""));
        assert!(content("lua/plugins/theme.lua").contains("return {}"));
    }
}
