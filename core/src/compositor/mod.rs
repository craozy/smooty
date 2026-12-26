//! Modelo común a los compositores y detección del que está corriendo.

pub mod hyprland;
pub mod mango;
pub mod niri;
pub mod sway;

use std::collections::{BTreeMap, HashMap};
use std::io::{self, BufReader};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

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

/// Una ventana abierta, para Alt + Tab.
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Toplevel {
    /// El id del compositor (`0x…` en Hyprland, un número en los demás).
    pub id: String,
    pub app: String,
    pub title: String,
    /// El número del espacio (el `index` de `workspaces`), junto con `output`; vacío si la
    /// ventana no está en uno numerado (el scratchpad, un espacio especial).
    pub workspace: String,
    pub output: String,
    pub focused: bool,
    pub fullscreen: bool,
    /// Cuándo tuvo el foco por última vez, en ms desde 1970; 0 si nunca desde que arrancó
    /// el núcleo. Lo pone [`Recency`].
    pub used: u64,
    /// El orden de uso que informa el compositor (0, la más reciente), si lo informa; si
    /// no, el de la lista. Solo sirve para el primer orden y no se manda.
    #[serde(skip)]
    pub rank: u32,
}

/// Cuándo tuvo el foco cada ventana: lo que va en `used`.
#[derive(Debug, Default)]
pub struct Recency {
    used: HashMap<String, u64>,
    focused: Option<String>,
}

impl Recency {
    /// Pone `used` en cada ventana de `list`; `now` en ms desde 1970. La que tiene el foco,
    /// si recién lo toma, pasa a `now`. Si no se conoce ninguna (al arrancar, o al volver a
    /// conectarse con otro compositor), las demás quedan justo antes de `now`, en el orden de
    /// `rank`; una que aparece después sin el foco queda en 0. Las que ya no están se olvidan.
    pub fn stamp(&mut self, list: &mut [Toplevel], now: u64) {
        let first = !list.iter().any(|w| self.used.contains_key(&w.id));
        let focused = list.iter().find(|w| w.focused).map(|w| w.id.clone());
        if let Some(id) = &focused
            && self.focused.as_ref() != Some(id)
        {
            self.used.insert(id.clone(), now);
        }
        self.focused = focused;
        for w in list.iter_mut() {
            let rank = u64::from(w.rank);
            w.used = *self.used.entry(w.id.clone()).or_insert_with(|| {
                if first {
                    now.saturating_sub(1 + rank)
                } else {
                    0
                }
            });
            w.rank = 0;
        }
        self.used.retain(|id, _| list.iter().any(|w| &w.id == id));
    }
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
    /// Las ventanas abiertas; `None` si no se pudieron leer.
    pub windows: Option<Vec<Toplevel>>,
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

/// Enfoca la ventana `id` (el de [`Toplevel`]), cambiando de espacio si hace falta.
pub fn focus_window(kind: Kind, env: &Env, id: &str) -> io::Result<()> {
    match kind {
        Kind::Hyprland => hyprland::focus_window(env, id),
        Kind::Niri => niri::focus_window(env, id),
        Kind::Sway => sway::focus_window(env, id),
        Kind::Mango => mango::focus_window(env, id),
    }
}

/// Le pide a la ventana `id` que se cierre, como su botón de cerrar.
pub fn close_window(kind: Kind, env: &Env, id: &str) -> io::Result<()> {
    match kind {
        Kind::Hyprland => hyprland::close_window(env, id),
        Kind::Niri => niri::close_window(env, id),
        Kind::Sway => sway::close_window(env, id),
        Kind::Mango => mango::close_window(env, id),
    }
}

/// El id numérico de una ventana (Niri, Sway, Mango): cualquier otra cosa podría colar
/// otro comando.
fn numeric_id(id: &str) -> io::Result<u64> {
    id.parse::<u64>().ok().filter(|&n| n > 0).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("ventana inválida: {id}"),
        )
    })
}

/// Espera un mensaje de `rx` que cumpla `relevant` y descarta, sin esperar, los que ya
/// estaban en cola: una ráfaga (un título que cambia muchas veces, varias ventanas que se
/// abren juntas) se atiende con una sola consulta. Un error de la cola, o que se corte,
/// vuelve como error.
pub(crate) fn wait_burst<T>(
    rx: &Receiver<io::Result<T>>,
    relevant: impl Fn(&T) -> bool,
) -> io::Result<()> {
    let closed = || io::Error::new(io::ErrorKind::UnexpectedEof, "se cortaron los eventos");
    loop {
        let message = rx.recv().map_err(|_| closed())??;
        if relevant(&message) {
            break;
        }
    }
    loop {
        match rx.try_recv() {
            Ok(message) => drop(message?),
            Err(TryRecvError::Empty) => return Ok(()),
            Err(TryRecvError::Disconnected) => return Err(closed()),
        }
    }
}

