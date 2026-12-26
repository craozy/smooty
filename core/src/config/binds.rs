//! La lista de atajos y sus líneas en cada compositor.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use super::Apps;
use super::hyprland_lua;
use super::keys::{self, Combo, Mod};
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
    /// Otra combinación fija que hace lo mismo (`""`, ninguna): la chuleta también abre con
    /// Super + F1, porque en las distribuciones latinas la `/` va con Mayús. Nunca le gana
    /// a una fila.
    pub also: &'static str,
    /// Fila agregada después: pierde los choques con las de antes (si la persona ya usaba
    /// esa combinación, queda la suya), aunque se muestre antes.
    pub yields: bool,
    /// La llamada de la misma combinación con Mayús (`""`, ninguna): Alt + Mayús + Tab
    /// vuelve. Como `also`, nunca le gana a una fila.
    pub shifted: &'static str,
    /// La llamada al soltar cualquier modificador de la combinación (`""`, ninguna): la
    /// shell se entera de que se soltó Alt aunque todavía no tenga el teclado. Solo en
    /// Hyprland: Sway y Mango descartan el atajo al soltar si en el medio se tocó otra tecla
    /// (Tab), y Niri no los tiene.
    pub release: &'static str,
}

/// Las acciones, en el orden en que se muestran.
pub const ACTIONS: &[Action] = &[
    action("run", "Launcher", "shell", "Super + Espacio"),
    action("terminal", "Abrir la terminal", "shell", "Super + Enter"),
    action(
        "navegador",
        "Abrir el navegador",
        "shell",
        "Super + Mayús + B",
    ),
    action(
        "archivos",
        "Abrir el gestor de archivos",
        "shell",
        "Super + Mayús + F",
    ),
    action(
        "fondo",
        "Elegir fondo de pantalla",
        "shell",
        "Super + Mayús + W",
    ),
    action("area", "Capturar área", "shell", "Super + Mayús + S"),
    action("pantalla", "Capturar pantalla", "shell", "Mayús + Impr"),
    action("grabar", "Grabar", "shell", "Super + Impr"),
    action("bloquear", "Bloquear", "shell", "Super + L"),
    action("energia", "Panel de energía", "shell", "Super + Esc"),
    action("ctl", "Centro de control", "shell", "Super + D"),
    action("clip", "Portapapeles", "shell", "Super + V"),
    action("notes", "Notificaciones", "shell", "Super + N"),
    action("asistente", "Asistente", "shell", "Super + A"),
    // Empieza a escuchar y otra vez termina: no todos los compositores avisan al soltar.
    action("dictado", "Dictado", "shell", "Super + H"),
    action("ajustes", "Ajustes", "shell", "Super + ,"),
    // Los de la tanda 4 ceden: si alguien ya usaba esa combinación en otra fila, gana la suya.
    action("emojis", "Selector de emojis", "shell", "Super + .").yields(),
    action("atajos", "Chuleta de atajos", "shell", "Super + /")
        .yields()
        .also("Super + F1"),
    action("juego", "Modo juego", "shell", "Super + G").yields(),
    // Abre el selector; mientras está abierto, la shell toma el teclado para ver cuándo se
    // suelta Alt, pero el compositor igual ataja Alt + Tab: cada vez pasa a la siguiente.
    action("alttab", "Cambiar de ventana", "ventanas", "Alt + Tab")
        .yields()
        .shifted("alttab prev")
        .release("alttab release"),
    action("cerrar", "Cerrar la ventana", "ventanas", "Super + Q"),
    action("completa", "Pantalla completa", "ventanas", "Super + F"),
    action(
        "flotante",
        "Ventana flotante",
        "ventanas",
        "Super + Mayús + Espacio",
    ),
    mods_only("foco", "Mover el foco", "ventanas", "Super"),
    mods_only("mover", "Mover la ventana", "ventanas", "Super + Mayús"),
    mods_only("espacio", "Ir a un espacio", "espacios", "Super"),
    mods_only(
        "llevar",
        "Llevar la ventana a un espacio",
        "espacios",
        "Super + Mayús",
    ),
    action(
        "salir",
        "Salir de la sesión",
        "ventanas",
        "Super + Mayús + E",
    ),
];

const fn action(
    id: &'static str,
    label: &'static str,
    group: &'static str,
    keys: &'static str,
) -> Action {
    Action {
        id,
        label,
        group,
        keys,
        mods_only: false,
        also: "",
        yields: false,
        shifted: "",
        release: "",
    }
}

impl Action {
    /// La acción con otra combinación fija (ver `also`).
    const fn also(self, keys: &'static str) -> Action {
        Action { also: keys, ..self }
    }

    /// La acción con otra llamada para la combinación con Mayús (ver `shifted`).
    const fn shifted(self, call: &'static str) -> Action {
        Action {
            shifted: call,
            ..self
        }
    }

    /// La acción con una llamada al soltar el modificador (ver `release`).
    const fn release(self, call: &'static str) -> Action {
        Action {
            release: call,
            ..self
        }
    }

    /// La acción como fila agregada después (ver `yields`).
    const fn yields(self) -> Action {
        Action {
            yields: true,
            ..self
        }
    }
}

const fn mods_only(
    id: &'static str,
    label: &'static str,
    group: &'static str,
    keys: &'static str,
) -> Action {
    Action {
        mods_only: true,
        ..action(id, label, group, keys)
    }
}

