//! Mensajes entre el núcleo y la shell: un JSON por línea.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::compositor::Output;

/// Una red wifi a la vista.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Ap {
    pub ssid: String,
    pub signal: u8,
    pub secure: bool,
    pub active: bool,
}

/// Lo que el núcleo le manda a la shell.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum Event {
    Compositor {
        name: String,
    },
    Workspaces {
        outputs: Vec<Output>,
    },
    Window {
        app_id: String,
        title: String,
    },
    Palette {
        seeds: Vec<(f64, f64)>,
        colors: BTreeMap<String, String>,
    },
    Error {
        msg: String,
    },
    /// Uso del sistema, en porcentajes; la temperatura en grados.
    Sys {
        cpu: u8,
        gpu: Option<u8>,
        ram: u8,
        temp: Option<i32>,
    },
    /// `kind` es `"wifi"`, `"ethernet"` o `"none"`.
    Network {
        available: bool,
        wifi: bool,
        kind: String,
        ssid: String,
        signal: u8,
        networks: Vec<Ap>,
    },
    Brightness {
        available: bool,
        percent: u8,
    },
    Night {
        on: bool,
        tool: String,
    },
    /// `city` es el texto que pidió la shell, tal cual.
    Weather {
        city: String,
        temp: i32,
        max: i32,
        icon: String,
        desc: String,
    },
}

/// Lo que la shell le pide al núcleo.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    FocusWorkspace {
        id: String,
    },
    WorkspaceCount {
        n: u32,
    },
    Palette {
        path: Option<String>,
        hue: f64,
        chroma: f64,
        seed: usize,
        style: String,
        dark: bool,
    },
    /// Empieza a mirar una fuente (`sys`, `net`, `brightness`).
    Watch {
        source: String,
    },
    /// Deja de mirarla.
    Unwatch {
        source: String,
    },
    SetBrightness {
        percent: u8,
    },
    WifiRadio {
        on: bool,
    },
    WifiConnect {
        ssid: String,
        password: Option<String>,
    },
    WifiDisconnect,
    Night {
        on: bool,
        warm: u8,
    },
    Weather {
        city: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> Command {
        serde_json::from_str(json).unwrap_or_else(|e| panic!("{json}: {e}"))
    }

    #[test]
    fn new_commands_parse() {
        assert_eq!(
            parse(r#"{"cmd":"watch","source":"sys"}"#),
            Command::Watch {
                source: "sys".into()
            }
        );
        assert_eq!(
            parse(r#"{"cmd":"wifi_disconnect"}"#),
            Command::WifiDisconnect
        );
        assert_eq!(
            parse(r#"{"cmd":"wifi_connect","ssid":"Casa"}"#),
            Command::WifiConnect {
                ssid: "Casa".into(),
                password: None
            }
        );
        assert_eq!(
            parse(r#"{"cmd":"night","on":true,"warm":60}"#),
            Command::Night { on: true, warm: 60 }
        );
        assert_eq!(
            parse(r#"{"cmd":"weather","city":"Tucumán"}"#),
            Command::Weather {
                city: "Tucumán".into()
            }
        );
    }

    #[test]
    fn sys_event_serializes_null_gpu() {
        let event = Event::Sys {
            cpu: 18,
            gpu: None,
            ram: 41,
            temp: Some(52),
        };
        assert_eq!(
            serde_json::to_string(&event).unwrap(),
            r#"{"ev":"sys","cpu":18,"gpu":null,"ram":41,"temp":52}"#
        );
    }
}
