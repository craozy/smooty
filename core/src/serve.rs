//! Bucle `serve`: escucha al compositor, atiende los pedidos de la shell y le
//! contesta con un evento JSON por línea.

use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::color::{self, Style};
use crate::compositor::{self, Env, Kind, Output, State, Window};
use crate::proto::{Command, Event};

type WatchFn = fn(&Env, &AtomicU32, &mut dyn FnMut(State) -> bool) -> io::Result<()>;
type FocusFn = fn(&Env, &str) -> io::Result<()>;

/// Espera entre un error del compositor y el próximo intento.
const RETRY: Duration = Duration::from_secs(1);

/// Cantidad de espacios numerados hasta que la shell pida otra.
const DEFAULT_COUNT: u32 = 5;

fn adapter(kind: Kind) -> (WatchFn, FocusFn) {
    use compositor::{hyprland, mango, niri, sway};
    match kind {
        Kind::Hyprland => (hyprland::watch, hyprland::focus),
        Kind::Niri => (niri::watch, niri::focus),
        Kind::Sway => (sway::watch, sway::focus),
        Kind::Mango => (mango::watch, mango::focus),
    }
}

/// La salida y lo último que se mandó por ella.
struct Out<W> {
    writer: W,
    /// Conexión con el compositor cuyos estados se emiten; los de las anteriores se descartan.
    generation: u64,
    workspaces: Option<Vec<Output>>,
    window: Option<Window>,
    closed: bool,
}

impl<W: Write> Out<W> {
    fn write(&mut self, event: &Event) {
        if self.closed {
            return;
        }
        // Si la shell ya no lee, no hay a quién avisarle: se ignora.
        let line = serde_json::to_string(event).expect("los eventos siempre se serializan");
        let _ = writeln!(self.writer, "{line}").and_then(|()| self.writer.flush());
    }

    /// Empieza una conexión nueva: lo próximo que llegue se emite aunque no haya cambiado.
    fn restart(&mut self) -> u64 {
        self.generation += 1;
        self.workspaces = None;
        self.window = None;
        self.generation
    }
}

struct Shared<W> {
    env: Env,
    count: AtomicU32,
    out: Mutex<Out<W>>,
}

impl<W: Write> Shared<W> {
    fn new(env: Env, writer: W) -> Shared<W> {
        Shared {
            env,
            count: AtomicU32::new(DEFAULT_COUNT),
            out: Mutex::new(Out {
                writer,
                generation: 0,
                workspaces: None,
                window: None,
                closed: false,
            }),
        }
    }

    fn out(&self) -> std::sync::MutexGuard<'_, Out<W>> {
        // Un hilo que murió con la salida tomada no la deja inservible.
        self.out.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn emit(&self, event: &Event) {
        self.out().write(event);
    }

    /// Emite los espacios y la ventana que cambiaron, si `generation` sigue vigente.
    fn emit_state(&self, generation: u64, state: State) {
        let mut out = self.out();
        if out.generation != generation {
            return;
        }
        if out.workspaces.as_ref() != Some(&state.outputs) {
            out.write(&Event::Workspaces {
                outputs: state.outputs.clone(),
            });
            out.workspaces = Some(state.outputs);
        }
        let window = state.window.unwrap_or_default();
        if out.window.as_ref() != Some(&window) {
            out.write(&Event::Window {
                app_id: window.app_id.clone(),
                title: window.title.clone(),
            });
            out.window = Some(window);
        }
    }

    /// Registra que falló la conexión `generation` y, si hay `msg`, lo emite.
    /// Devuelve false si esa conexión ya no está vigente.
    fn failed(&self, generation: u64, msg: Option<String>) -> bool {
        let mut out = self.out();
        if out.generation != generation || out.closed {
            return false;
        }
        if let Some(msg) = msg {
            out.write(&Event::Error { msg });
        }
        // Al reconectarse se vuelve a mandar el estado entero.
        out.workspaces = None;
        out.window = None;
        true
    }

    fn current(&self, generation: u64) -> bool {
        let out = self.out();
        out.generation == generation && !out.closed
    }
}

