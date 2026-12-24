//! Modelo común a los compositores y detección del que está corriendo.

pub mod hyprland;
pub mod mango;
pub mod niri;
pub mod sway;

use std::collections::BTreeMap;
use std::io;

use serde::Serialize;

/// Variables de entorno.
pub type Env = BTreeMap<String, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hyprland,
    Niri,
    Sway,
    Mango,
}

impl Kind {
    pub fn name(&self) -> &'static str {
        match self {
            Kind::Hyprland => "hyprland",
            Kind::Niri => "niri",
            Kind::Sway => "sway",
            Kind::Mango => "mango",
        }
    }

    /// El compositor que nombra `s`, sin importar mayúsculas: su id (`niri`) o el
    /// nombre de su sesión (`Niri`, `MangoWC`).
    pub fn parse(s: &str) -> Option<Kind> {
        match s.to_lowercase().as_str() {
            "hyprland" => Some(Kind::Hyprland),
            "niri" => Some(Kind::Niri),
            "sway" => Some(Kind::Sway),
            "mango" | "mangowc" => Some(Kind::Mango),
            _ => None,
        }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Workspace {
    pub id: String,
    pub index: u32,
    pub name: String,
    pub active: bool,
    pub occupied: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Output {
    pub output: String,
    pub focused: bool,
    pub workspaces: Vec<Workspace>,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Window {
    pub app_id: String,
    pub title: String,
}

/// Distribuciones del teclado y cuál está en uso (índice en `layouts`).
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Keyboard {
    pub layouts: Vec<String>,
    pub current: usize,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct State {
    pub outputs: Vec<Output>,
    pub window: Option<Window>,
    /// `None` si el compositor no informa el teclado.
    pub keyboard: Option<Keyboard>,
    /// El radio de las ventanas, en px; `None` si no lo informa.
    pub rounding: Option<u32>,
}

/// Distribuciones conocidas: código XKB, nombre XKB y nombre corto.
const LAYOUTS: [(&str, &str, &str); 10] = [
    ("us", "English (US)", "US"),
    ("gb", "English (UK)", "GB"),
    ("es", "Spanish", "ES"),
    ("latam", "Spanish (Latin American)", "LA"),
    ("br", "Portuguese (Brazil)", "BR"),
    ("pt", "Portuguese", "PT"),
    ("fr", "French", "FR"),
    ("de", "German", "DE"),
    ("it", "Italian", "IT"),
    ("ru", "Russian", "RU"),
];

/// El nombre XKB de una distribución conocida: `es` → `Spanish`.
fn layout_name(code: &str) -> Option<&'static str> {
    LAYOUTS
        .iter()
        .find(|(known, _, _)| *known == code)
        .map(|(_, name, _)| *name)
}

/// Pasa a la próxima distribución del teclado.
pub fn switch_layout(kind: Kind, env: &Env) -> io::Result<()> {
    match kind {
        Kind::Hyprland => hyprland::switch_layout(env),
        Kind::Niri => niri::switch_layout(env),
        Kind::Sway => sway::switch_layout(env),
        Kind::Mango => mango::switch_layout(env),
    }
}

/// Nombre corto de una distribución, para la isla: `Spanish` → `ES`.
pub fn short_layout(name: &str) -> String {
    match LAYOUTS.iter().find(|(_, known, _)| *known == name) {
        Some((_, _, short)) => short.to_string(),
        None => name.chars().take(2).collect::<String>().to_uppercase(),
    }
}

/// Compositor en uso: primero por la variable de su socket, después por el nombre del escritorio.
pub fn detect(env: &Env) -> Option<Kind> {
    let var = |k: &str| env.get(k).filter(|v| !v.is_empty());

    let sockets = [
        ("NIRI_SOCKET", Kind::Niri),
        ("MANGO_INSTANCE_SIGNATURE", Kind::Mango),
        ("SWAYSOCK", Kind::Sway),
        ("HYPRLAND_INSTANCE_SIGNATURE", Kind::Hyprland),
    ];
    if let Some((_, kind)) = sockets.iter().find(|(k, _)| var(k).is_some()) {
        return Some(*kind);
    }

    let desktop = var("XDG_CURRENT_DESKTOP")
        .or_else(|| var("DESKTOP_SESSION"))?
        .to_lowercase();
    [Kind::Niri, Kind::Mango, Kind::Sway, Kind::Hyprland]
        .into_iter()
        .find(|k| desktop.contains(k.name()))
}

/// Espacios 1..=count (los que faltan salen vacíos) más los de índice mayor que estén ocupados o activos.
pub fn fill_numbered(existing: &[Workspace], count: u32) -> Vec<Workspace> {
    let mut all: Vec<Workspace> = (1..=count)
        .map(|i| {
            existing
                .iter()
                .find(|w| w.index == i)
                .cloned()
                .unwrap_or_else(|| Workspace {
                    id: i.to_string(),
                    index: i,
                    name: i.to_string(),
                    ..Workspace::default()
                })
        })
        .collect();
    all.extend(
        existing
            .iter()
            .filter(|w| w.index > count && (w.occupied || w.active))
            .cloned(),
    );
    all.sort_by_key(|w| w.index);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(p: &[(&str, &str)]) -> Env {
        p.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn detect_by_socket_vars() {
        assert_eq!(
            detect(&env(&[
                ("NIRI_SOCKET", "/r/niri.sock"),
                ("HYPRLAND_INSTANCE_SIGNATURE", "x")
            ])),
            Some(Kind::Niri)
        );
        assert_eq!(
            detect(&env(&[("MANGO_INSTANCE_SIGNATURE", "/r/mango.sock")])),
            Some(Kind::Mango)
        );
        assert_eq!(
            detect(&env(&[("SWAYSOCK", "/r/sway.sock")])),
            Some(Kind::Sway)
        );
        assert_eq!(
            detect(&env(&[("HYPRLAND_INSTANCE_SIGNATURE", "abc")])),
            Some(Kind::Hyprland)
        );
    }

    #[test]
    fn detect_by_desktop_name() {
        assert_eq!(
            detect(&env(&[("XDG_CURRENT_DESKTOP", "Hyprland")])),
            Some(Kind::Hyprland)
        );
        assert_eq!(
            detect(&env(&[("XDG_CURRENT_DESKTOP", "sway:wlroots")])),
            Some(Kind::Sway)
        );
    }

    #[test]
    fn kind_parse_names_and_sessions() {
        for kind in [Kind::Hyprland, Kind::Niri, Kind::Sway, Kind::Mango] {
            assert_eq!(Kind::parse(kind.name()), Some(kind));
        }
        assert_eq!(Kind::parse("Hyprland"), Some(Kind::Hyprland));
        assert_eq!(Kind::parse("MangoWC"), Some(Kind::Mango));
        assert_eq!(Kind::parse("kde"), None);
        assert_eq!(Kind::parse(""), None);
    }

    #[test]
    fn detect_none() {
        assert_eq!(detect(&env(&[("XDG_CURRENT_DESKTOP", "KDE")])), None);
    }

    #[test]
    fn fill_numbered_adds_missing_and_keeps_high_occupied() {
        let ws = |i: u32, a, o| Workspace {
            id: i.to_string(),
            index: i,
            name: i.to_string(),
            active: a,
            occupied: o,
        };
        let got = fill_numbered(
            &[ws(2, true, true), ws(7, false, true), ws(9, false, false)],
            5,
        );
        assert_eq!(
            got.iter().map(|w| w.index).collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5, 7]
        );
        assert!(got[1].active && got[1].occupied && !got[0].occupied);
    }

    #[test]
    fn short_layout_table_and_fallback() {
        for (name, short) in [
            ("English (US)", "US"),
            ("English (UK)", "GB"),
            ("Spanish", "ES"),
            ("Spanish (Latin American)", "LA"),
            ("Portuguese (Brazil)", "BR"),
            ("Portuguese", "PT"),
            ("French", "FR"),
            ("German", "DE"),
            ("Italian", "IT"),
            ("Russian", "RU"),
            ("ukrainian", "UK"),
            ("English (Dvorak)", "EN"),
            ("", ""),
        ] {
            assert_eq!(short_layout(name), short, "{name}");
        }
    }

    /// Atiende una conexión en `path`: contesta `reply` y devuelve el pedido.
    fn answer(path: &std::path::Path, reply: Vec<u8>) -> std::thread::JoinHandle<Vec<u8>> {
        use std::io::{Read, Write};
        let listener = std::os::unix::net::UnixListener::bind(path).unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0; 256];
            let n = stream.read(&mut buf).unwrap();
            stream.write_all(&reply).unwrap();
            buf[..n].to_vec()
        })
    }

    #[test]
    fn switch_layout_sends_each_compositor_command() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = dir.path().to_str().unwrap();
        std::fs::create_dir_all(dir.path().join("hypr/x")).unwrap();
        let niri_action = "{\"Action\":{\"SwitchLayout\":{\"layout\":\"Next\"}}}\n";
        let cases = [
            (
                Kind::Hyprland,
                "hypr/x/.socket.sock",
                b"switchxkblayout all next".to_vec(),
                b"ok".to_vec(),
            ),
            (
                Kind::Niri,
                "niri.sock",
                niri_action.as_bytes().to_vec(),
                b"{\"Ok\":\"Handled\"}\n".to_vec(),
            ),
            (
                Kind::Sway,
                "sway.sock",
                sway::encode(0, "input type:keyboard xkb_switch_layout next"),
                sway::encode(0, r#"[{"success":true}]"#),
            ),
            (
                Kind::Mango,
                "mango.sock",
                b"dispatch switch_keyboard_layout\n".to_vec(),
                b"{\"success\":true}\n".to_vec(),
            ),
        ];
        for (kind, socket, request, reply) in cases {
            let path = dir.path().join(socket);
            let path_text = path.to_str().unwrap();
            let env = env(&[
                ("HYPRLAND_INSTANCE_SIGNATURE", "x"),
                ("XDG_RUNTIME_DIR", runtime),
                ("NIRI_SOCKET", path_text),
                ("SWAYSOCK", path_text),
                ("MANGO_INSTANCE_SIGNATURE", path_text),
            ]);
            let server = answer(&path, reply);
            switch_layout(kind, &env).unwrap();
            assert_eq!(server.join().unwrap(), request, "{}", kind.name());
        }
    }

    #[test]
    fn switch_layout_reports_a_rejection() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sway.sock");
        let env = env(&[("SWAYSOCK", path.to_str().unwrap())]);
        let server = answer(&path, sway::encode(0, r#"[{"success":false}]"#));
        assert!(switch_layout(Kind::Sway, &env).is_err());
        server.join().unwrap();
    }
}
