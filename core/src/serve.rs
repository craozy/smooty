//! Bucle `serve`: escucha al compositor, atiende los pedidos de la shell y le
//! contesta con un evento JSON por línea.

use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use crate::ai::{self, AiMsg, AskReq, image::ImageReq};
use crate::color::{self, Style};
use crate::compositor::{self, Env, Keyboard, Kind, Output, Recency, State, Toplevel, Window};
use crate::config::display::{self, DisplayMsg};
use crate::config::write::{self as config_write, ConfigMsg};
use crate::cursor::{self, CursorMsg};
use crate::greeter::{self, GreeterMsg};
use crate::preview::{self, PreviewMsg};
use crate::proto::{Command, Event, PaletteRequest, Secret};
use crate::sys::clip::{self, ClipMsg};
use crate::sys::logind::{self, LogindMsg};
use crate::sys::night::{self, Night};
use crate::sys::pkg::{self, Job, OneAtATime, PkgMsg};
use crate::sys::power::{self, PowerMsg};
use crate::sys::rec::{self, RecMsg};
use crate::sys::ruido::{self, RuidoMsg};
use crate::sys::sun::Locator;
use crate::sys::upd::{self, UpdMsg};
use crate::sys::wallpapers::{self, WallMsg};
use crate::sys::webwall::{self, Download, Search, WebMsg};
use crate::sys::{Emit, brightness, caps, cmd, feeds::Feeds, net, netspeed, panic_text, weather};
use crate::themes::{self, Pal, ThemeMsg, matugen};

type WatchFn = fn(&Env, &AtomicU32, &mut dyn FnMut(State) -> bool) -> io::Result<()>;
type FocusFn = fn(&Env, &str) -> io::Result<()>;

/// Trabajador con su propio bucle: atiende los pedidos de `rx` hasta que se suelta el
/// `Sender`, y emite lo que tenga que contar.
type Worker<M> = fn(Env, mpsc::Receiver<M>, &dyn Fn(Event));

/// La fuente que mira el trabajador del portapapeles, no `Feeds`.
const CLIP: &str = "clip";

/// La fuente que mira el trabajador de la carpeta de fondos, no `Feeds`.
const WALLPAPERS: &str = "wallpapers";

/// Fuente de los errores de la paleta.
const PALETTE: &str = "palette";

/// El motor de paleta que no es el de Smooty.
const MATUGEN: &str = "matugen";

/// Cada cuánto la luz cálida con ciudad vuelve a mirar si allá es de noche.
const DUSK_CHECK: Duration = Duration::from_secs(60);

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
    windows: Option<Vec<Toplevel>>,
    /// Cuándo tuvo el foco cada ventana: sigue igual aunque se reconecte.
    recency: Recency,
    keyboard: Option<Keyboard>,
    rounding: Option<u32>,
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
        self.windows = None;
        self.keyboard = None;
        self.rounding = None;
        self.generation
    }
}

struct Shared<W> {
    env: Env,
    count: AtomicU32,
    out: Mutex<Out<W>>,
    /// La hora en ms desde 1970, para el uso de las ventanas.
    clock: fn() -> u64,
}