/// Las teclas que completan las filas de solo modificadores. El orden de las flechas es el
/// de `DIRECTIONS`.
const ARROWS: [&str; 4] = ["←", "→", "↑", "↓"];
const WORKSPACES: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];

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
            also: a.also.into(),
        })
        .collect()
}

/// Las líneas de atajos para `kind` y los errores. Una fila con una combinación inválida,
/// una app vacía o una combinación que ya usa otra (la primera de la tabla gana) se saltea
/// entera y se cuenta.
pub fn lines(
    kind: Kind,
    overrides: &BTreeMap<String, String>,
    apps: &Apps,
) -> (Vec<String>, Vec<String>) {
    lines_in(kind, false, overrides, apps)
}

/// Como [`lines`], para Hyprland en Lua (≥ 0.57): una línea `hl.bind(…)` por atajo.
pub fn lua_lines(overrides: &BTreeMap<String, String>, apps: &Apps) -> (Vec<String>, Vec<String>) {
    lines_in(Kind::Hyprland, true, overrides, apps)
}

/// Las líneas de `kind` (con `lua`, las de Hyprland en Lua) y los errores.
fn lines_in(
    kind: Kind,
    lua: bool,
    overrides: &BTreeMap<String, String>,
    apps: &Apps,
) -> (Vec<String>, Vec<String>) {
    let mut lines = Vec::new();
    let mut errors = Vec::new();
    // Qué fila usa cada combinación. Repetir una hace que Niri rechace todo el archivo.
    let mut used: BTreeMap<String, &str> = BTreeMap::new();
    // Las filas escritas, con su combinación, para sumarles después sus líneas fijas.
    let mut written: Vec<(&Action, &str)> = Vec::new();
    // Las filas nuevas pierden los choques con las de antes, se muestren donde se muestren.
    let rows = ACTIONS.iter().filter(|a| !a.yields);
    for action in rows.chain(ACTIONS.iter().filter(|a| a.yields)) {
        let keys = overrides.get(action.id).map_or(action.keys, String::as_str);
        match action_lines(kind, lua, action, keys, apps) {
            Ok(new) => match new.iter().find_map(|(combo, _)| used.get(combo)) {
                Some(owner) => errors.push(format!(
                    "{}: la combinación ya la usa {owner}",
                    action.label
                )),
                None => {
                    for (combo, line) in new {
                        used.insert(combo, action.label);
                        lines.push(line);
                    }
                    written.push((action, keys));
                }
            },
            Err(e) => errors.push(format!("{}: {e}", action.label)),
        }
    }
    // Las líneas fijas de más van al final: nunca le ganan a una fila. Si ya están tomadas
    // (por cualquier fila, también la misma), se saltean sin aviso.
    for (action, keys) in written {
        for (combo, line) in extra_lines(kind, lua, action, keys, apps) {
            if let Entry::Vacant(free) = used.entry(combo) {
                free.insert(action.label);
                lines.push(line);
            }
        }
    }
    (lines, errors)
}

/// Las líneas fijas de más de una fila escrita con `keys`, cada una con su combinación: la
/// segunda combinación (`also`), la misma con Mayús (`shifted`) y, en Hyprland, soltar
/// cada uno de sus modificadores (`release`).
fn extra_lines(
    kind: Kind,
    lua: bool,
    action: &Action,
    keys: &str,
    apps: &Apps,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if !action.also.is_empty() {
        out.extend(action_lines(kind, lua, action, action.also, apps).unwrap_or_default());
    }
    // Lo demás sale de una combinación sola, no de las filas de flechas o espacios.
    if action.mods_only {
        return out;
    }
    let Ok(combo) = keys::parse(keys) else {
        return out;
    };
    let call = |c: &str| format!("qs -c smooty ipc call {c}");
    if !action.shifted.is_empty() && !combo.mods.contains(&Mod::Shift) {
        let mut mods = combo.mods.clone();
        mods.push(Mod::Shift);
        mods.sort();
        let shifted = Combo {
            mods,
            key: combo.key.clone(),
        };
        if let Ok(mut rendered) = keys::render(kind, &shifted) {
            let run = Run::Exec(call(action.shifted));
            let line = if lua {
                rendered = lua_combo(&rendered);
                lua_line(&rendered, &run)
            } else {
                line(kind, &rendered, &run)
            };
            out.push((rendered, line));
        }
    }
    if !action.release.is_empty() && kind == Kind::Hyprland {
        let command = call(action.release);
        // Soltar cualquiera de los modificadores de la combinación, izquierdo o derecho.
        let keys = combo.mods.iter().flat_map(|m| match m {
            Mod::Super => ["Super_L", "Super_R"],
            Mod::Ctrl => ["Control_L", "Control_R"],
            Mod::Alt => ["Alt_L", "Alt_R"],
            Mod::Shift => ["Shift_L", "Shift_R"],
        });
        for key in keys {
            // `n`: la tecla igual les llega a las apps (si no, Alt dejaría de andar en ellas).
            // `i`: vale con otros modificadores todavía apretados (Mayús, después de
            // Alt + Mayús + Tab).
            let line = if lua {
                format!(
                    "hl.bind({}, hl.dsp.exec_cmd({}), {{ release = true, non_consuming = true, ignore_mods = true }})",
                    hyprland_lua::string(key),
                    hyprland_lua::string(&command)
                )
            } else {
                format!("bindrni = , {key}, exec, {command}")
            };
            // Al soltar no choca con las de apretar.
            out.push((format!("soltar {key}"), line));
        }
    }
    out
}

