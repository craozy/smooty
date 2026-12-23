//! Bucle `serve`: escucha al compositor, atiende los pedidos de la shell y le
//! contesta con un evento JSON por línea.

use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::color::{self, Style};
use crate::compositor::{self, Env, Kind, Output, State, Window};
use crate::proto::{Command, Event};
use crate::sys::clip::{self, ClipMsg};
use crate::sys::night::{self, Night};
use crate::sys::rec::{self, RecMsg};
use crate::sys::{Emit, brightness, cmd, feeds::Feeds, net, panic_text, weather};

type WatchFn = fn(&Env, &AtomicU32, &mut dyn FnMut(State) -> bool) -> io::Result<()>;
type FocusFn = fn(&Env, &str) -> io::Result<()>;

/// Trabajador con su propio bucle: atiende los pedidos de `rx` hasta que se suelta el
/// `Sender`, y emite lo que tenga que contar.
type Worker<M> = fn(Env, mpsc::Receiver<M>, &dyn Fn(Event));

/// La fuente que mira el trabajador del portapapeles, no `Feeds`.
const CLIP: &str = "clip";

/// Fuente de los errores de la conexión con el compositor y del cambio de espacio.
const COMPOSITOR: &str = "compositor";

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

    /// Emite los espacios y la ventana que cambiaron, si `generation` sigue vigente, y
    /// devuelve si lo está. Se mira con la salida tomada: si se emitió, la conexión
    /// sigue escuchando hasta su próximo evento aunque justo después quede vieja.
    fn emit_state(&self, generation: u64, state: State) -> bool {
        let mut out = self.out();
        if out.generation != generation || out.closed {
            return false;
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
        true
    }

    /// Registra que falló la conexión `generation` y, si hay `msg`, lo emite.
    /// Devuelve false si esa conexión ya no está vigente.
    fn failed(&self, generation: u64, msg: Option<String>) -> bool {
        let mut out = self.out();
        if out.generation != generation || out.closed {
            return false;
        }
        if let Some(msg) = msg {
            out.write(&Event::error_from(COMPOSITOR, msg));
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
                shared.emit_state(generation, state)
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

/// Semillas ya extraídas, por ruta.
type Seeds = HashMap<String, Vec<(f64, f64)>>;

/// Lo que contesta un pedido de paleta.
type PaletteJob = fn(&mut Seeds, PaletteRequest) -> Result<Event, String>;

fn answer_palette(seeds: &mut Seeds, request: PaletteRequest) -> Result<Event, String> {
    let style = Style::parse(&request.style);
    let (seed, dark) = (request.seed, request.dark);
    match request.path {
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
    }
}

/// Contesta los pedidos de paleta en un hilo propio, de a uno y en el orden en que
/// llegan: decodificar una imagen tarda y no tiene que frenar los otros pedidos.
/// Termina cuando se suelta el `Sender`, después de contestar lo que quedaba.
fn spawn_palettes<W: Write + Send + 'static>(
    shared: Arc<Shared<W>>,
) -> (mpsc::Sender<PaletteRequest>, JoinHandle<()>) {
    spawn_palettes_with(shared, answer_palette)
}

/// Corre un pedido de un hilo de trabajo y devuelve lo que hay que emitir; los errores
/// van con `source`. Si `job` entra en pánico, el estado del hilo vuelve a `fresh()`
/// (pudo quedar a medias) y se avisa con un `Error` que nombra `what`: así el hilo
/// sigue atendiendo los que vengan.
fn shielded<S>(
    state: &mut S,
    fresh: impl FnOnce() -> S,
    source: &str,
    what: &str,
    job: impl FnOnce(&mut S) -> Result<Event, String>,
) -> Event {
    panic::catch_unwind(AssertUnwindSafe(|| job(state)))
        .unwrap_or_else(|payload| {
            *state = fresh();
            Err(format!("falló {what}: {}", panic_text(&*payload)))
        })
        .unwrap_or_else(|msg| Event::error_from(source, msg))
}

/// Como `spawn_palettes`, contestando con `job`.
fn spawn_palettes_with<W: Write + Send + 'static>(
    shared: Arc<Shared<W>>,
    job: PaletteJob,
) -> (mpsc::Sender<PaletteRequest>, JoinHandle<()>) {
    let (tx, rx) = mpsc::channel::<PaletteRequest>();
    let worker = thread::spawn(move || {
        let mut seeds = Seeds::new();
        for request in rx {
            shared.emit(&shielded(
                &mut seeds,
                Seeds::new,
                "palette",
                "el cálculo de la paleta",
                |seeds| job(seeds, request),
            ));
        }
    });
    (tx, worker)
}

/// Pedido para el hilo de red.
enum NetAction {
    Radio(bool),
    Connect(String, Option<String>),
    Disconnect,
}

/// Atiende los pedidos de red en un hilo propio, de a uno y en orden: conectarse
/// puede tardar 30 s. Después de cada uno emite el estado nuevo, o el error.
fn spawn_net<W: Write + Send + 'static>(shared: Arc<Shared<W>>) -> mpsc::Sender<NetAction> {
    let (tx, rx) = mpsc::channel::<NetAction>();
    thread::spawn(move || {
        for action in rx {
            shared.emit(&shielded(
                &mut (),
                || (),
                "net",
                "el pedido de red",
                |()| {
                    match action {
                        NetAction::Radio(on) => net::radio(on),
                        NetAction::Connect(ssid, password) => {
                            net::connect(&ssid, password.as_deref())
                        }
                        NetAction::Disconnect => net::disconnect(),
                    }
                    .map(|()| net::snapshot())
                },
            ));
        }
    });
    tx
}