/// La hora del sistema en ms desde 1970.
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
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
                windows: None,
                recency: Recency::default(),
                keyboard: None,
                rounding: None,
                closed: false,
            }),
            clock: now_ms,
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
        if let Some(mut list) = state.windows {
            let now = (self.clock)();
            out.recency.stamp(&mut list, now);
            if out.windows.as_ref() != Some(&list) {
                out.write(&Event::Windows { list: list.clone() });
                out.windows = Some(list);
            }
        }
        if let Some(keyboard) = state.keyboard
            && out.keyboard.as_ref() != Some(&keyboard)
        {
            out.write(&Event::Keyboard {
                short: keyboard
                    .layouts
                    .get(keyboard.current)
                    .map_or_else(String::new, |name| compositor::short_layout(name)),
                layouts: keyboard.layouts.clone(),
                current: keyboard.current,
            });
            out.keyboard = Some(keyboard);
        }
        if let Some(px) = state.rounding
            && out.rounding != Some(px)
        {
            out.write(&Event::Rounding { px });
            out.rounding = Some(px);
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
        out.windows = None;
        out.keyboard = None;
        out.rounding = None;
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

/// La semilla número `seed`, o la primera si no existe.
pub fn chosen_seed(seeds: &[(f64, f64)], seed: usize) -> (f64, f64) {
    seeds
        .get(seed)
        .or_else(|| seeds.first())
        .copied()
        .unwrap_or((270.0, 0.006))
}

/// Evento de paleta a partir de la semilla número `seed` (la primera si no existe).
pub fn palette_event(seeds: Vec<(f64, f64)>, seed: usize, style: Style, dark: bool) -> Event {
    let (hue, chroma) = chosen_seed(&seeds, seed);
    Event::Palette {
        colors: color::palette_hex(hue, chroma, style, dark),
        dark: color::palette_hex(hue, chroma, style, true),
        seeds,
    }
}

/// Semillas ya extraídas, por ruta y fecha (ver `seeds_key`).
pub(crate) type Seeds = HashMap<String, Vec<(f64, f64)>>;

/// La clave de una imagen en `Seeds`: su ruta y su fecha, así una que se rehízo en el mismo
/// lugar (la miniatura de un video que cambió) se vuelve a leer.
pub(crate) fn seeds_key(path: &str) -> String {
    let when = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    format!("{path}\u{0}{when}")
}

/// Lo que contesta un pedido de paleta.
pub(crate) struct Answer {
    /// Un aviso para antes de la paleta: matugen falló y se usó la de Smooty.
    warning: Option<Event>,
    pub(crate) seeds: Vec<(f64, f64)>,
    /// La paleta, también para los temas y la pantalla de inicio.
    pub(crate) pal: Pal,
    /// La imagen de la que salió: la del pedido, o el primer cuadro de un fondo animado.
    pub(crate) path: Option<String>,
}

impl Answer {
    fn event(&self) -> Event {
        Event::Palette {
            seeds: self.seeds.clone(),
            colors: self.pal.colors.clone(),
            dark: self.pal.on_black().clone(),
        }
    }
}

/// A quiénes más les llega cada paleta que se emite.
struct Sinks {
    themes: mpsc::Sender<ThemeMsg>,
    cursor: mpsc::Sender<CursorMsg>,
    greeter: mpsc::Sender<GreeterMsg>,
}

/// Con el motor matugen y una imagen, los colores los calcula matugen (`which` lo
/// busca); si falla, se avisa y se usa la paleta de Smooty. Las semillas siempre son
/// las de Smooty. De un fondo animado se mira su primer cuadro (`thumbs`); sin él, va el
/// color del pedido.
pub(crate) fn answer_palette(
    seeds: &mut Seeds,
    mut request: PaletteRequest,
    which: &dyn Fn(&str) -> Option<PathBuf>,
    thumbs: &wallpapers::Thumbs,
) -> Result<Answer, String> {
    request.path = request.path.and_then(|path| thumbs.still(&path));
    let style = Style::parse(&request.style);
    let found = match &request.path {
        None => vec![(request.hue, request.chroma)],
        Some(path) => match seeds.get(&seeds_key(path)) {
            Some(found) => found.clone(),
            None => {
                let found = image_seeds(path)?;
                seeds.insert(seeds_key(path), found.clone());
                found
            }
        },
    };
    let mut warning = None;
    if request.engine == MATUGEN
        && let Some(path) = &request.path
    {
        match matugen::palette(path, style, request.dark, which) {
            Ok(pal) => {
                return Ok(Answer {
                    warning: None,
                    seeds: found,
                    pal,
                    path: request.path,
                });
            }
            Err(msg) => warning = Some(Event::error_from(PALETTE, format!("matugen: {msg}"))),
        }
    }
    let (hue, chroma) = chosen_seed(&found, request.seed);
    let pal = Pal::smooty(hue, chroma, style, request.dark);
    Ok(Answer {
        warning,
        seeds: found,
        pal,
        path: request.path,
    })
}

/// Contesta los pedidos de paleta en un hilo propio, de a uno y en el orden en que
/// llegan: decodificar una imagen tarda y no tiene que frenar los otros pedidos.
/// Cada paleta también va a `sinks`. Termina cuando se suelta el `Sender`, después
/// de contestar lo que quedaba.
fn spawn_palettes<W: Write + Send + 'static>(
    shared: Arc<Shared<W>>,
    sinks: Sinks,
) -> (mpsc::Sender<PaletteRequest>, JoinHandle<()>) {
    let path = shared.env.get("PATH").cloned();
    let thumbs = wallpapers::Thumbs::new(&shared.env);
    spawn_palettes_with(shared, sinks, move |seeds, request| {
        answer_palette(
            seeds,
            request,
            &|prog| cmd::which(prog, path.as_deref()),
            &thumbs,
        )
    })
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
    sinks: Sinks,
    mut job: impl FnMut(&mut Seeds, PaletteRequest) -> Result<Answer, String> + Send + 'static,
) -> (mpsc::Sender<PaletteRequest>, JoinHandle<()>) {
    let (tx, rx) = mpsc::channel::<PaletteRequest>();
    let worker = thread::spawn(move || {
        let mut seeds = Seeds::new();
        for request in rx {
            let event = shielded(
                &mut seeds,
                Seeds::new,
                PALETTE,
                "el cálculo de la paleta",
                |seeds| {
                    let answer = job(seeds, request)?;
                    if let Some(warning) = &answer.warning {
                        shared.emit(warning);
                    }
                    let event = answer.event();
                    // Si un trabajador ya no está, no hay a quién dársela.
                    let _ = sinks.themes.send(ThemeMsg::Palette(answer.pal.clone()));
                    let _ = sinks.cursor.send(CursorMsg::Palette(answer.pal.clone()));
                    let _ = sinks.greeter.send(GreeterMsg::Palette {
                        pal: answer.pal,
                        path: answer.path,
                    });
                    Ok(event)
                },
            );
            shared.emit(&event);
        }
    });
    (tx, worker)
}

/// Pedido para el hilo de red.
enum NetAction {
    Radio(bool),
    Connect(String, Option<Secret>),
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
                            net::connect(&ssid, password.as_ref())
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

/// Pedido de luz cálida: prendida, calidez y ciudad (vacía: sin horario).
type NightRequest = (bool, u8, String);

/// Prende, ajusta o apaga la luz cálida en un hilo propio que es dueño del programa
/// que la hace. Con ciudad, la luz pedida se prende solo de noche allá. Al soltarse el
/// `Sender` el hilo termina y el programa se cierra.
fn spawn_night<W: Write + Send + 'static>(
    shared: Arc<Shared<W>>,
    kind: Option<Kind>,
) -> (mpsc::Sender<NightRequest>, JoinHandle<()>) {
    let path = shared.env.get("PATH").cloned();
    let pid_file = night::pid_file(&shared.env);
    let mut locator = Locator::new();
    spawn_night_with(
        shared,
        pid_file,
        DUSK_CHECK,
        move |city, now| locator.is_night(city, now),
        move |night, on, warm| {
            night.apply(kind, on, warm, &|prog| cmd::which(prog, path.as_deref()))
        },
    )
}