/// Las combinaciones de una fila: una, o una por flecha o espacio.
fn combos(action: &Action, keys: &str) -> Result<Vec<Combo>, String> {
    if !action.mods_only {
        return Ok(vec![keys::parse(keys)?]);
    }
    let mods = keys::parse_mods(keys)?;
    let extra: &[&str] = match action.id {
        "foco" | "mover" => &ARROWS,
        _ => &WORKSPACES,
    };
    Ok(extra
        .iter()
        .map(|&key| Combo {
            mods: mods.clone(),
            key: key.into(),
        })
        .collect())
}

/// Lo que hace un atajo.
enum Run {
    /// Un comando.
    Exec(String),
    /// Una acción del compositor.
    Native(String),
}

/// Las líneas de una fila, cada una con su combinación ya escrita para `kind` (con
/// `lua`, para Hyprland en Lua).
fn action_lines(
    kind: Kind,
    lua: bool,
    action: &Action,
    keys: &str,
    apps: &Apps,
) -> Result<Vec<(String, String)>, String> {
    combos(action, keys)?
        .iter()
        .enumerate()
        .map(|(i, combo)| {
            let mut combo = keys::render(kind, combo)?;
            if lua {
                combo = lua_combo(&combo);
            }
            let run = run(kind, lua, action.id, i, apps)?;
            let line = if lua {
                lua_line(&combo, &run)
            } else {
                line(kind, &combo, &run)
            };
            Ok((combo, line))
        })
        .collect()
}

/// La combinación de Hyprland (`SUPER SHIFT, Q`; sin modificadores, `, Print`) como la
/// lee `hl.bind`: las teclas separadas por `+` (`SUPER + SHIFT + Q`).
fn lua_combo(combo: &str) -> String {
    let (mods, key) = combo.split_once(", ").unwrap_or(("", combo));
    mods.split_whitespace()
        .chain([key])
        .collect::<Vec<_>>()
        .join(" + ")
}

/// Lo que hace la combinación número `i` de la acción `id` (con `lua`, la acción de
/// Hyprland en Lua).
fn run(kind: Kind, lua: bool, id: &str, i: usize, apps: &Apps) -> Result<Run, String> {
    let ipc = |call: &str| Ok(Run::Exec(format!("qs -c smooty ipc call {call}")));
    let app = |command: &str| {
        // Un salto de línea partiría la línea de la configuración.
        let command = command.replace(char::is_control, " ");
        match command.trim() {
            "" => Err("no hay una app elegida".to_string()),
            command => Ok(Run::Exec(command.into())),
        }
    };
    match id {
        "run" => ipc("panel toggle run"),
        "terminal" => app(&apps.terminal),
        "navegador" => app(&apps.browser),
        "archivos" => app(&apps.files),
        "fondo" => ipc("panel toggle fondos"),
        "area" => ipc("shot area"),
        "pantalla" => ipc("shot screen"),
        "grabar" => ipc("rec toggle"),
        "bloquear" => ipc("lock lock"),
        "energia" => ipc("panel toggle pow"),
        "ctl" => ipc("panel toggle ctl"),
        "clip" => ipc("panel toggle clip"),
        "notes" => ipc("panel toggle notes"),
        "asistente" => ipc("panel toggle ai"),
        "dictado" => ipc("dictate toggle"),
        "ajustes" => ipc("settings toggle"),
        "emojis" => ipc("emojis toggle"),
        "atajos" => ipc("atajos toggle"),
        "juego" => ipc("juego toggle"),
        "alttab" => ipc("alttab next"),
        _ if lua => Ok(Run::Native(native_lua(id, i))),
        _ => Ok(Run::Native(native(kind, id, i))),
    }
}

/// La acción de Hyprland en Lua (`hl.dsp`, `LuaBindingsDispatchers.cpp` de Hyprland
/// 0.57.2). `i` es la flecha o el espacio de la fila.
fn native_lua(id: &str, i: usize) -> String {
    let n = i + 1;
    match id {
        "cerrar" => "hl.dsp.window.close()".into(),
        "completa" => "hl.dsp.window.fullscreen()".into(),
        "flotante" => "hl.dsp.window.float({ action = \"toggle\" })".into(),
        "salir" => "hl.dsp.exit()".into(),
        "foco" => format!("hl.dsp.focus({{ direction = \"{}\" }})", DIRECTIONS[i]),
        "mover" => format!(
            "hl.dsp.window.move({{ direction = \"{}\" }})",
            DIRECTIONS[i]
        ),
        "espacio" => format!("hl.dsp.focus({{ workspace = {n} }})"),
        "llevar" => format!("hl.dsp.window.move({{ workspace = {n} }})"),
        _ => unreachable!("acción sin definir: {id}"),
    }
}

