//! Combinaciones de teclas: la notación de Smooty (`Super + Mayús + S`) y la de cada
//! compositor.

use crate::compositor::Kind;

/// Un modificador. Una combinación los guarda en este orden.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mod {
    Super,
    Ctrl,
    Alt,
    Shift,
}

/// Modificadores y tecla.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Combo {
    pub mods: Vec<Mod>,
    pub key: String,
}

/// Lee una combinación en la notación de Smooty.
pub fn parse(s: &str) -> Result<Combo, String> {
    let invalid = || format!("combinación inválida: {s}");
    let (mods, key) = match s.rsplit_once('+') {
        Some((mods, key)) => (parse_mods(mods).map_err(|_| invalid())?, key.trim()),
        None => (Vec::new(), s.trim()),
    };
    if key.is_empty() || modifier(key).is_some() {
        return Err(invalid());
    }
    let key = match key.as_bytes() {
        [c] if c.is_ascii_lowercase() => key.to_ascii_uppercase(),
        _ => key.into(),
    };
    Ok(Combo { mods, key })
}

/// Lee solo modificadores (al menos uno).
pub fn parse_mods(s: &str) -> Result<Vec<Mod>, String> {
    let mut mods = s
        .split('+')
        .map(|part| modifier(part.trim()))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| format!("combinación inválida: {s}"))?;
    mods.sort();
    mods.dedup();
    Ok(mods)
}

fn modifier(name: &str) -> Option<Mod> {
    match name {
        "Super" => Some(Mod::Super),
        "Ctrl" => Some(Mod::Ctrl),
        "Alt" => Some(Mod::Alt),
        "Mayús" => Some(Mod::Shift),
        _ => None,
    }
}

/// La combinación como la escribe `kind`.
pub fn render(kind: Kind, combo: &Combo) -> Result<String, String> {
    let key = key_name(kind, &combo.key)?;
    let mods: Vec<&str> = combo.mods.iter().map(|&m| mod_name(kind, m)).collect();
    Ok(match kind {
        Kind::Hyprland => format!("{}, {key}", mods.join(" ")),
        Kind::Niri | Kind::Sway => {
            let mut parts = mods;
            parts.push(&key);
            parts.join("+")
        }
        Kind::Mango if mods.is_empty() => format!("NONE,{key}"),
        Kind::Mango => format!("{},{key}", mods.join("+")),
    })
}

fn mod_name(kind: Kind, m: Mod) -> &'static str {
    let [hyprland, niri, sway] = match m {
        Mod::Super => ["SUPER", "Super", "Mod4"],
        Mod::Ctrl => ["CTRL", "Ctrl", "Control"],
        Mod::Alt => ["ALT", "Alt", "Mod1"],
        Mod::Shift => ["SHIFT", "Shift", "Shift"],
    };
    match kind {
        Kind::Hyprland | Kind::Mango => hyprland,
        Kind::Niri => niri,
        Kind::Sway => sway,
    }
}