/// Cierra el socket al soltarse: así termina el hilo de [`pump`].
pub(crate) struct Shut(UnixStream);

impl Drop for Shut {
    fn drop(&mut self) {
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

/// Lee mensajes de `stream` con `read` en un hilo propio y los pasa por el canal, hasta el
/// primer error (que también pasa). El hilo termina cuando se suelta el [`Shut`].
pub(crate) fn pump<T: Send + 'static>(
    stream: UnixStream,
    mut read: impl FnMut(&mut BufReader<UnixStream>) -> io::Result<T> + Send + 'static,
) -> io::Result<(Receiver<io::Result<T>>, Shut)> {
    let shut = Shut(stream.try_clone()?);
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        loop {
            let message = read(&mut reader);
            let failed = message.is_err();
            if tx.send(message).is_err() || failed {
                return;
            }
        }
    });
    Ok((rx, shut))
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

    fn listed(id: &str, focused: bool, rank: u32) -> Toplevel {
        Toplevel {
            id: id.into(),
            focused,
            rank,
            ..Toplevel::default()
        }
    }

    fn used(list: &[Toplevel]) -> Vec<(&str, u64)> {
        list.iter().map(|w| (w.id.as_str(), w.used)).collect()
    }

    #[test]
    fn recency_orders_first_by_rank_then_by_focus() {
        let mut recency = Recency::default();
        // Al arrancar: la del foco ahora y las demás justo antes, según su orden.
        let mut list = vec![
            listed("a", false, 1),
            listed("b", true, 0),
            listed("c", false, 2),
        ];
        recency.stamp(&mut list, 10_000);
        assert_eq!(used(&list), [("a", 9_998), ("b", 10_000), ("c", 9_997)]);
        // El orden del compositor no se manda ni cuenta para comparar.
        assert!(list.iter().all(|w| w.rank == 0));

        // El foco pasa a `a`; `d` aparece sin foco: nunca se usó.
        let mut list = vec![
            listed("a", true, 0),
            listed("b", false, 1),
            listed("c", false, 2),
            listed("d", false, 3),
        ];
        recency.stamp(&mut list, 20_000);
        assert_eq!(
            used(&list),
            [("a", 20_000), ("b", 10_000), ("c", 9_997), ("d", 0)]
        );

        // Otro cambio sin mover el foco (un título) no cambia nada.
        recency.stamp(&mut list, 25_000);
        assert_eq!(used(&list)[0], ("a", 20_000));

        // Sin foco (un espacio vacío) y de vuelta a `a`: es un foco nuevo.
        let mut none = vec![listed("a", false, 0), listed("b", false, 1)];
        recency.stamp(&mut none, 30_000);
        assert_eq!(used(&none), [("a", 20_000), ("b", 10_000)]);
        let mut back = vec![listed("a", true, 0), listed("b", false, 1)];
        recency.stamp(&mut back, 40_000);
        assert_eq!(used(&back), [("a", 40_000), ("b", 10_000)]);

        // Las que se cerraron se olvidan: si vuelve el id, es otra ventana.
        let mut list = vec![listed("a", true, 0), listed("c", false, 1)];
        recency.stamp(&mut list, 50_000);
        assert_eq!(used(&list), [("a", 40_000), ("c", 0)]);
    }

    #[test]
    fn recency_starts_over_with_unknown_windows() {
        // Al reconectarse con otro compositor (ids nuevos) vale el orden que informa.
        let mut recency = Recency::default();
        recency.stamp(&mut [listed("a", true, 0)], 1_000);
        let mut list = vec![listed("x", false, 0), listed("y", true, 1)];
        recency.stamp(&mut list, 5_000);
        assert_eq!(used(&list), [("x", 4_999), ("y", 5_000)]);
    }

    #[test]
    fn a_burst_of_events_is_one_wait() {
        let (tx, rx) = std::sync::mpsc::channel::<io::Result<&str>>();
        for event in [
            "submap>>x",
            "openwindow>>1",
            "windowtitle>>1",
            "windowtitle>>1",
        ] {
            tx.send(Ok(event)).unwrap();
        }
        // Espera al primero que cuenta y descarta lo que ya había llegado.
        wait_burst(&rx, |e| !e.starts_with("submap")).unwrap();
        assert!(rx.try_recv().is_err());
        // Lo que llega después es otra ráfaga.
        tx.send(Ok("closewindow>>1")).unwrap();
        wait_burst(&rx, |_| true).unwrap();
        // Un error en la cola, o que se corte, también se avisa.
        tx.send(Ok("windowtitle>>1")).unwrap();
        tx.send(Err(io::ErrorKind::BrokenPipe.into())).unwrap();
        assert_eq!(
            wait_burst(&rx, |_| true).unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
        drop(tx);
        assert_eq!(
            wait_burst(&rx, |_| true).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
    }

    #[test]
    fn pump_reads_until_the_socket_is_shut() {
        use std::io::{BufRead, Write};
        let (mut ours, theirs) = std::os::unix::net::UnixStream::pair().unwrap();
        let (rx, shut) = pump(theirs, |reader| {
            let mut line = String::new();
            match reader.read_line(&mut line)? {
                0 => Err(io::ErrorKind::UnexpectedEof.into()),
                _ => Ok(line),
            }
        })
        .unwrap();
        ours.write_all(b"uno\ndos\n").unwrap();
        assert_eq!(rx.recv().unwrap().unwrap(), "uno\n");
        assert_eq!(rx.recv().unwrap().unwrap(), "dos\n");
        // Al soltarlo se cierra el socket: el hilo termina y el canal se corta.
        drop(shut);
        let _ = rx.recv();
        assert!(rx.recv().is_err());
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
    fn window_commands_reach_each_compositor() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = dir.path().to_str().unwrap();
        std::fs::create_dir_all(dir.path().join("hypr/x")).unwrap();
        type Action = fn(Kind, &Env, &str) -> io::Result<()>;
        let (focus, close): (Action, Action) = (focus_window, close_window);
        let cases = [
            (
                Kind::Hyprland,
                focus,
                "0x55d0c8a1b2c0",
                "hypr/x/.socket.sock",
                b"dispatch focuswindow address:0x55d0c8a1b2c0".to_vec(),
                b"ok".to_vec(),
            ),
            (
                Kind::Hyprland,
                close,
                "0x55d0c8a1b2c0",
                "hypr/x/.socket.sock",
                b"dispatch closewindow address:0x55d0c8a1b2c0".to_vec(),
                b"ok".to_vec(),
            ),
            (
                Kind::Niri,
                focus,
                "12",
                "niri.sock",
                b"{\"Action\":{\"FocusWindow\":{\"id\":12}}}\n".to_vec(),
                b"{\"Ok\":\"Handled\"}\n".to_vec(),
            ),
            (
                Kind::Niri,
                close,
                "12",
                "niri.sock",
                b"{\"Action\":{\"CloseWindow\":{\"id\":12}}}\n".to_vec(),
                b"{\"Ok\":\"Handled\"}\n".to_vec(),
            ),
            (
                Kind::Sway,
                focus,
                "7",
                "sway.sock",
                sway::encode(0, "[con_id=7] focus"),
                sway::encode(0, r#"[{"success":true}]"#),
            ),
            (
                Kind::Sway,
                close,
                "7",
                "sway.sock",
                sway::encode(0, "[con_id=7] kill"),
                sway::encode(0, r#"[{"success":true}]"#),
            ),
            (
                Kind::Mango,
                focus,
                "375",
                "mango.sock",
                b"dispatch focusid client,375\n".to_vec(),
                b"{\"success\":true}\n".to_vec(),
            ),
            (
                Kind::Mango,
                close,
                "375",
                "mango.sock",
                b"dispatch killclient client,375\n".to_vec(),
                b"{\"success\":true}\n".to_vec(),
            ),
        ];
        for (kind, action, id, socket, request, reply) in cases {
            let path = dir.path().join(socket);
            let _ = std::fs::remove_file(&path);
            let path_text = path.to_str().unwrap();
            let env = env(&[
                ("HYPRLAND_INSTANCE_SIGNATURE", "x"),
                ("XDG_RUNTIME_DIR", runtime),
                ("NIRI_SOCKET", path_text),
                ("SWAYSOCK", path_text),
                ("MANGO_INSTANCE_SIGNATURE", path_text),
            ]);
            let server = answer(&path, reply);
            action(kind, &env, id).unwrap();
            assert_eq!(
                String::from_utf8_lossy(&server.join().unwrap()),
                String::from_utf8_lossy(&request),
                "{}",
                kind.name()
            );
        }
    }

    #[test]
    fn window_ids_are_checked_before_sending() {
        // El id termina dentro de un comando o de Lua: solo se aceptan los de cada uno.
        let env = Env::new();
        for (kind, id) in [
            (Kind::Hyprland, "0x12 }) os.exit("),
            (Kind::Hyprland, "1234"),
            (Kind::Hyprland, "0x"),
            (Kind::Niri, "12a"),
            (Kind::Sway, "7] exec rm"),
            (Kind::Mango, "-1"),
            (Kind::Mango, "0"),
        ] {
            for action in [focus_window, close_window] {
                let err = action(kind, &env, id).unwrap_err();
                assert_eq!(err.kind(), io::ErrorKind::InvalidInput, "{kind:?} {id}");
            }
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
