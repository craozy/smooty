//! La lista de atajos y sus líneas en cada compositor.

use std::collections::BTreeMap;

use super::Apps;
use crate::compositor::Kind;
use crate::proto::BindAction;

/// Una acción con atajo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Action {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    /// La combinación de fábrica, en la notación de Smooty.
    pub keys: &'static str,
    /// La fila edita solo los modificadores (espacios y flechas).
    pub mods_only: bool,
}

/// Las acciones, en el orden en que se muestran.
pub const ACTIONS: &[Action] = &[];

/// Las acciones como las recibe la shell.
pub fn actions(_kind: Option<Kind>) -> Vec<BindAction> {
    ACTIONS
        .iter()
        .map(|a| BindAction {
            id: a.id.into(),
            label: a.label.into(),
            group: a.group.into(),
            keys: a.keys.into(),
            mods_only: a.mods_only,
        })
        .collect()
}

/// Las líneas de atajos para `kind` y los errores (una combinación inválida o una app
/// vacía se saltea y se cuenta).
pub fn lines(
    _kind: Kind,
    _overrides: &BTreeMap<String, String>,
    _apps: &Apps,
) -> (Vec<String>, Vec<String>) {
    (Vec::new(), Vec::new())
}
