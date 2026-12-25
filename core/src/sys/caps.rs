//! Lo que hay instalado: el sistema, matugen, el filtro de ruido, Neovim, Starship,
//! Zen, los programas de fondo ajenos y el selector de archivos.

use std::fs;
use std::path::Path;
use std::time::Duration;

use crate::compositor::Env;
use crate::proto::Event;
use crate::sys::{cmd, ruido};
use crate::themes::zen::{self, Install};

/// Programas de fondo ajenos, que taparían el de Smooty.
const WALLPAPERS: [&str; 6] = [
    "swww-daemon",
    "swww",
    "hyprpaper",
    "swaybg",
    "wpaperd",
    "mpvpaper",
];

/// Cuánto se espera a `fc-list`: la primera vez puede armar su caché.
const FONTS: Duration = Duration::from_secs(20);

/// El nombre del sistema según `os-release` (`PRETTY_NAME`), o `Linux`.
pub fn os_name(os_release: &str) -> String {
    os_release
        .lines()
        .find_map(|line| line.trim().strip_prefix("PRETTY_NAME="))
        .map(|value| value.trim_matches(['"', '\'']))
        .filter(|value| !value.is_empty())
        .unwrap_or("Linux")
        .to_string()
}

/// Los programas de fondo ajenos que hay entre `comms`, sin repetir.
pub fn others(comms: &[String]) -> Vec<String> {
    WALLPAPERS
        .iter()
        .filter(|name| comms.iter().any(|comm| comm == *name))
        .map(|name| name.to_string())
        .collect()
}

/// Las familias de `fc-list`, una por línea (`Hack,Hack Nerd Font`: vale la primera), en
/// orden y sin repetir. Los emojis también son de ancho fijo, pero no sirven para escribir.
pub fn families(list: &str) -> Vec<String> {
    let mut names: Vec<String> = list
        .lines()
        .filter_map(|line| line.split(',').next())
        .map(|name| name.replace('\\', "").trim().to_string())
        .filter(|name| !name.is_empty() && !name.contains("Emoji"))
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup();
    names
}

/// Las letras de ancho fijo instaladas; ninguna, sin `fc-list`.
fn fonts(path: Option<&str>) -> Vec<String> {
    let Some(prog) = cmd::which("fc-list", path) else {
        return Vec::new();
    };
    let list = cmd::run(prog, &[":spacing=100", "family"], FONTS);
    families(&list.unwrap_or_default())
}

/// El nombre de cada proceso que corre, según `/proc/<pid>/comm`.
fn running() -> Vec<String> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| fs::read_to_string(entry.path().join("comm")).ok())
        .map(|comm| comm.trim_end().to_string())
        .collect()
}

/// Lo que hay instalado, como evento `caps`.
pub fn caps(env: &Env) -> Event {
    let path = env.get("PATH").map(String::as_str);
    let has = |prog: &str| cmd::which(prog, path).is_some();
    let zen = env
        .get("HOME")
        .and_then(|home| {
            let home = Path::new(home);
            zen::find_profile(home, &zen::config_home(env, home))
        })
        .map_or("", |(_, install)| match install {
            Install::Native(_) => "nativo",
            Install::Flatpak => "flatpak",
        });
    let chooser = ["zenity", "kdialog"].into_iter().find(|prog| has(prog));
    Event::Caps {
        os: os_name(&fs::read_to_string("/etc/os-release").unwrap_or_default()),
        matugen: has("matugen"),
        rnnoise: ruido::installed_plugin().is_some(),
        nvim: has("nvim"),
        starship: has("starship"),
        zen: zen.into(),
        others: others(&running()),
        chooser: chooser.unwrap_or_default().into(),
        fonts: fonts(path),
        ffmpeg: has("ffmpeg"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn os_name_strips_quotes() {
        let text = "NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux\"\nID=arch\n";
        assert_eq!(os_name(text), "Arch Linux");
        assert_eq!(os_name("PRETTY_NAME='Fedora 44'"), "Fedora 44");
        assert_eq!(os_name("PRETTY_NAME=Gentoo"), "Gentoo");
        assert_eq!(os_name("ID=arch\n"), "Linux");
        assert_eq!(os_name("PRETTY_NAME=\"\""), "Linux");
    }

    #[test]
    fn families_are_sorted_once_and_without_emoji() {
        let list = "JetBrains Mono,JetBrains Mono Light\nHack\nadwaita mono\n\
                    Noto Color Emoji\nJetBrains Mono\n\nDejaVu Sans Mono\nM+ 1 Code\\-x\n";
        assert_eq!(
            families(list),
            [
                "adwaita mono",
                "DejaVu Sans Mono",
                "Hack",
                "JetBrains Mono",
                "M+ 1 Code-x"
            ]
        );
        assert_eq!(families(""), Vec::<String>::new());
    }

    #[test]
    fn others_detects_and_dedups() {
        let comms = ["bash", "swaybg", "swww-daemon", "swaybg", "mpvpaper"].map(String::from);
        assert_eq!(others(&comms), ["swww-daemon", "swaybg", "mpvpaper"]);
        assert_eq!(others(&["quickshell".to_string()]), Vec::<String>::new());
    }

    fn found(tools: &[&str]) -> (bool, bool, String) {
        let dir = tempfile::tempdir().unwrap();
        for tool in tools {
            let path = dir.path().join(tool);
            fs::write(&path, "").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let env = Env::from([("PATH".to_string(), dir.path().display().to_string())]);
        match caps(&env) {
            Event::Caps {
                os,
                matugen,
                nvim,
                zen,
                chooser,
                ..
            } => {
                assert!(!os.is_empty());
                assert_eq!(zen, "");
                (matugen, nvim, chooser)
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn caps_says_if_ffmpeg_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let env = Env::from([("PATH".to_string(), dir.path().display().to_string())]);
        let there = |env: &Env| matches!(caps(env), Event::Caps { ffmpeg: true, .. });
        assert!(!there(&env));
        let path = dir.path().join("ffmpeg");
        fs::write(&path, "").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(there(&env));
    }

    #[test]
    fn caps_says_if_starship_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let env = Env::from([("PATH".to_string(), dir.path().display().to_string())]);
        let there = |env: &Env| matches!(caps(env), Event::Caps { starship: true, .. });
        assert!(!there(&env));
        let path = dir.path().join("starship");
        fs::write(&path, "").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(there(&env));
    }

    #[test]
    fn caps_looks_for_programs_in_the_env_path() {
        assert_eq!(found(&[]), (false, false, "".into()));
        assert_eq!(
            found(&["matugen", "nvim", "kdialog", "zenity"]),
            (true, true, "zenity".into())
        );
        assert_eq!(found(&["kdialog"]), (false, false, "kdialog".into()));
    }
}