/// El nombre XKB de una tecla escrita en la notación de Smooty.
fn key_name(kind: Kind, key: &str) -> Result<String, String> {
    let name = match key {
        "Espacio" => "space",
        "Enter" => "Return",
        "Esc" => "Escape",
        "Impr" => "Print",
        "←" => "Left",
        "↑" => "Up",
        "→" => "Right",
        "↓" => "Down",
        "," => "comma",
        "." => "period",
        "/" => "slash",
        "Tab" => "Tab",
        "Retroceso" => "BackSpace",
        "Supr" => "Delete",
        "F1" | "F2" | "F3" | "F4" | "F5" | "F6" | "F7" | "F8" | "F9" | "F10" | "F11" | "F12" => key,
        _ => {
            return match key.as_bytes() {
                [c] if c.is_ascii_alphanumeric() => Ok(match kind {
                    Kind::Hyprland | Kind::Niri => key.to_ascii_uppercase(),
                    Kind::Sway | Kind::Mango => key.to_ascii_lowercase(),
                }),
                _ => Err(format!("no conozco la tecla {key}")),
            };
        }
    };
    Ok(name.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_orders_mods() {
        let c = parse("Mayús + Super + s").unwrap();
        assert_eq!(c.mods, vec![Mod::Super, Mod::Shift]);
        assert_eq!(c.key, "S");
        assert_eq!(parse("Super+,").unwrap().key, ",");
        assert_eq!(parse("Impr").unwrap().mods, vec![]);
        for bad in ["Super + ", "Hiper + A", "", "Super + Mayús"] {
            assert_eq!(parse(bad), Err(format!("combinación inválida: {bad}")));
        }
    }

    #[test]
    fn parse_mods_wants_only_modifiers() {
        assert_eq!(
            parse_mods("Mayús+Alt + Ctrl + Super"),
            Ok(vec![Mod::Super, Mod::Ctrl, Mod::Alt, Mod::Shift])
        );
        for bad in ["", "Super + A", "Super + "] {
            assert_eq!(parse_mods(bad), Err(format!("combinación inválida: {bad}")));
        }
    }

    fn all(s: &str) -> [String; 4] {
        let c = parse(s).unwrap();
        [Kind::Hyprland, Kind::Niri, Kind::Sway, Kind::Mango].map(|k| render(k, &c).unwrap())
    }

    #[test]
    fn render_each_compositor() {
        assert_eq!(
            all("Super + Mayús + S"),
            [
                "SUPER SHIFT, S",
                "Super+Shift+S",
                "Mod4+Shift+s",
                "SUPER+SHIFT,s"
            ]
        );
        assert_eq!(
            all("Super + Ctrl + Alt + 1"),
            [
                "SUPER CTRL ALT, 1",
                "Super+Ctrl+Alt+1",
                "Mod4+Control+Mod1+1",
                "SUPER+CTRL+ALT,1"
            ]
        );
        assert_eq!(
            all("Mayús + Impr"),
            ["SHIFT, Print", "Shift+Print", "Shift+Print", "SHIFT,Print"]
        );
        assert_eq!(all("Impr"), [", Print", "Print", "Print", "NONE,Print"]);
        let c = parse("Super + Espacio").unwrap();
        assert_eq!(render(Kind::Hyprland, &c).unwrap(), "SUPER, space");
    }

    #[test]
    fn render_named_keys() {
        for (key, name) in [
            ("Espacio", "space"),
            ("Enter", "Return"),
            ("Esc", "Escape"),
            ("Impr", "Print"),
            ("←", "Left"),
            ("↑", "Up"),
            ("→", "Right"),
            ("↓", "Down"),
            (",", "comma"),
            (".", "period"),
            ("/", "slash"),
            ("Tab", "Tab"),
            ("Retroceso", "BackSpace"),
            ("Supr", "Delete"),
            ("F1", "F1"),
            ("F12", "F12"),
        ] {
            assert_eq!(render(Kind::Sway, &parse(key).unwrap()), Ok(name.into()));
        }
        for bad in ["F0", "F13", "F01", "ñ", "Inicio"] {
            assert_eq!(
                render(Kind::Niri, &parse(bad).unwrap()),
                Err(format!("no conozco la tecla {}", parse(bad).unwrap().key))
            );
        }
    }

    /// Las teclas con nombre que captura la shell (`keys.js NAMES`, que lee el mismo archivo).
    #[test]
    fn shell_key_names_render() {
        let names: Vec<String> =
            serde_json::from_str(include_str!("../../tests/fixtures/key-names.json")).unwrap();
        assert_eq!(names.len(), 26);
        for name in names {
            let combo = parse(&format!("Super + {name}")).unwrap();
            for kind in [Kind::Hyprland, Kind::Niri, Kind::Sway, Kind::Mango] {
                assert!(render(kind, &combo).is_ok(), "{name} en {kind:?}");
            }
        }
    }
}