/// La acción propia del compositor. `i` es la flecha o el espacio de la fila.
fn native(kind: Kind, id: &str, i: usize) -> String {
    let n = i + 1;
    // En el orden de `Kind`: Hyprland, Niri, Sway y Mango.
    let by_kind = |names: [&str; 4]| -> String {
        names[match kind {
            Kind::Hyprland => 0,
            Kind::Niri => 1,
            Kind::Sway => 2,
            Kind::Mango => 3,
        }]
        .into()
    };
    match id {
        "cerrar" => by_kind(["killactive", "close-window", "kill", "killclient"]),
        "completa" => by_kind([
            "fullscreen",
            "fullscreen-window",
            "fullscreen toggle",
            "togglefullscreen",
        ]),
        "flotante" => by_kind([
            "togglefloating",
            "toggle-window-floating",
            "floating toggle",
            "togglefloating",
        ]),
        "salir" => by_kind(["exit", "quit", "exit", "quit"]),
        "foco" | "mover" => direction(kind, id == "mover", i),
        "espacio" => match kind {
            Kind::Hyprland => format!("workspace, {n}"),
            Kind::Niri => format!("focus-workspace {n}"),
            Kind::Sway => format!("workspace number {n}"),
            Kind::Mango => format!("view,{n}"),
        },
        "llevar" => match kind {
            Kind::Hyprland => format!("movetoworkspace, {n}"),
            Kind::Niri => format!("move-column-to-workspace {n}"),
            Kind::Sway => format!("move container to workspace number {n}"),
            Kind::Mango => format!("tag,{n}"),
        },
        _ => unreachable!("acción sin definir: {id}"),
    }
}

/// Izquierda, derecha, arriba y abajo, en el orden de `ARROWS`.
const DIRECTIONS: [&str; 4] = ["left", "right", "up", "down"];

/// Mueve el foco (o la ventana, con `window`) hacia la flecha `i`.
fn direction(kind: Kind, window: bool, i: usize) -> String {
    let to = DIRECTIONS[i];
    match kind {
        Kind::Hyprland => {
            let verb = if window { "movewindow" } else { "movefocus" };
            format!("{verb}, {}", &to[..1])
        }
        // En Niri, a los lados hay columnas, y arriba y abajo, ventanas.
        Kind::Niri => {
            let verb = if window { "move" } else { "focus" };
            let what = if i < 2 { "column" } else { "window" };
            format!("{verb}-{what}-{to}")
        }
        Kind::Sway => format!("{} {to}", if window { "move" } else { "focus" }),
        Kind::Mango => {
            let verb = if window {
                "exchange_client"
            } else {
                "focusdir"
            };
            format!("{verb},{to}")
        }
    }
}

/// La línea de un atajo de Hyprland en Lua.
fn lua_line(combo: &str, run: &Run) -> String {
    let action = match run {
        Run::Exec(c) => format!("hl.dsp.exec_cmd({})", hyprland_lua::string(c)),
        Run::Native(a) => a.clone(),
    };
    format!("hl.bind({}, {action})", hyprland_lua::string(combo))
}