/// Como `spawn_night`, aplicando con `job` y preguntando con `is_night` si es de noche
/// en una ciudad (`None`: no se sabe, y entonces se prende). Además de con cada pedido,
/// cada `check` vuelve a mirar y aplica si cambió. Con `pid_file`, al arrancar cierra
/// el programa que haya dejado un núcleo anterior y anota ahí el suyo.
fn spawn_night_with<W: Write + Send + 'static>(
    shared: Arc<Shared<W>>,
    pid_file: Option<PathBuf>,
    check: Duration,
    mut is_night: impl FnMut(&str, SystemTime) -> Option<bool> + Send + 'static,
    mut job: impl FnMut(&mut Night, bool, u8) -> Result<Event, String> + Send + 'static,
) -> (mpsc::Sender<NightRequest>, JoinHandle<()>) {
    let (tx, rx) = mpsc::channel::<NightRequest>();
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
        // El último pedido y si quedó prendida al aplicarlo.
        let mut last: Option<NightRequest> = None;
        let mut applied: Option<bool> = None;
        loop {
            let asked = match rx.recv_timeout(check) {
                Ok(mut request) => {
                    // Mientras se aplicaba el anterior pudieron llegar varios (al mover
                    // la calidez): solo importa el último.
                    while let Ok(newer) = rx.try_recv() {
                        request = newer;
                    }
                    last = Some(request);
                    true
                }
                Err(RecvTimeoutError::Timeout) => false,
                Err(RecvTimeoutError::Disconnected) => break,
            };
            let Some((on, warm, city)) = &last else {
                continue;
            };
            let want =
                *on && (city.is_empty() || is_night(city, SystemTime::now()).unwrap_or(true));
            if !asked && applied == Some(want) {
                continue;
            }
            applied = Some(want);
            let warm = *warm;
            // Tras un pánico se arranca de cero: al soltarse el `Night` anterior se
            // cierra su programa.
            let event = shielded(&mut night, fresh, "night", "la luz cálida", |night| {
                job(night, want, warm)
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

/// Enfoca o cierra (`what`) una ventana en un hilo propio, como el cambio de espacio: un
/// compositor colgado no frena los pedidos.
fn window_action<W: Write + Send + 'static>(
    shared: &Arc<Shared<W>>,
    kind: Option<Kind>,
    id: String,
    what: &'static str,
    action: fn(Kind, &Env, &str) -> io::Result<()>,
) {
    let Some(kind) = kind else {
        shared.emit(&Event::error_from(
            COMPOSITOR,
            format!("no se pudo {what} la ventana: compositor desconocido"),
        ));
        return;
    };
    let shared = shared.clone();
    thread::spawn(move || {
        if let Err(e) = action(kind, &shared.env, &id) {
            shared.emit(&Event::error_from(
                COMPOSITOR,
                format!("no se pudo {what} la ventana: {e}"),
            ));
        }
    });
}

/// Busca y baja fondos de la web en un hilo propio. No se lo espera al cerrar: una
/// bajada puede tardar dos minutos, y lo que emita después se descarta.
fn spawn_web<W: Write + Send + 'static>(shared: Arc<Shared<W>>) -> mpsc::Sender<WebMsg> {
    let (tx, rx) = mpsc::channel::<WebMsg>();
    let env = shared.env.clone();
    thread::spawn(move || webwall::worker(env, rx, Arc::new(move |e| shared.emit(&e))));
    tx
}

/// Busca e instala paquetes en un hilo propio, con el turno `turn` (una instalación a la
/// vez con «Actualizar todo»). No se lo espera al cerrar: una instalación puede tardar
/// horas, y lo que emita después se descarta.
fn spawn_pkg<W: Write + Send + 'static>(
    shared: Arc<Shared<W>>,
    turn: OneAtATime,
) -> mpsc::Sender<PkgMsg> {
    let (tx, rx) = mpsc::channel::<PkgMsg>();
    let env = shared.env.clone();
    thread::spawn(move || pkg::worker(env, turn, rx, Arc::new(move |e| shared.emit(&e))));
    tx
}

/// Revisa e instala las actualizaciones en un hilo propio, con el mismo turno que
/// Paquetes. No se lo espera al cerrar, como a Paquetes.
fn spawn_upd<W: Write + Send + 'static>(
    shared: Arc<Shared<W>>,
    turn: OneAtATime,
) -> mpsc::Sender<UpdMsg> {
    let (tx, rx) = mpsc::channel::<UpdMsg>();
    let env = shared.env.clone();
    thread::spawn(move || upd::worker(env, turn, rx, Arc::new(move |e| shared.emit(&e))));
    tx
}

/// Atiende los pedidos de IA en un hilo propio (cada pedido en el suyo).
fn spawn_ai<W: Write + Send + 'static>(
    shared: Arc<Shared<W>>,
) -> (mpsc::Sender<AiMsg>, JoinHandle<()>) {
    let (tx, rx) = mpsc::channel::<AiMsg>();
    let env = shared.env.clone();
    let worker = thread::spawn(move || ai::worker(env, rx, Arc::new(move |e| shared.emit(&e))));
    (tx, worker)
}