/// Escucha al compositor en un hilo propio: si se corta, reintenta cada segundo mientras
/// la conexión siga vigente. De cada racha de fallas se avisa la primera, y de nuevo solo
/// si cambia el mensaje. Cuando la conexión queda vieja, el hilo termina con el próximo
/// estado que llegue.
fn spawn_watch<W: Write + Send + 'static>(shared: Arc<Shared<W>>, kind: Kind, generation: u64) {
    let (watch, _) = adapter(kind);
    thread::spawn(move || {
        let mut reported: Option<String> = None;
        loop {
            // Se toma como conectado si el adaptador llegó a entregar un estado.
            let mut connected = false;
            let result = watch(&shared.env, &shared.count, &mut |state| {
                connected = true;
                shared.emit_state(generation, state);
                shared.current(generation)
            });
            // Ok solo si se le pidió parar: la conexión ya no está vigente, no es una falla.
            let Err(error) = result else {
                return;
            };
            let msg = if connected {
                reported = None;
                format!("se perdió la conexión con {}: {error}", kind.name())
            } else {
                format!("no se pudo conectar con {}: {error}", kind.name())
            };
            let new = reported.as_ref() != Some(&msg);
            if !shared.failed(generation, new.then(|| msg.clone())) {
                return;
            }
            reported = Some(msg);
            thread::sleep(RETRY);
            if !shared.current(generation) {
                return;
            }
        }
    });
}

/// Semillas de una imagen, con un mensaje en español si no se puede leer.
pub fn image_seeds(path: &str) -> Result<Vec<(f64, f64)>, String> {
    let img = image::open(path).map_err(|e| format!("no se pudo leer la imagen {path}: {e}"))?;
    Ok(color::extract(&img.to_rgb8()))
}

/// Evento de paleta a partir de la semilla número `seed` (la primera si no existe).
pub fn palette_event(seeds: Vec<(f64, f64)>, seed: usize, style: Style, dark: bool) -> Event {
    let (hue, chroma) = seeds
        .get(seed)
        .or_else(|| seeds.first())
        .copied()
        .unwrap_or((270.0, 0.006));
    Event::Palette {
        colors: color::palette_hex(hue, chroma, style, dark),
        seeds,
    }
}

/// Pedido de paleta, tal como llega de la shell.
struct PaletteRequest {
    path: Option<String>,
    hue: f64,
    chroma: f64,
    seed: usize,
    style: String,
    dark: bool,
}

/// Contesta los pedidos de paleta en un hilo propio, de a uno y en el orden en que
/// llegan: decodificar una imagen tarda y no tiene que frenar los otros pedidos.
/// Termina cuando se suelta el `Sender`, después de contestar lo que quedaba.
fn spawn_palettes<W: Write + Send + 'static>(
    shared: Arc<Shared<W>>,
) -> (mpsc::Sender<PaletteRequest>, JoinHandle<()>) {
    let (tx, rx) = mpsc::channel::<PaletteRequest>();
    let worker = thread::spawn(move || {
        // Semillas ya extraídas, por ruta.
        let mut seeds: HashMap<String, Vec<(f64, f64)>> = HashMap::new();
        for request in rx {
            let style = Style::parse(&request.style);
            let (seed, dark) = (request.seed, request.dark);
            let event = match request.path {
                None => Ok(palette_event(
                    vec![(request.hue, request.chroma)],
                    0,
                    style,
                    dark,
                )),
                Some(path) => match seeds.get(&path) {
                    Some(found) => Ok(palette_event(found.clone(), seed, style, dark)),
                    None => image_seeds(&path).map(|found| {
                        seeds.insert(path, found.clone());
                        palette_event(found, seed, style, dark)
                    }),
                },
            };
            shared.emit(&event.unwrap_or_else(|msg| Event::Error { msg }));
        }
    });
    (tx, worker)
}

