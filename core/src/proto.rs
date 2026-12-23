//! Mensajes entre el núcleo y la shell: un JSON por línea.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::compositor::Output;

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
}