/// La línea de configuración de un atajo.
fn line(kind: Kind, combo: &str, run: &Run) -> String {
    match (kind, run) {
        // En hyprlang `#` abre un comentario; `##` es el carácter.
        (Kind::Hyprland, Run::Exec(c)) => {
            format!("bind = {combo}, exec, {}", c.replace('#', "##"))
        }
        (Kind::Hyprland, Run::Native(a)) => format!("bind = {combo}, {a}"),
        (Kind::Niri, Run::Exec(c)) => {
            let c = c.replace('\\', r"\\").replace('"', r#"\""#);
            format!(r#"{combo} {{ spawn "sh" "-c" "{c}"; }}"#)
        }
        (Kind::Niri, Run::Native(a)) => format!("{combo} {{ {a}; }}"),
        (Kind::Sway, Run::Exec(c)) => format!("bindsym {combo} exec {c}"),
        (Kind::Sway, Run::Native(a)) => format!("bindsym {combo} {a}"),
        (Kind::Mango, Run::Exec(c)) => format!("bind={combo},spawn,{c}"),
        (Kind::Mango, Run::Native(a)) => format!("bind={combo},{a}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps() -> Apps {
        Apps {
            terminal: "kitty".into(),
            browser: "zen-browser".into(),
            files: "folio".into(),
        }
    }

    fn over(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn built(kind: Kind, pairs: &[(&str, &str)]) -> Vec<String> {
        let (lines, errors) = lines(kind, &over(pairs), &apps());
        assert_eq!(errors, Vec::<String>::new());
        lines
    }

    fn has(lines: &[String], line: &str) {
        assert!(
            lines.iter().any(|l| l == line),
            "falta {line:?} en {lines:#?}"
        );
    }

    #[test]
    fn actions_match_design_table() {
        let list = actions(None);
        assert_eq!(
            list.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            [
                "run",
                "terminal",
                "navegador",
                "archivos",
                "fondo",
                "area",
                "pantalla",
                "grabar",
                "bloquear",
                "energia",
                "ctl",
                "clip",
                "notes",
                "asistente",
                "dictado",
                "ajustes",
                "emojis",
                "atajos",
                "juego",
                "alttab",
                "cerrar",
                "completa",
                "flotante",
                "foco",
                "mover",
                "espacio",
                "llevar",
                "salir"
            ]
        );
        assert_eq!(list[0].keys, "Super + Espacio");
        assert_eq!(list[13].keys, "Super + A");
        assert_eq!(list[14].keys, "Super + H");
        assert_eq!(list[15].keys, "Super + ,");
        // Los de la tanda 4, con los textos del prototipo.
        let row = |id: &str| list.iter().find(|a| a.id == id).unwrap();
        for (id, label, group, keys) in [
            ("emojis", "Selector de emojis", "shell", "Super + ."),
            ("atajos", "Chuleta de atajos", "shell", "Super + /"),
            ("juego", "Modo juego", "shell", "Super + G"),
            ("alttab", "Cambiar de ventana", "ventanas", "Alt + Tab"),
            ("cerrar", "Cerrar la ventana", "ventanas", "Super + Q"),
            ("completa", "Pantalla completa", "ventanas", "Super + F"),
            ("foco", "Mover el foco", "ventanas", "Super"),
        ] {
            let a = row(id);
            assert_eq!(
                (a.label.as_str(), a.group.as_str(), a.keys.as_str()),
                (label, group, keys),
                "{id}"
            );
        }
        assert_eq!(
            list.iter()
                .filter(|a| a.mods_only)
                .map(|a| a.id.as_str())
                .collect::<Vec<_>>(),
            ["foco", "mover", "espacio", "llevar"]
        );
        assert_eq!(actions(Some(Kind::Niri)), list);
    }

    #[test]
    fn actions_carry_the_fixed_second_combo() {
        // La shell muestra Super + F1 en el pie de la chuleta: le llega con la fila.
        let list = actions(None);
        let row = |id: &str| list.iter().find(|a| a.id == id).unwrap();
        assert_eq!(row("atajos").also, "Super + F1");
        assert!(
            list.iter()
                .filter(|a| a.id != "atajos")
                .all(|a| a.also.is_empty()),
            "{list:#?}"
        );
        // Y se serializa para la shell.
        let json = serde_json::to_value(row("atajos")).unwrap();
        assert_eq!(json["also"], "Super + F1");
    }

    #[test]
    fn every_default_renders_everywhere() {
        for kind in [Kind::Hyprland, Kind::Niri, Kind::Sway, Kind::Mango] {
            // 24 filas sueltas, más Super + F1 de la chuleta y Alt + Mayús + Tab; en Hyprland
            // también soltar Alt. 2 filas de 4 flechas y 2 de 9 espacios.
            let release = 2 * usize::from(kind == Kind::Hyprland);
            assert_eq!(
                built(kind, &[]).len(),
                24 + 2 + release + 2 * 4 + 2 * 9,
                "{kind:?}"
            );
        }
    }

    #[test]
    fn lines_expand_workspaces() {
        let l = built(Kind::Hyprland, &[]);
        for n in 1..=9 {
            has(&l, &format!("bind = SUPER, {n}, workspace, {n}"));
            has(
                &l,
                &format!("bind = SUPER SHIFT, {n}, movetoworkspace, {n}"),
            );
        }
    }

    #[test]
    fn lines_for_each_compositor() {
        let h = built(Kind::Hyprland, &[]);
        has(
            &h,
            "bind = SUPER, space, exec, qs -c smooty ipc call panel toggle run",
        );
        has(&h, "bind = SUPER, Q, killactive");
        has(&h, "bind = SUPER, F, fullscreen");
        has(&h, "bind = SUPER SHIFT, space, togglefloating");
        has(&h, "bind = SUPER SHIFT, E, exit");
        has(&h, "bind = SUPER, Left, movefocus, l");
        has(&h, "bind = SUPER, Down, movefocus, d");
        has(&h, "bind = SUPER SHIFT, Right, movewindow, r");
        has(&h, "bind = SUPER SHIFT, Up, movewindow, u");

        let n = built(Kind::Niri, &[]);
        has(&n, "Super+Q { close-window; }");
        has(&n, "Super+F { fullscreen-window; }");
        has(&n, "Super+Shift+space { toggle-window-floating; }");
        has(&n, "Super+Shift+E { quit; }");
        has(&n, "Super+Left { focus-column-left; }");
        has(&n, "Super+Up { focus-window-up; }");
        has(&n, "Super+Shift+Right { move-column-right; }");
        has(&n, "Super+Shift+Down { move-window-down; }");
        has(&n, "Super+3 { focus-workspace 3; }");
        has(&n, "Super+Shift+3 { move-column-to-workspace 3; }");

        let s = built(Kind::Sway, &[]);
        has(&s, "bindsym Mod4+q kill");
        has(&s, "bindsym Mod4+f fullscreen toggle");
        has(&s, "bindsym Mod4+Shift+space floating toggle");
        has(&s, "bindsym Mod4+Shift+e exit");
        has(&s, "bindsym Mod4+Right focus right");
        has(&s, "bindsym Mod4+Shift+Left move left");
        has(&s, "bindsym Mod4+3 workspace number 3");
        has(
            &s,
            "bindsym Mod4+Shift+3 move container to workspace number 3",
        );

        let m = built(Kind::Mango, &[]);
        has(
            &m,
            "bind=SUPER,space,spawn,qs -c smooty ipc call panel toggle run",
        );
        has(&m, "bind=SUPER,q,killclient");
        has(&m, "bind=SUPER,f,togglefullscreen");
        has(&m, "bind=SUPER+SHIFT,space,togglefloating");
        has(&m, "bind=SUPER+SHIFT,e,quit");
        has(&m, "bind=SUPER,Up,focusdir,up");
        has(&m, "bind=SUPER+SHIFT,Down,exchange_client,down");
        has(&m, "bind=SUPER,3,view,3");
        has(&m, "bind=SUPER+SHIFT,3,tag,3");
    }

    #[test]
    fn shell_actions_call_ipc() {
        let l = built(Kind::Sway, &[]);
        for (combo, call) in [
            ("Mod4+space", "panel toggle run"),
            ("Mod4+Shift+w", "panel toggle fondos"),
            ("Mod4+Shift+s", "shot area"),
            ("Shift+Print", "shot screen"),
            ("Mod4+Print", "rec toggle"),
            ("Mod4+l", "lock lock"),
            ("Mod4+Escape", "panel toggle pow"),
            ("Mod4+d", "panel toggle ctl"),
            ("Mod4+v", "panel toggle clip"),
            ("Mod4+n", "panel toggle notes"),
            ("Mod4+a", "panel toggle ai"),
            ("Mod4+h", "dictate toggle"),
            ("Mod4+comma", "settings toggle"),
            ("Mod4+period", "emojis toggle"),
            ("Mod4+slash", "atajos toggle"),
            ("Mod4+F1", "atajos toggle"),
            ("Mod4+g", "juego toggle"),
            ("Mod1+Tab", "alttab next"),
        ] {
            has(
                &l,
                &format!("bindsym {combo} exec qs -c smooty ipc call {call}"),
            );
        }
    }

    #[test]
    fn new_rows_in_each_compositor() {
        let call = |c: &str| format!("qs -c smooty ipc call {c}");
        let h = built(Kind::Hyprland, &[]);
        has(
            &h,
            &format!("bind = ALT, Tab, exec, {}", call("alttab next")),
        );
        has(
            &h,
            &format!("bind = SUPER, period, exec, {}", call("emojis toggle")),
        );
        has(
            &h,
            &format!("bind = SUPER, slash, exec, {}", call("atajos toggle")),
        );
        has(
            &h,
            &format!("bind = SUPER, F1, exec, {}", call("atajos toggle")),
        );
        has(
            &h,
            &format!("bind = SUPER, G, exec, {}", call("juego toggle")),
        );

        let n = built(Kind::Niri, &[]);
        let spawn = |c: &str| format!(r#"{{ spawn "sh" "-c" "{}"; }}"#, call(c));
        has(&n, &format!("Alt+Tab {}", spawn("alttab next")));
        has(&n, &format!("Super+period {}", spawn("emojis toggle")));
        has(&n, &format!("Super+slash {}", spawn("atajos toggle")));
        has(&n, &format!("Super+F1 {}", spawn("atajos toggle")));
        has(&n, &format!("Super+G {}", spawn("juego toggle")));

        let m = built(Kind::Mango, &[]);
        has(&m, &format!("bind=ALT,Tab,spawn,{}", call("alttab next")));
        has(
            &m,
            &format!("bind=SUPER,period,spawn,{}", call("emojis toggle")),
        );
        has(
            &m,
            &format!("bind=SUPER,slash,spawn,{}", call("atajos toggle")),
        );
        has(
            &m,
            &format!("bind=SUPER,F1,spawn,{}", call("atajos toggle")),
        );
        has(&m, &format!("bind=SUPER,g,spawn,{}", call("juego toggle")));

        let (lua, errors) = lua_lines(&over(&[]), &apps());
        assert_eq!(errors, Vec::<String>::new());
        has(
            &lua,
            &format!(
                "hl.bind(\"ALT + Tab\", hl.dsp.exec_cmd(\"{}\"))",
                call("alttab next")
            ),
        );
        has(
            &lua,
            &format!(
                "hl.bind(\"SUPER + F1\", hl.dsp.exec_cmd(\"{}\"))",
                call("atajos toggle")
            ),
        );
    }

    #[test]
    fn second_combo_follows_its_row() {
        // Cambiar la chuleta deja Super + F1; si otra fila ya usa F1, esa queda y la
        // chuleta pierde solo la segunda, sin aviso (no la eligió la persona).
        let l = built(Kind::Sway, &[("atajos", "Super + K")]);
        has(
            &l,
            "bindsym Mod4+k exec qs -c smooty ipc call atajos toggle",
        );
        has(
            &l,
            "bindsym Mod4+F1 exec qs -c smooty ipc call atajos toggle",
        );
        assert!(!l.iter().any(|l| l.starts_with("bindsym Mod4+slash ")));

        let l = built(Kind::Sway, &[("ctl", "Super + F1")]);
        has(
            &l,
            "bindsym Mod4+F1 exec qs -c smooty ipc call panel toggle ctl",
        );
        has(
            &l,
            "bindsym Mod4+slash exec qs -c smooty ipc call atajos toggle",
        );
        assert_eq!(
            l.iter()
                .filter(|l| l.starts_with("bindsym Mod4+F1 "))
                .count(),
            1
        );

        // Si la chuleta pasa a Super + F1, va una sola vez.
        let l = built(Kind::Niri, &[("atajos", "Super + F1")]);
        assert_eq!(l.iter().filter(|l| l.starts_with("Super+F1 ")).count(), 1);

        // Super + F1 nunca le gana a una fila: una de más abajo que lo quiere se lo queda,
        // y la chuleta sigue con Super + /.
        let l = built(Kind::Sway, &[("salir", "Super + F1")]);
        has(&l, "bindsym Mod4+F1 exit");
        has(
            &l,
            "bindsym Mod4+slash exec qs -c smooty ipc call atajos toggle",
        );
        assert_eq!(
            l.iter()
                .filter(|l| l.starts_with("bindsym Mod4+F1 "))
                .count(),
            1
        );
    }

    #[test]
    fn alttab_goes_back_and_hears_alt_released() {
        let call = |c: &str| format!("qs -c smooty ipc call {c}");
        let h = built(Kind::Hyprland, &[]);
        has(
            &h,
            &format!("bind = ALT SHIFT, Tab, exec, {}", call("alttab prev")),
        );
        // Soltar Alt (izquierdo o derecho), sin quitárselo a las apps (`n`) y con cualquier
        // otro modificador apretado (`i`: Mayús sigue abajo después de Alt + Mayús + Tab):
        // si se suelta antes de que la shell tome el teclado, igual se entera.
        let released: Vec<_> = h.iter().filter(|l| l.contains("alttab release")).collect();
        assert_eq!(
            released,
            [
                &format!("bindrni = , Alt_L, exec, {}", call("alttab release")),
                &format!("bindrni = , Alt_R, exec, {}", call("alttab release")),
            ]
        );
        let (lua, errors) = lua_lines(&over(&[]), &apps());
        assert_eq!(errors, Vec::<String>::new());
        has(
            &lua,
            &format!(
                "hl.bind(\"ALT + SHIFT + Tab\", hl.dsp.exec_cmd(\"{}\"))",
                call("alttab prev")
            ),
        );
        for key in ["Alt_L", "Alt_R"] {
            has(
                &lua,
                &format!(
                    "hl.bind(\"{key}\", hl.dsp.exec_cmd(\"{}\"), {{ release = true, non_consuming = true, ignore_mods = true }})",
                    call("alttab release")
                ),
            );
        }

        // Sway, Niri y Mango: solo volver. Sus atajos al soltar no sirven acá (Sway y Mango
        // los descartan si se tocó otra tecla en el medio, como Tab; Niri no los tiene).
        let s = built(Kind::Sway, &[]);
        has(
            &s,
            &format!("bindsym Mod1+Shift+Tab exec {}", call("alttab prev")),
        );
        let n = built(Kind::Niri, &[]);
        has(
            &n,
            &format!(
                r#"Alt+Shift+Tab {{ spawn "sh" "-c" "{}"; }}"#,
                call("alttab prev")
            ),
        );
        let m = built(Kind::Mango, &[]);
        has(
            &m,
            &format!("bind=ALT+SHIFT,Tab,spawn,{}", call("alttab prev")),
        );
        for lines in [&s, &n, &m] {
            assert!(
                !lines.iter().any(|l| l.contains("alttab release")),
                "{lines:#?}"
            );
        }
    }

    #[test]
    fn alttab_extras_follow_the_row_and_yield() {
        let call = |c: &str| format!("qs -c smooty ipc call {c}");
        // Con Super + Tab, volver es Super + Mayús + Tab y se escucha soltar Super.
        let h = built(Kind::Hyprland, &[("alttab", "Super + Tab")]);
        has(
            &h,
            &format!("bind = SUPER SHIFT, Tab, exec, {}", call("alttab prev")),
        );
        has(
            &h,
            &format!("bindrni = , Super_L, exec, {}", call("alttab release")),
        );
        // Con dos modificadores, soltar cualquiera de los dos.
        let h = built(Kind::Hyprland, &[("alttab", "Ctrl + Alt + Tab")]);
        let released: Vec<_> = h
            .iter()
            .filter(|l| l.contains("alttab release"))
            .map(|l| l.split(", ").nth(1).unwrap())
            .collect();
        assert_eq!(released, ["Control_L", "Control_R", "Alt_L", "Alt_R"]);
        // Si otra fila usa Alt + Mayús + Tab, queda esa, sin aviso.
        let (l, errors) = lines(Kind::Sway, &over(&[("ctl", "Alt + Mayús + Tab")]), &apps());
        assert_eq!(errors, Vec::<String>::new());
        has(
            &l,
            &format!("bindsym Mod1+Shift+Tab exec {}", call("panel toggle ctl")),
        );
        assert!(!l.iter().any(|l| l.contains("alttab prev")));
    }

    #[test]
    fn new_rows_lose_to_the_rows_from_before() {
        // Las filas de la tanda 4 pierden los choques con las de antes, aunque se muestren
        // primero: si la persona ya usaba esa combinación, queda la suya.
        let (l, errors) = lines(
            Kind::Sway,
            &over(&[("cerrar", "Alt + Tab"), ("salir", "Super + G")]),
            &apps(),
        );
        has(&l, "bindsym Mod1+Tab kill");
        has(&l, "bindsym Mod4+g exit");
        assert!(!l.iter().any(|l| l.contains("alttab next")));
        assert!(!l.iter().any(|l| l.contains("juego toggle")));
        assert_eq!(
            errors,
            [
                "Modo juego: la combinación ya la usa Salir de la sesión",
                "Cambiar de ventana: la combinación ya la usa Cerrar la ventana",
            ]
        );
    }

    #[test]
    fn lines_use_overrides_and_apps() {
        let l = built(Kind::Sway, &[("ctl", "Super + C"), ("espacio", "Alt")]);
        has(
            &l,
            "bindsym Mod4+c exec qs -c smooty ipc call panel toggle ctl",
        );
        has(&l, "bindsym Mod4+Return exec kitty");
        has(&l, "bindsym Mod4+Shift+b exec zen-browser");
        has(&l, "bindsym Mod4+Shift+f exec folio");
        has(&l, "bindsym Mod1+9 workspace number 9");
        assert!(!l.iter().any(|l| l.starts_with("bindsym Mod4+d ")));
        assert!(!l.iter().any(|l| l == "bindsym Mod4+9 workspace number 9"));
    }

    #[test]
    fn niri_spawn_quotes() {
        let mut a = apps();
        a.browser = "zen-browser --private-window".into();
        let (l, _) = lines(Kind::Niri, &over(&[]), &a);
        has(
            &l,
            r#"Super+Shift+B { spawn "sh" "-c" "zen-browser --private-window"; }"#,
        );
        a.browser = r#"env A="b\c" firefox"#.into();
        let (l, _) = lines(Kind::Niri, &over(&[]), &a);
        has(
            &l,
            r#"Super+Shift+B { spawn "sh" "-c" "env A=\"b\\c\" firefox"; }"#,
        );
    }

    #[test]
    fn app_commands_stay_on_their_line() {
        let mut a = apps();
        a.terminal = "kitty --title '#1'\nexec rm".into();
        let (l, _) = lines(Kind::Hyprland, &over(&[]), &a);
        // En hyprlang `#` abre un comentario y `##` es el carácter.
        has(
            &l,
            "bind = SUPER, Return, exec, kitty --title '##1' exec rm",
        );
    }

    #[test]
    fn invalid_combo_is_skipped_and_reported() {
        let (l, errors) = lines(
            Kind::Hyprland,
            &over(&[
                ("run", "Hiper + X"),
                ("foco", "Super + A"),
                ("ctl", "Super + ñ"),
            ]),
            &apps(),
        );
        assert!(!l.iter().any(|l| l.contains("panel toggle run")));
        assert!(!l.iter().any(|l| l.contains("panel toggle ctl")));
        assert!(!l.iter().any(|l| l.contains("movefocus")));
        assert_eq!(
            errors,
            [
                "Launcher: combinación inválida: Hiper + X",
                "Centro de control: no conozco la tecla ñ",
                "Mover el foco: combinación inválida: Super + A",
            ]
        );
    }

    #[test]
    fn repeated_combo_is_skipped_and_reported() {
        // Niri rechaza la configuración entera si una combinación está dos veces.
        for (kind, run, close) in [
            (Kind::Niri, "Super+Q { spawn ", "Super+Q { close-window; }"),
            (Kind::Sway, "bindsym Mod4+q exec ", "bindsym Mod4+q kill"),
        ] {
            let (l, errors) = lines(kind, &over(&[("run", "Super + Q")]), &apps());
            assert_eq!(l.iter().filter(|l| l.starts_with(run)).count(), 1);
            assert!(!l.iter().any(|l| l == close), "{l:#?}");
            assert_eq!(
                errors,
                ["Cerrar la ventana: la combinación ya la usa Launcher"]
            );
        }
    }

    #[test]
    fn repeated_combo_skips_the_whole_row() {
        let (l, errors) = lines(Kind::Niri, &over(&[("ctl", "Super + 3")]), &apps());
        assert!(!l.iter().any(|l| l.contains("focus-workspace")));
        assert_eq!(
            errors,
            ["Ir a un espacio: la combinación ya la usa Centro de control"]
        );
    }

    #[test]
    fn skipped_row_does_not_keep_its_combo() {
        let mut a = apps();
        a.terminal = String::new();
        let (l, errors) = lines(Kind::Sway, &over(&[("ctl", "Super + Enter")]), &a);
        has(
            &l,
            "bindsym Mod4+Return exec qs -c smooty ipc call panel toggle ctl",
        );
        assert_eq!(errors, ["Abrir la terminal: no hay una app elegida"]);
    }

    #[test]
    fn empty_app_is_reported() {
        let mut a = apps();
        a.browser = "  ".into();
        let (l, errors) = lines(Kind::Sway, &over(&[]), &a);
        assert!(!l.iter().any(|l| l.starts_with("bindsym Mod4+Shift+b ")));
        assert_eq!(errors, ["Abrir el navegador: no hay una app elegida"]);
    }

    /// La shell expande las mismas filas: las dos partes leen este archivo.
    #[test]
    fn mods_rows_match_the_shared_fixture() {
        #[derive(serde::Deserialize)]
        struct Row {
            id: String,
            keys: String,
            combos: Vec<String>,
        }
        let rows: Vec<Row> =
            serde_json::from_str(include_str!("../../tests/fixtures/binds-expand.json")).unwrap();
        assert_eq!(
            rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            ["foco", "mover", "espacio", "llevar"]
        );
        for row in rows {
            let action = ACTIONS.iter().find(|a| a.id == row.id).unwrap();
            assert_eq!(row.keys, action.keys);
            let expanded: Vec<Combo> = row.combos.iter().map(|c| keys::parse(c).unwrap()).collect();
            assert_eq!(combos(action, action.keys), Ok(expanded), "{}", row.id);
        }
    }
}