/// Prende, ajusta o apaga la luz cálida en un hilo propio que es dueño del programa
/// que la hace. Al soltarse el `Sender` el hilo termina y el programa se cierra.
fn spawn_night<W: Write + Send + 'static>(
    shared: Arc<Shared<W>>,
    kind: Option<Kind>,
) -> (mpsc::Sender<(bool, u8)>, JoinHandle<()>) {
    let path = shared.env.get("PATH").cloned();
    let pid_file = night::pid_file(&shared.env);
    spawn_night_with(shared, pid_file, move |night, on, warm| {
        night.apply(kind, on, warm, &|prog| cmd::which(prog, path.as_deref()))
    })
}

/// Como `spawn_night`, aplicando cada pedido con `job`. Con `pid_file`, al arrancar
/// cierra el programa que haya dejado un núcleo anterior y anota ahí el suyo.
fn spawn_night_with<W: Write + Send + 'static>(
    shared: Arc<Shared<W>>,
    pid_file: Option<PathBuf>,
    mut job: impl FnMut(&mut Night, bool, u8) -> Result<Event, String> + Send + 'static,
) -> (mpsc::Sender<(bool, u8)>, JoinHandle<()>) {
    let (tx, rx) = mpsc::channel::<(bool, u8)>();
    let worker = thread::spawn(move || {
        if let Some(file) = &pid_file {
            night::kill_stale(file);
        }
        let fresh = || {
            pid_file
                .clone()
                .map_or_else(Night::new, Night::with_pid_file)
        };
        let mut night = fresh();
        while let Ok(mut request) = rx.recv() {
            // Mientras se aplicaba el anterior pudieron llegar varios (al mover la
            // calidez): solo importa el último.
            while let Ok(newer) = rx.try_recv() {
                request = newer;
            }
            let (on, warm) = request;
            // Tras un pánico se arranca de cero: al soltarse el `Night` anterior se
            // cierra su programa.
            let event = shielded(&mut night, fresh, "night", "la luz cálida", |night| {
                job(night, on, warm)
            });
            let failed = matches!(event, Event::Error { .. });
            shared.emit(&event);
            // Después de un error no queda ningún programa corriendo: la luz está apagada.
            if failed {
                shared.emit(&Event::Night {
                    on: false,
                    tool: String::new(),
                });
            }
        }
    });
    (tx, worker)
}

/// Lo que contesta un pedido de clima.
type WeatherJob = fn(&mut weather::Cache, &str) -> Result<Event, String>;

fn answer_weather(cache: &mut weather::Cache, city: &str) -> Result<Event, String> {
    cache.get(city, Instant::now(), &weather::fetch)
}

/// Consulta el clima en un hilo propio, de a una ciudad y en orden, con las
/// respuestas recientes guardadas.
fn spawn_weather<W: Write + Send + 'static>(shared: Arc<Shared<W>>) -> mpsc::Sender<String> {
    spawn_weather_with(shared, answer_weather).0
}

/// Como `spawn_weather`, contestando con `job`.
fn spawn_weather_with<W: Write + Send + 'static>(
    shared: Arc<Shared<W>>,
    job: WeatherJob,
) -> (mpsc::Sender<String>, JoinHandle<()>) {
    let (tx, rx) = mpsc::channel::<String>();
    let worker = thread::spawn(move || {
        let mut cache = weather::Cache::new();
        for city in rx {
            shared.emit(&shielded(
                &mut cache,
                weather::Cache::new,
                "weather",
                "la consulta del clima",
                |cache| job(cache, &city),
            ));
        }
    });
    (tx, worker)
}