/// Atiende al compositor y a los pedidos que llegan por `input`, uno por línea, y
/// escribe los eventos en `out`. Termina cuando se cierra `input`.
pub fn serve(env: Env, input: impl BufRead + Send + 'static, out: impl Write + Send + 'static) {
    let kind = compositor::detect(&env);
    let shared = Arc::new(Shared::new(env, out));

    shared.emit(&Event::Compositor {
        name: kind.map_or("unknown", |k| k.name()).to_string(),
    });
    if let Some(kind) = kind {
        spawn_watch(shared.clone(), kind, 0);
    }

    let (palettes, palette_worker) = spawn_palettes(shared.clone());

    for line in input.split(b'\n') {
        let Ok(line) = line else { break };
        if line.trim_ascii().is_empty() {
            continue;
        }
        let command = match serde_json::from_slice::<Command>(&line) {
            Ok(command) => command,
            Err(e) => {
                shared.emit(&Event::Error {
                    msg: format!("pedido inválido: {e}"),
                });
                continue;
            }
        };
        match command {
            Command::FocusWorkspace { id } => {
                let Some(kind) = kind else {
                    shared.emit(&Event::Error {
                        msg: "no se puede cambiar de espacio: compositor desconocido".into(),
                    });
                    continue;
                };
                // Sin tiempo límite en el adaptador: un compositor colgado no frena los pedidos.
                let shared = shared.clone();
                thread::spawn(move || {
                    let (_, focus) = adapter(kind);
                    if let Err(e) = focus(&shared.env, &id) {
                        shared.emit(&Event::Error {
                            msg: format!("no se pudo cambiar al espacio {id}: {e}"),
                        });
                    }
                });
            }
            Command::WorkspaceCount { n } => {
                if shared.count.swap(n, Ordering::Relaxed) == n {
                    continue;
                }
                // Los adaptadores no vuelven a emitir hasta el próximo evento del
                // compositor: se abre una conexión nueva y la vieja queda descartada.
                // Niri no usa el número (sus espacios son dinámicos): solo se guarda.
                if let Some(kind) = kind
                    && kind != Kind::Niri
                {
                    let generation = shared.out().restart();
                    spawn_watch(shared.clone(), kind, generation);
                }
            }
            Command::Palette {
                path,
                hue,
                chroma,
                seed,
                style,
                dark,
            } => {
                // El hilo de paletas vive hasta que se suelta `palettes`, más abajo.
                let _ = palettes.send(PaletteRequest {
                    path,
                    hue,
                    chroma,
                    seed,
                    style,
                    dark,
                });
            }
        }
    }

    // Se contestan las paletas que quedaban antes de cerrar la salida.
    drop(palettes);
    let _ = palette_worker.join();
    // Lo que siga llegando de hilos sueltos ya no se escribe.
    shared.out().closed = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(output: &str) -> State {
        State {
            outputs: vec![Output {
                output: output.into(),
                ..Output::default()
            }],
            window: None,
        }
    }

    fn written(shared: &Shared<Vec<u8>>) -> String {
        String::from_utf8(std::mem::take(&mut shared.out().writer)).unwrap()
    }

    #[test]
    fn stale_generation_is_discarded() {
        let shared = Shared::new(Env::new(), Vec::new());
        shared.emit_state(0, state("DP-1"));
        assert!(written(&shared).contains("DP-1"));

        let generation = shared.out().restart();
        shared.emit_state(0, state("VIEJA-1"));
        assert_eq!(written(&shared), "");
        assert!(!shared.failed(0, Some("vieja".into())));
        assert_eq!(written(&shared), "");

        // La conexión nueva vuelve a emitir aunque el estado no haya cambiado.
        shared.emit_state(generation, state("DP-1"));
        assert!(written(&shared).contains("DP-1"));
    }

    #[test]
    fn failure_forgets_last_state() {
        let shared = Shared::new(Env::new(), Vec::new());
        shared.emit_state(0, state("DP-1"));
        written(&shared);
        assert!(shared.failed(0, None));
        assert_eq!(written(&shared), "");
        shared.emit_state(0, state("DP-1"));
        assert!(written(&shared).contains("workspaces"));
    }
}