/// El pedido de una línea. Puede traer una contraseña (que en el pedido queda en un
/// `Secret`): después de leerla se pone en cero `line`, la copia que da `split`. Lo que quedó
/// en el búfer de `input`, y lo que dejó `split` al agrandar su vector, no se borra.
fn read_request(line: &mut [u8]) -> serde_json::Result<Command> {
    let command = serde_json::from_slice::<Command>(line);
    cmd::wipe(line);
    command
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
    // Lo que hay instalado y cómo está la pantalla de inicio: leerlo puede tardar.
    {
        let shared = shared.clone();
        thread::spawn(move || shared.emit(&caps::caps(&shared.env)));
    }
    {
        let shared = shared.clone();
        thread::spawn(move || {
            shared.emit(&greeter::status(&greeter::Paths::from_env(&shared.env)));
        });
    }
    net::reap_stale(&shared.env);

    let emit: Emit = {
        let shared = shared.clone();
        Arc::new(move |event| shared.emit(&event))
    };
    let (themes, themes_worker) = spawn_worker(shared.clone(), themes::worker);
    let (cursors, cursor_worker) = spawn_worker(shared.clone(), cursor::worker);
    let (greeters, greeter_worker) = spawn_worker(shared.clone(), greeter::worker);
    let sinks = Sinks {
        themes: themes.clone(),
        cursor: cursors.clone(),
        greeter: greeters.clone(),
    };
    let (palettes, palette_worker) = spawn_palettes(shared.clone(), sinks);
    let networks = spawn_net(shared.clone());
    let (nights, night_worker) = spawn_night(shared.clone(), kind);
    let weathers = spawn_weather(shared.clone());
    let (clips, clip_worker) = spawn_worker(shared.clone(), clip::worker);
    let (recs, rec_worker) = spawn_worker(shared.clone(), rec::worker);
    let (configs, config_worker) = spawn_worker(shared.clone(), config_write::worker);
    let (displays, display_worker) = spawn_worker(shared.clone(), display::worker);
    let (logind, logind_worker) = spawn_worker(shared.clone(), logind::worker);
    let (ruido, ruido_worker) = spawn_worker(shared.clone(), ruido::worker);
    let (walls, wall_worker) = spawn_worker(shared.clone(), wallpapers::worker);
    let webs = spawn_web(shared.clone());
    let turn = OneAtATime::default();
    let pkgs = spawn_pkg(shared.clone(), turn.clone());
    let upds = spawn_upd(shared.clone(), turn);
    let (speeds, speed_worker) = spawn_worker(shared.clone(), netspeed::worker);
    let (powers, power_worker) = spawn_worker(shared.clone(), power::worker);
    let (ais, ai_worker) = spawn_ai(shared.clone());
    // No se espera al cerrar: a lo sumo deja una imagen a medio leer.
    let (previews, _) = spawn_worker(shared.clone(), preview::worker);
    let mut feeds = Feeds::new(emit.clone());
    let bright = brightness::setter(emit);

    for line in input.split(b'\n') {
        let Ok(mut line) = line else { break };
        if line.trim_ascii().is_empty() {
            continue;
        }
        let command = match read_request(&mut line) {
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
            Command::FocusWindow { id } => {
                window_action(&shared, kind, id, "enfocar", compositor::focus_window);
            }
            Command::CloseWindow { id } => {
                window_action(&shared, kind, id, "cerrar", compositor::close_window);
            }
            Command::PowerProfile { set } => {
                let _ = powers.send(PowerMsg::Set(set));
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
            Command::Palette(request) => {
                // El hilo de paletas vive hasta que se suelta `palettes`, más abajo.
                let _ = palettes.send(request);
            }
            Command::Preview(request) => {
                let _ = previews.send(PreviewMsg::Palette(request));
            }
            Command::ImageSeeds { paths } => {
                let _ = previews.send(PreviewMsg::Seeds(paths));
            }
            // Si un hilo de trabajo ya no está, el pedido se pierde: no hay a quién dárselo.
            Command::Watch { source } if source == CLIP => {
                let _ = clips.send(ClipMsg::Watch(true));
            }
            Command::Unwatch { source } if source == CLIP => {
                let _ = clips.send(ClipMsg::Watch(false));
            }
            Command::Watch { source } if source == WALLPAPERS => {
                let _ = walls.send(WallMsg::Watch(true));
            }
            Command::Unwatch { source } if source == WALLPAPERS => {
                let _ = walls.send(WallMsg::Watch(false));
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
            Command::Night { on, warm, city } => {
                let _ = nights.send((on, warm, city));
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
            Command::ClipText { id, pinned } => {
                let _ = clips.send(ClipMsg::Text { id, pinned });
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
            Command::WriteConfig { settings, force } => {
                let _ = configs.send(ConfigMsg::Write {
                    settings: Box::new(settings),
                    force,
                });
            }
            Command::CaptureBinds { on } => {
                let _ = configs.send(ConfigMsg::Capture(on));
            }
            Command::SwitchLayout => {
                let _ = configs.send(ConfigMsg::SwitchLayout);
            }
            Command::DisplayQuery => {
                let _ = displays.send(DisplayMsg::Query);
            }
            Command::SetDisplay { output, mode } => {
                let _ = displays.send(DisplayMsg::Set { output, mode });
            }
            Command::ConfirmDisplay => {
                let _ = displays.send(DisplayMsg::Confirm);
            }
            Command::RevertDisplay => {
                let _ = displays.send(DisplayMsg::Revert);
            }
            Command::ScreenPower { on } => {
                let _ = displays.send(DisplayMsg::Power(on));
            }
            Command::Themes {
                apps,
                custom,
                terminal,
            } => {
                let _ = themes.send(ThemeMsg::Config {
                    apps,
                    custom,
                    terminal,
                });
            }
            Command::Cursor { choice } => {
                let _ = cursors.send(CursorMsg::Choice(choice));
            }
            Command::ThemeLink { id } => {
                let _ = themes.send(ThemeMsg::Link(id));
            }
            Command::ZenInstall { password } => {
                let _ = themes.send(ThemeMsg::Zen(password));
            }
            Command::NvimInstall { force } => {
                let _ = themes.send(ThemeMsg::Nvim(force));
            }
            Command::SleepReady => {
                let _ = logind.send(LogindMsg::SleepReady);
            }
            Command::Ruido { on } => {
                let _ = ruido.send(RuidoMsg::Set(on));
            }
            Command::WallpaperDir { path } => {
                let _ = ais.send(AiMsg::Dir(path.clone()));
                let _ = webs.send(WebMsg::Dir(path.clone()));
                let _ = walls.send(WallMsg::Dir(path));
            }
            Command::WebSearch {
                id,
                query,
                sources,
                min_w,
                min_h,
                page,
            } => {
                let _ = webs.send(WebMsg::Search(Search {
                    id,
                    query,
                    sources,
                    min_w,
                    min_h,
                    page,
                }));
            }
            Command::WebDownload {
                source,
                id,
                full,
                ext,
            } => {
                let _ = webs.send(WebMsg::Download(Download {
                    source,
                    id,
                    full,
                    ext,
                }));
            }
            Command::AiAsk {
                id,
                task,
                messages,
                system,
                json,
            } => {
                let _ = ais.send(AiMsg::Ask(AskReq {
                    id,
                    task,
                    messages,
                    system,
                    json,
                }));
            }
            Command::AiCancel { id } => {
                let _ = ais.send(AiMsg::Cancel(id));
            }
            Command::AiStatus => {
                let _ = ais.send(AiMsg::Status);
            }
            Command::AiKey { provider, key } => {
                let _ = ais.send(AiMsg::Key { provider, key });
            }
            Command::AiTest { engine } => {
                let _ = ais.send(AiMsg::Test(engine));
            }
            Command::AiImage {
                id,
                prompt,
                w,
                h,
                n,
            } => {
                let _ = ais.send(AiMsg::Image(ImageReq {
                    id,
                    prompt,
                    w,
                    h,
                    n,
                }));
            }
            Command::Dictate { on } => {
                let _ = ais.send(AiMsg::Dictate(on));
            }
            Command::PkgSearch { id, q } => {
                let _ = pkgs.send(PkgMsg::Search { id, q });
            }
            Command::PkgHelper => {
                let _ = pkgs.send(PkgMsg::Helper);
            }
            Command::PkgPkgbuild { name } => {
                let _ = pkgs.send(PkgMsg::Pkgbuild(name));
            }
            Command::PkgInstall {
                id,
                name,
                origin,
                password,
            } => {
                let _ = pkgs.send(PkgMsg::Install(Job {
                    id,
                    name,
                    origin,
                    password,
                }));
            }
            Command::UpdCheck => {
                let _ = upds.send(UpdMsg::Check);
            }
            Command::UpdRun { id, password, aur } => {
                let _ = upds.send(UpdMsg::Run { id, password, aur });
            }
            Command::NetWatch { on } => {
                let _ = speeds.send(on);
            }
            Command::GreeterSync { look } => {
                let _ = greeters.send(GreeterMsg::Sync(look));
            }
            Command::GreeterAuto {
                on,
                user,
                session,
                password,
            } => {
                let _ = greeters.send(GreeterMsg::Auto {
                    on,
                    user,
                    session,
                    password,
                });
            }
        }
    }

    feeds.stop_all();
    drop((
        palettes, networks, nights, weathers, clips, recs, bright, feeds, configs, displays,
        logind, ruido, walls, previews, webs, pkgs, ais, upds, speeds, powers,
    ));
    // Se contestan las paletas que quedaban antes de cerrar la salida. El hilo de
    // paletas tiene su copia de los canales de temas y de la pantalla de inicio: recién
    // cuando termina se pueden soltar los de acá.
    let _ = palette_worker.join();
    drop((themes, cursors, greeters));
    // El hilo de luz cálida termina cerrando su programa, el del portapapeles cierra su
    // vigía, el de grabación la para y guarda el archivo (puede tardar 5 s), el de la
    // pantalla vuelve atrás lo que no se confirmó, el de la configuración sale de la
    // captura de teclas, el del ruido cierra su `pipewire` y el de logind suelta el
    // inhibidor; el de IA cancela lo que quedaba y para el dictado; el de la velocidad guarda
    // lo del día; el del perfil de energía cierra su `gdbus`. Los de red y clima no se esperan (conectarse puede tardar 30 s): lo
    // que emitan después se descarta.
    for worker in [
        night_worker,
        clip_worker,
        rec_worker,
        config_worker,
        display_worker,
        themes_worker,
        cursor_worker,
        greeter_worker,
        logind_worker,
        ruido_worker,
        wall_worker,
        ai_worker,
        speed_worker,
        power_worker,
    ] {
        let _ = worker.join();
    }
    // Lo que siga llegando de hilos sueltos ya no se escribe.
    shared.out().closed = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_lines_are_wiped_after_reading() {
        let mut line =
            br#"{"cmd":"pkg_install","id":1,"name":"btop","origin":"repo","password":"clave"}"#
                .to_vec();
        let command = read_request(&mut line).unwrap();
        assert!(matches!(command, Command::PkgInstall { .. }));
        assert!(line.iter().all(|&b| b == 0), "{line:?}");
        let mut bad = b"{\"cmd\":\"otro\",\"password\":\"clave\"}".to_vec();
        assert!(read_request(&mut bad).is_err());
        assert!(bad.iter().all(|&b| b == 0));
    }

    fn state(output: &str) -> State {
        State {
            outputs: vec![Output {
                output: output.into(),
                ..Output::default()
            }],
            window: None,
            windows: None,
            keyboard: None,
            rounding: None,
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

    fn with_keyboard(layouts: &[&str], current: usize) -> State {
        State {
            keyboard: Some(Keyboard {
                layouts: layouts.iter().map(|l| l.to_string()).collect(),
                current,
            }),
            ..state("DP-1")
        }
    }

    #[test]
    fn keyboard_change_is_emitted_once() {
        let shared = Shared::new(Env::new(), Vec::new());
        shared.emit_state(0, with_keyboard(&["Spanish", "English (US)"], 0));
        shared.emit_state(0, with_keyboard(&["Spanish", "English (US)"], 0));
        let keyboards: Vec<serde_json::Value> = events(&shared)
            .into_iter()
            .filter(|e| e["ev"] == "keyboard")
            .collect();
        assert_eq!(
            keyboards,
            [serde_json::json!({
                "ev": "keyboard",
                "layouts": ["Spanish", "English (US)"],
                "current": 0,
                "short": compositor::short_layout("Spanish"),
            })]
        );

        // Otro idioma se emite; un estado sin teclado no emite nada.
        shared.emit_state(0, with_keyboard(&["Spanish", "English (US)"], 1));
        shared.emit_state(0, state("DP-1"));
        let after = events(&shared);
        assert_eq!(after.len(), 1, "{after:?}");
        assert_eq!(after[0]["current"], 1, "{after:?}");

        // Una conexión nueva lo vuelve a mandar aunque no haya cambiado.
        let generation = shared.out().restart();
        shared.emit_state(generation, with_keyboard(&["Spanish", "English (US)"], 1));
        assert!(
            events(&shared).iter().any(|e| e["ev"] == "keyboard"),
            "no se volvió a mandar el teclado"
        );
    }

    #[test]
    fn rounding_change_is_emitted_once() {
        let shared = Shared::new(Env::new(), Vec::new());
        let with = |px| State {
            rounding: px,
            ..state("DP-1")
        };
        for px in [Some(10), Some(10), None, Some(0)] {
            shared.emit_state(0, with(px));
        }
        let seen: Vec<_> = events(&shared)
            .into_iter()
            .filter(|e| e["ev"] == "rounding")
            .map(|e| e["px"].clone())
            .collect();
        assert_eq!(seen, [10, 0]);
    }

    fn with_windows(focused: &str) -> State {
        let window = |id: &str, rank| Toplevel {
            id: id.into(),
            app: "kitty".into(),
            focused: id == focused,
            rank,
            ..Toplevel::default()
        };
        State {
            windows: Some(vec![window("1", 0), window("2", 1)]),
            ..state("DP-1")
        }
    }

    fn window_lists(shared: &Shared<Vec<u8>>) -> Vec<Vec<(String, u64)>> {
        events(shared)
            .into_iter()
            .filter(|e| e["ev"] == "windows")
            .map(|e| {
                e["list"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|w| {
                        (
                            w["id"].as_str().unwrap().into(),
                            w["used"].as_u64().unwrap(),
                        )
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn windows_are_stamped_and_emitted_on_change() {
        let mut shared = Shared::new(Env::new(), Vec::new());
        shared.clock = || 5_000;
        let list = |a: u64, b: u64| vec![("1".to_string(), a), ("2".to_string(), b)];
        shared.emit_state(0, with_windows("1"));
        shared.emit_state(0, with_windows("1"));
        assert_eq!(window_lists(&shared), [list(5_000, 4_998)]);

        shared.clock = || 9_000;
        shared.emit_state(0, with_windows("2"));
        // Sin la lista (no se pudo leer) no se manda nada.
        shared.emit_state(0, state("DP-1"));
        assert_eq!(window_lists(&shared), [list(5_000, 9_000)]);

        // Una conexión nueva la vuelve a mandar, con lo que ya se sabía del uso.
        let generation = shared.out().restart();
        shared.emit_state(generation, with_windows("2"));
        assert_eq!(window_lists(&shared), [list(5_000, 9_000)]);
    }

    fn request(path: Option<&str>) -> PaletteRequest {
        PaletteRequest {
            path: path.map(String::from),
            hue: 302.0,
            chroma: 0.14,
            seed: 0,
            style: "vibrante".into(),
            dark: true,
            engine: String::new(),
        }
    }

    /// Ningún programa instalado.
    fn nothing(_: &str) -> Option<PathBuf> {
        None
    }

    /// Como `answer_palette`, pero entra en pánico con la ruta `pánico`.
    fn panicky(seeds: &mut Seeds, request: PaletteRequest) -> Result<Answer, String> {
        if request.path.as_deref() == Some("pánico") {
            panic!("se rompió todo");
        }
        answer_palette(
            seeds,
            request,
            &nothing,
            &wallpapers::Thumbs::new(&Env::new()),
        )
    }

    /// Los canales de temas y de la pantalla de inicio, con sus receptores.
    fn sinks() -> (Sinks, mpsc::Receiver<ThemeMsg>, mpsc::Receiver<GreeterMsg>) {
        let (themes, themes_rx) = mpsc::channel();
        let (greeter, greeter_rx) = mpsc::channel();
        // El cursor no se mira acá: si no hay quién reciba, no pasa nada.
        let (cursor, _) = mpsc::channel();
        let sinks = Sinks {
            themes,
            cursor,
            greeter,
        };
        (sinks, themes_rx, greeter_rx)
    }

    #[test]
    fn palette_goes_to_themes_and_greeter() {
        let shared = Arc::new(Shared::new(Env::new(), Vec::new()));
        let (sinks, themes, greeter) = sinks();
        let (tx, worker) = spawn_palettes_with(shared.clone(), sinks, panicky);
        tx.send(request(None)).unwrap();
        drop(tx);
        worker.join().unwrap();

        let lines = events(&shared);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["ev"], "palette", "{lines:?}");
        let expected = Pal::smooty(302.0, 0.14, Style::Vibrante, true);
        assert_eq!(
            expected.other,
            color::palette_hex(302.0, 0.14, Style::Vibrante, false)
        );
        assert_eq!(expected.roles, None);
        assert_eq!(
            lines[0]["colors"],
            serde_json::to_value(&expected.colors).unwrap()
        );
        match themes.try_recv() {
            Ok(ThemeMsg::Palette(pal)) => assert_eq!(pal, expected),
            other => panic!("temas recibió {other:?}"),
        }
        match greeter.try_recv() {
            Ok(GreeterMsg::Palette { pal, path }) => {
                assert_eq!(pal, expected);
                assert_eq!(path, None);
            }
            other => panic!("la pantalla de inicio recibió {other:?}"),
        }
    }

    #[test]
    fn matugen_failure_warns_and_uses_smooty() {
        let shared = Arc::new(Shared::new(Env::new(), Vec::new()));
        let (sinks, themes, _greeter) = sinks();
        let salar = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../shell/assets/fondos/salar.jpg"
        );
        let (tx, worker) = spawn_palettes_with(shared.clone(), sinks, panicky);
        tx.send(PaletteRequest {
            engine: "matugen".into(),
            ..request(Some(salar))
        })
        .unwrap();
        drop(tx);
        worker.join().unwrap();

        let lines = events(&shared);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[0]["ev"], "error", "{lines:?}");
        assert_eq!(lines[0]["source"], "palette", "{lines:?}");
        assert!(
            lines[0]["msg"].as_str().unwrap().starts_with("matugen: "),
            "{lines:?}"
        );
        assert_eq!(lines[1]["ev"], "palette", "{lines:?}");
        assert_eq!(lines[1]["colors"].as_object().unwrap().len(), 12);
        match themes.try_recv() {
            Ok(ThemeMsg::Palette(pal)) => assert_eq!(pal.roles, None),
            other => panic!("temas recibió {other:?}"),
        }
    }

    #[test]
    fn animated_wallpaper_colors_come_from_its_first_frame() {
        let tmp = tempfile::tempdir().unwrap();
        let env = Env::from([("HOME".into(), tmp.path().display().to_string())]);
        let thumbs = wallpapers::Thumbs::new(&env);
        let video = tmp.path().join("mar.mp4");
        std::fs::write(&video, b"").unwrap();
        let video = video.to_str().unwrap();
        // Sin miniatura (y sin ffmpeg): los colores del tema que viene en el pedido.
        let mut seeds = Seeds::new();
        let answer = answer_palette(&mut seeds, request(Some(video)), &nothing, &thumbs).unwrap();
        assert_eq!(answer.seeds, [(302.0, 0.14)]);
        assert_eq!(answer.path, None);
        // Con la miniatura: los suyos, y es lo que va a la pantalla de inicio.
        let thumb = thumbs.path(video);
        std::fs::create_dir_all(thumb.parent().unwrap()).unwrap();
        std::fs::copy(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../shell/tests/fixtures/cian.png"
            ),
            &thumb,
        )
        .unwrap();
        let answer = answer_palette(&mut seeds, request(Some(video)), &nothing, &thumbs).unwrap();
        let (hue, chroma) = answer.seeds[0];
        assert!(
            (150.0..230.0).contains(&hue) && chroma > 0.05,
            "{hue} {chroma}"
        );
        assert_eq!(answer.path.as_deref(), thumb.to_str());
        // Si la miniatura se vuelve a hacer (el video cambió), los colores son los nuevos.
        std::fs::copy(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../shell/tests/fixtures/magenta.png"
            ),
            &thumb,
        )
        .unwrap();
        std::fs::File::options()
            .write(true)
            .open(&thumb)
            .unwrap()
            .set_modified(SystemTime::now() + Duration::from_secs(60))
            .unwrap();
        let answer = answer_palette(&mut seeds, request(Some(video)), &nothing, &thumbs).unwrap();
        let (hue, _) = answer.seeds[0];
        assert!(!(150.0..230.0).contains(&hue), "{hue}");
        // Un GIF sin ffmpeg: su primer cuadro (rojo).
        let gif = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../shell/tests/fixtures/animado.gif"
        );
        let answer = answer_palette(&mut seeds, request(Some(gif)), &nothing, &thumbs).unwrap();
        let (hue, chroma) = answer.seeds[0];
        assert!(
            !(50.0..=340.0).contains(&hue) && chroma > 0.1,
            "{hue} {chroma}"
        );
        assert_eq!(answer.path.as_deref(), Some(gif));
        // Una imagen va tal cual.
        let salar = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../shell/assets/fondos/salar.jpg"
        );
        let answer = answer_palette(&mut seeds, request(Some(salar)), &nothing, &thumbs).unwrap();
        assert_eq!(answer.path.as_deref(), Some(salar));
    }

    #[test]
    fn palette_panic_reports_and_keeps_answering() {
        let shared = Arc::new(Shared::new(Env::new(), Vec::new()));
        let (sinks, _themes, _greeter) = sinks();
        let (tx, worker) = spawn_palettes_with(shared.clone(), sinks, panicky);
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
            min: 19,
            icon: "cloud".into(),
            desc: "Nublado".into(),
            feels: None,
            humidity: None,
            wind: None,
            offset: 0,
            hours: Vec::new(),
            days: Vec::new(),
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
        let (tx, worker) = spawn_night_with(shared.clone(), None, DAWN, unplaced, |_, _, _| {
            Err("no está instalado wlsunset ni hyprsunset".into())
        });
        tx.send((true, 60, String::new())).unwrap();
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
        let (tx, worker) = spawn_night_with(shared.clone(), None, DAWN, unplaced, |_, on, warm| {
            if warm == 13 {
                panic!("se apagó el sol");
            }
            Ok(Event::Night {
                on,
                tool: "wlsunset".into(),
            })
        });
        tx.send((true, 13, String::new())).unwrap();
        // Se espera a que conteste, para que no se junte con el siguiente.
        let limit = Instant::now() + Duration::from_secs(5);
        while shared.out().writer.iter().filter(|&&b| b == b'\n').count() < 2 {
            assert!(Instant::now() < limit, "no contestó el primero");
            thread::sleep(Duration::from_millis(5));
        }
        tx.send((true, 60, String::new())).unwrap();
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
            spawn_night_with(shared.clone(), None, DAWN, unplaced, move |_, on, warm| {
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
        tx.send((true, 10, String::new())).unwrap();
        started.recv_timeout(Duration::from_secs(5)).unwrap();
        for (on, warm) in [(true, 20), (false, 30), (true, 40)] {
            tx.send((on, warm, String::new())).unwrap();
        }
        go.send(()).unwrap();
        drop(tx);
        worker.join().unwrap();

        assert_eq!(*applied.lock().unwrap(), [(true, 10), (true, 40)]);
        assert_eq!(events(&shared).len(), 2);
    }

    /// Espera de la luz cálida en las pruebas que no miran el horario.
    const DAWN: Duration = Duration::from_secs(60);

    /// Ninguna ciudad se puede ubicar.
    fn unplaced(_: &str, _: SystemTime) -> Option<bool> {
        None
    }

    #[test]
    fn night_follows_the_schedule_of_the_city() {
        let shared = Arc::new(Shared::new(Env::new(), Vec::new()));
        let applied = Arc::new(Mutex::new(Vec::new()));
        // De día, de día, de noche, y después siempre de noche.
        let answers = Arc::new(Mutex::new(vec![Some(false), Some(false), Some(true)]));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (tx, worker) = {
            let (applied, answers, asked) = (applied.clone(), answers.clone(), asked.clone());
            spawn_night_with(
                shared.clone(),
                None,
                Duration::from_millis(20),
                move |city, _| {
                    asked.lock().unwrap().push(city.to_string());
                    let mut answers = answers.lock().unwrap();
                    if answers.is_empty() {
                        Some(true)
                    } else {
                        answers.remove(0)
                    }
                },
                move |_, on, warm| {
                    applied.lock().unwrap().push((on, warm));
                    Ok(Event::Night {
                        on,
                        tool: "wlsunset".into(),
                    })
                },
            )
        };
        tx.send((true, 60, "Tucumán".into())).unwrap();
        let limit = Instant::now() + Duration::from_secs(5);
        while applied.lock().unwrap().len() < 2 {
            assert!(Instant::now() < limit, "no se prendió de noche");
            thread::sleep(Duration::from_millis(10));
        }
        // Siguió mirando, pero sin volver a aplicar lo mismo.
        thread::sleep(Duration::from_millis(100));
        drop(tx);
        worker.join().unwrap();

        assert_eq!(*applied.lock().unwrap(), [(false, 60), (true, 60)]);
        assert!(asked.lock().unwrap().iter().all(|c| c == "Tucumán"));
        let lines = events(&shared);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[0]["on"], false, "{lines:?}");
        assert_eq!(lines[1]["on"], true, "{lines:?}");
    }

    #[test]
    fn night_without_city_or_place_does_what_was_asked() {
        let shared = Arc::new(Shared::new(Env::new(), Vec::new()));
        let applied = Arc::new(Mutex::new(Vec::new()));
        let (tx, worker) = {
            let applied = applied.clone();
            spawn_night_with(shared.clone(), None, DAWN, unplaced, move |_, on, warm| {
                applied.lock().unwrap().push((on, warm));
                Ok(Event::Night {
                    on,
                    tool: String::new(),
                })
            })
        };
        // Sin ciudad no se pregunta; una ciudad que no se ubica cuenta como de noche.
        tx.send((true, 40, String::new())).unwrap();
        tx.send((true, 50, "Ningunlado".into())).unwrap();
        drop(tx);
        worker.join().unwrap();
        let applied = applied.lock().unwrap();
        assert_eq!(applied.last(), Some(&(true, 50)), "{applied:?}");
    }

    #[test]
    fn night_cleans_up_after_a_previous_core_at_start() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("smooty/night.pid");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        // Un pid que no es de ningún wlsunset: se borra el archivo sin tocar a nadie.
        std::fs::write(&file, std::process::id().to_string()).unwrap();
        let shared = Arc::new(Shared::new(Env::new(), Vec::new()));
        let (tx, worker) =
            spawn_night_with(shared, Some(file.clone()), DAWN, unplaced, |_, on, _| {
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