/// Corre `work` en un hilo propio, con su canal de pedidos.
fn spawn_worker<W: Write + Send + 'static, M: Send + 'static>(
    shared: Arc<Shared<W>>,
    work: Worker<M>,
) -> (mpsc::Sender<M>, JoinHandle<()>) {
    let (tx, rx) = mpsc::channel::<M>();
    let worker = thread::spawn(move || work(shared.env.clone(), rx, &|e| shared.emit(&e)));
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
    net::reap_stale(&shared.env);

    let emit: Emit = {
        let shared = shared.clone();
        Arc::new(move |event| shared.emit(&event))
    };
    let (palettes, palette_worker) = spawn_palettes(shared.clone());
    let networks = spawn_net(shared.clone());
    let (nights, night_worker) = spawn_night(shared.clone(), kind);
    let weathers = spawn_weather(shared.clone());
    let (clips, clip_worker) = spawn_worker(shared.clone(), clip::worker);
    let (recs, rec_worker) = spawn_worker(shared.clone(), rec::worker);
    let mut feeds = Feeds::new(emit.clone());
    let bright = brightness::setter(emit);

    for line in input.split(b'\n') {
        let Ok(line) = line else { break };
        if line.trim_ascii().is_empty() {
            continue;
        }
        let command = match serde_json::from_slice::<Command>(&line) {
            Ok(command) => command,
            Err(e) => {
                shared.emit(&Event::error(format!("pedido inválido: {e}")));
                continue;
            }
        };
        match command {
            Command::FocusWorkspace { id } => {
                let Some(kind) = kind else {
                    shared.emit(&Event::error_from(
                        COMPOSITOR,
                        "no se puede cambiar de espacio: compositor desconocido",
                    ));
                    continue;
                };
                // Sin tiempo límite en el adaptador: un compositor colgado no frena los pedidos.
                let shared = shared.clone();
                thread::spawn(move || {
                    let (_, focus) = adapter(kind);
                    if let Err(e) = focus(&shared.env, &id) {
                        shared.emit(&Event::error_from(
                            COMPOSITOR,
                            format!("no se pudo cambiar al espacio {id}: {e}"),
                        ));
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
            // Si un hilo de trabajo ya no está, el pedido se pierde: no hay a quién dárselo.
            Command::Watch { source } if source == CLIP => {
                let _ = clips.send(ClipMsg::Watch(true));
            }
            Command::Unwatch { source } if source == CLIP => {
                let _ = clips.send(ClipMsg::Watch(false));
            }
            Command::Watch { source } => feeds.set(&source, true),
            Command::Unwatch { source } => feeds.set(&source, false),
            Command::SetBrightness { percent } => {
                let _ = bright.send(percent);
            }
            Command::WifiRadio { on } => {
                let _ = networks.send(NetAction::Radio(on));
            }
            Command::WifiConnect { ssid, password } => {
                let _ = networks.send(NetAction::Connect(ssid, password));
            }
            Command::WifiDisconnect => {
                let _ = networks.send(NetAction::Disconnect);
            }
            Command::Night { on, warm } => {
                let _ = nights.send((on, warm));
            }
            Command::Weather { city } => {
                let _ = weathers.send(city);
            }
            Command::ClipCopy { id, pinned } => {
                let _ = clips.send(ClipMsg::Copy { id, pinned });
            }
            Command::ClipDelete { id, pinned } => {
                let _ = clips.send(ClipMsg::Delete { id, pinned });
            }
            Command::ClipPin { id, pinned } => {
                let _ = clips.send(ClipMsg::Pin { id, pinned });
            }
            Command::Rec {
                on: true,
                output,
                path,
            } => {
                let _ = recs.send(RecMsg::Start { output, path });
            }
            Command::Rec { on: false, .. } => {
                let _ = recs.send(RecMsg::Stop);
            }
        }
    }

    feeds.stop_all();
    drop((
        palettes, networks, nights, weathers, clips, recs, bright, feeds,
    ));
    // Se contestan las paletas que quedaban antes de cerrar la salida, el hilo de
    // luz cálida termina cerrando su programa, el del portapapeles cierra su vigía y
    // el de grabación la para y guarda el archivo (puede tardar 5 s). Los de red y
    // clima no se esperan (conectarse puede tardar 30 s): lo que emitan después se
    // descarta.
    let _ = palette_worker.join();
    let _ = night_worker.join();
    let _ = clip_worker.join();
    let _ = rec_worker.join();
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
        // Lo que se emitió es de una conexión vigente: tiene que seguir escuchando.
        assert!(shared.emit_state(0, state("DP-1")));
        assert!(written(&shared).contains("DP-1"));

        let generation = shared.out().restart();
        assert!(!shared.emit_state(0, state("VIEJA-1")));
        assert_eq!(written(&shared), "");
        assert!(!shared.failed(0, Some("vieja".into())));
        assert_eq!(written(&shared), "");

        // La conexión nueva vuelve a emitir aunque el estado no haya cambiado.
        assert!(shared.emit_state(generation, state("DP-1")));
        assert!(written(&shared).contains("DP-1"));

        // Con la salida cerrada ninguna conexión sigue.
        shared.out().closed = true;
        assert!(!shared.emit_state(generation, state("DP-2")));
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

    fn request(path: Option<&str>) -> PaletteRequest {
        PaletteRequest {
            path: path.map(String::from),
            hue: 302.0,
            chroma: 0.14,
            seed: 0,
            style: "vibrante".into(),
            dark: true,
        }
    }

    /// Como `answer_palette`, pero entra en pánico con la ruta `pánico`.
    fn panicky(seeds: &mut Seeds, request: PaletteRequest) -> Result<Event, String> {
        if request.path.as_deref() == Some("pánico") {
            panic!("se rompió todo");
        }
        answer_palette(seeds, request)
    }

    #[test]
    fn palette_panic_reports_and_keeps_answering() {
        let shared = Arc::new(Shared::new(Env::new(), Vec::new()));
        let (tx, worker) = spawn_palettes_with(shared.clone(), panicky);
        tx.send(request(Some("pánico"))).unwrap();
        tx.send(request(None)).unwrap();
        drop(tx);
        worker
            .join()
            .expect("el hilo de paletas no tiene que morir");

        let out = written(&shared);
        let lines: Vec<serde_json::Value> = out
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(lines.len(), 2, "{out}");
        assert_eq!(lines[0]["ev"], "error", "{out}");
        let msg = lines[0]["msg"].as_str().unwrap();
        assert!(
            msg.contains("paleta") && msg.contains("se rompió todo"),
            "{msg}"
        );
        assert_eq!(lines[1]["ev"], "palette", "{out}");
    }

    /// Clima de mentira, sin red.
    fn fake_weather(city: &str) -> Result<Event, String> {
        Ok(Event::Weather {
            city: city.into(),
            temp: 26,
            max: 31,
            icon: "cloud".into(),
            desc: "Nublado".into(),
        })
    }

    /// Entra en pánico con la ciudad `pánico`; si no, contesta con `fake_weather`.
    fn panicky_weather(cache: &mut weather::Cache, city: &str) -> Result<Event, String> {
        if city == "pánico" {
            panic!("se cayó el cielo");
        }
        cache.get(city, Instant::now(), &fake_weather)
    }

    #[test]
    fn weather_panic_reports_and_keeps_answering() {
        let shared = Arc::new(Shared::new(Env::new(), Vec::new()));
        let (tx, worker) = spawn_weather_with(shared.clone(), panicky_weather);
        tx.send("pánico".into()).unwrap();
        tx.send("Tucumán".into()).unwrap();
        drop(tx);
        worker.join().expect("el hilo del clima no tiene que morir");

        let out = written(&shared);
        let lines: Vec<serde_json::Value> = out
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(lines.len(), 2, "{out}");
        assert_eq!(lines[0]["ev"], "error", "{out}");
        let msg = lines[0]["msg"].as_str().unwrap();
        assert!(
            msg.contains("clima") && msg.contains("se cayó el cielo"),
            "{msg}"
        );
        assert_eq!(lines[1]["ev"], "weather", "{out}");
        assert_eq!(lines[1]["city"], "Tucumán", "{out}");
    }

    /// Trabajador de prueba: contesta cada pedido con un `Error` que lo repite.
    fn echo(env: Env, rx: mpsc::Receiver<String>, emit: &dyn Fn(Event)) {
        for msg in rx {
            emit(Event::error(format!("{msg} {}", env["NOMBRE"])));
        }
    }

    #[test]
    fn worker_gets_env_and_emits_until_sender_drops() {
        let env = Env::from([("NOMBRE".to_string(), "smooty".to_string())]);
        let shared = Arc::new(Shared::new(env, Vec::new()));
        let (tx, worker) = spawn_worker(shared.clone(), echo);
        tx.send("hola".into()).unwrap();
        drop(tx);
        worker.join().unwrap();
        assert_eq!(
            events(&shared),
            [serde_json::json!({"ev": "error", "msg": "hola smooty"})]
        );
    }

    fn events(shared: &Shared<Vec<u8>>) -> Vec<serde_json::Value> {
        written(shared)
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn night_off() -> serde_json::Value {
        serde_json::json!({"ev": "night", "on": false, "tool": ""})
    }

    #[test]
    fn night_error_is_followed_by_off() {
        let shared = Arc::new(Shared::new(Env::new(), Vec::new()));
        let (tx, worker) = spawn_night_with(shared.clone(), None, |_, _, _| {
            Err("no está instalado wlsunset ni hyprsunset".into())
        });
        tx.send((true, 60)).unwrap();
        drop(tx);
        worker.join().unwrap();

        let lines = events(&shared);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[0]["ev"], "error", "{lines:?}");
        assert_eq!(lines[0]["source"], "night", "{lines:?}");
        assert_eq!(lines[1], night_off());
    }

    #[test]
    fn night_panic_is_followed_by_off_and_keeps_answering() {
        let shared = Arc::new(Shared::new(Env::new(), Vec::new()));
        let (tx, worker) = spawn_night_with(shared.clone(), None, |_, on, warm| {
            if warm == 13 {
                panic!("se apagó el sol");
            }
            Ok(Event::Night {
                on,
                tool: "wlsunset".into(),
            })
        });
        tx.send((true, 13)).unwrap();
        // Se espera a que conteste, para que no se junte con el siguiente.
        let limit = Instant::now() + Duration::from_secs(5);
        while shared.out().writer.iter().filter(|&&b| b == b'\n').count() < 2 {
            assert!(Instant::now() < limit, "no contestó el primero");
            thread::sleep(Duration::from_millis(5));
        }
        tx.send((true, 60)).unwrap();
        drop(tx);
        worker.join().expect("el hilo de la luz no tiene que morir");

        let lines = events(&shared);
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert_eq!(lines[0]["ev"], "error", "{lines:?}");
        let msg = lines[0]["msg"].as_str().unwrap();
        assert!(
            msg.contains("luz cálida") && msg.contains("se apagó el sol"),
            "{msg}"
        );
        assert_eq!(lines[1], night_off());
        assert_eq!(lines[2]["on"], true, "{lines:?}");
    }

    #[test]
    fn night_applies_only_the_last_pending_request() {
        let shared = Arc::new(Shared::new(Env::new(), Vec::new()));
        let applied = Arc::new(Mutex::new(Vec::new()));
        let (started_tx, started) = mpsc::channel();
        let (go, gate) = mpsc::channel::<()>();
        let (tx, worker) = {
            let applied = applied.clone();
            spawn_night_with(shared.clone(), None, move |_, on, warm| {
                applied.lock().unwrap().push((on, warm));
                // El primero se queda esperando mientras llegan los demás.
                if warm == 10 {
                    started_tx.send(()).unwrap();
                    gate.recv().unwrap();
                }
                Ok(Event::Night {
                    on,
                    tool: "wlsunset".into(),
                })
            })
        };
        tx.send((true, 10)).unwrap();
        started.recv_timeout(Duration::from_secs(5)).unwrap();
        for request in [(true, 20), (false, 30), (true, 40)] {
            tx.send(request).unwrap();
        }
        go.send(()).unwrap();
        drop(tx);
        worker.join().unwrap();

        assert_eq!(*applied.lock().unwrap(), [(true, 10), (true, 40)]);
        assert_eq!(events(&shared).len(), 2);
    }

    #[test]
    fn night_cleans_up_after_a_previous_core_at_start() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("smooty/night.pid");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        // Un pid que no es de ningún wlsunset: se borra el archivo sin tocar a nadie.
        std::fs::write(&file, std::process::id().to_string()).unwrap();
        let shared = Arc::new(Shared::new(Env::new(), Vec::new()));
        let (tx, worker) = spawn_night_with(shared, Some(file.clone()), |_, on, _| {
            Ok(Event::Night {
                on,
                tool: String::new(),
            })
        });
        drop(tx);
        worker.join().unwrap();
        assert!(!file.exists());
    }
}
