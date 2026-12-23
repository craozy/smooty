# Smooty, etapa 2 (paneles): plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Que cada isla se transforme en su panel con el resorte del prototipo. Los paneles son Dashboard, Música, Centro de control, OSD de volumen, Notificaciones (con sus avisos) y Apagar, y muestran datos reales. El núcleo da el uso del sistema, la red, el brillo, la luz cálida y el clima; Quickshell da el audio, Mpris, Bluetooth y las notificaciones. Los atajos abren los paneles con `IpcHandler`.

**Architecture:**
- **La barra.** En cada monitor pasa a ser una superficie de pantalla completa con máscara de entrada. Otra superficie, invisible, reserva el alto de la barra.
- **Los paneles.** Encima de las islas, `PanelHost` crea un `PanelItem` por isla de origen. Cada `PanelItem` anima `x, y, ancho, alto, radio, opacidad` con seis `Spring`, como `place()` y `tick()`.
- **El estado global.** Qué panel está abierto y en qué monitor lo guarda el singleton `Panels`.
- **El núcleo.**
  - Suma fuentes que solo corren mientras alguien las mira (`watch`/`unwatch`).
  - Suma comandos para red, brillo, luz cálida y clima, que se atienden en hilos trabajadores (como `spawn_palettes`).
  - Todo va por subprocesos (`nmcli`, `ddcutil`, `busctl`, `curl`, `wlsunset`/`hyprsunset`, `nvidia-smi`) y por lecturas de `/proc` y `/sys` con funciones puras probadas.

**Tech Stack:** Rust (edition 2024; `serde`, `serde_json`, `image`; `tempfile` en tests), Quickshell + QML (Qt 6; servicios `Mpris`, `Pipewire`, `Bluetooth`, `Notifications`, `IpcHandler`, `IdleInhibitor`), Node 22 (`node:test`).

**Spec:** `docs/superpowers/specs/2026-12-23-smooty-design.md`.
- **Referencia de valores, textos y comportamiento:** `docs/prototipo/smooty.html`. Lo que importa: `DF`, `open`, `place`, `tick`, `close`, el CSS de `.panel` a `.empty`, `dash`, `music`, `ctl`, `osd`, `notes`, `toast`, `note`, `power`, `beat`, `vol`, `push`, `ACT` y el arrastre de `.note`.
- **Plan y bitácora de la etapa 1:** `docs/superpowers/plans/2026-12-23-smooty-etapa-1.md` y `.superpowers/sdd/2026-12-23-smooty-etapa-1/progress.md`.

## Global Constraints

- **Idioma y textos.** La interfaz está en español rioplatense, con los textos copiados del prototipo. Se sacan los textos de demo ("valores de ejemplo", "En la demo solo funciona Bloquear").
- **Valores.** Valores, tiempos, radios, fórmulas y claves salen del prototipo, sin reinventarlos. Equivalencias:
  - `1rem` del CSS = `Config.em`;
  - `--rk` = `Config.c.redondez / 100`;
  - `--df/--ef` = curva `fast` y `--ds/--es` = curva `sp` de `easeCurve`;
  - las transiciones de color de `.2s` son `ColorAnimation { duration: 200 }`.
- **Código ajeno.** No se copia ni se adapta código de Serpantinum ni de `serpantinum-core`.
- **Licencia y archivos.** Licencia MIT. Smooty escribe solo dentro de `~/.config/smooty/`: `config.json`, `avisos.json` y `cava.conf`. No toca la configuración del compositor (eso es la etapa 4).
- **Movimiento reducido.** Con `calma: 'si'` todo salta al valor final, y la onda y el visualizador quedan quietos.
- **Solo mientras se ven.** La onda, el visualizador, `cava` y las lecturas del sistema solo corren mientras se ven. El clima se consulta **solo** si hay una ciudad escrita.
- **Rust.** Estable ≥ 1.88, sin `unsafe`, sin dependencias nuevas: los programas externos se llaman como subprocesos.
- **Programas que faltan.** Si falta uno, esa parte se oculta o avisa una vez con `error`. Nunca se cae el núcleo ni la shell.
- **El núcleo no se traba.** Un pedido que tarda (subprocesos, red, imágenes) nunca bloquea el hilo de entrada de `serve`. Va a un hilo trabajador propio con un canal, de a uno y en orden, como `spawn_palettes`.
- **Rulings de la etapa 1 que siguen vigentes:**
  - el crate es lib+bin, y los módulos se declaran en `src/lib.rs`;
  - el `watch` de los adaptadores recibe `emit: &mut dyn FnMut(State) -> bool`;
  - `qmldir` sin línea `module`, e imports QML por ruta relativa (R4);
  - los singletons nuevos van en `shell/core/` y se listan en su `qmldir`;
  - un singleton no puede importar módulos de Quickshell que no tengan stub en `shell/tests/stubs`.
- **Arranque de la shell.** `Core` manda lo que depende de la configuración recién cuando `Config.leido` es true. Las rutas con `~/` se expanden con `Config.home`.
- **Qt.** El contenedor tiene Qt 6.4: los archivos que cargan los tests no usan `QtQuick.Effects`. La shell real pide Qt ≥ 6.7.
- **Comandos de verificación:**
  - `cd core && cargo test && cargo clippy --all-targets -- -D warnings`
  - `node --test shell/tests/*.test.mjs`
  - `bash shell/tests/lint.sh`
  - `QT_QPA_PLATFORM=offscreen /usr/lib/qt6/bin/qmltestrunner -import shell -import shell/tests/stubs -input shell/tests/<archivo>.qml`

## Review Focus

1. **La superficie de pantalla completa se come los clics o difumina toda la pantalla.** Sin un panel de verdad abierto, solo la franja de la barra y los paneles de paso reciben el mouse. Con uno abierto, toda la pantalla lo recibe y un clic afuera lo cierra. → Tarea 10, `test_area_follows_the_open_panels`; Tarea 12, `full_mask_only_with_a_real_panel`; regla `ignorealpha` del README (Tarea 18).
2. **La isla de origen no está.** Pasa si no está en `mods`, si `fit()` la escondió, si se fue el reproductor o si la barra no tiene islas visibles. El panel sale de la isla de respaldo del prototipo y, si no hay ninguna, de un punto arriba al centro. Nunca tira una excepción. → Tarea 10, `source_falls_back_center_then_any_then_null` y `virtual_source_when_no_island`.
3. **Avisos raros.**

   | Caso | Qué tiene que pasar |
   |---|---|
   | Una app reemplaza o retira su aviso | se actualiza en su lugar, o se va |
   | Llega uno urgente con No molestar | se muestra si `crit` vale 1 |
   | Llegan cientos | la lista se corta en 50 |
   | `avisos.json` está roto | se arranca con la lista vacía |

   → Tarea 11, `update_replaces_in_place`, `should_toast_urgent_with_crit`, `add_caps_at_50` y `parse_garbage_is_empty`.
4. **Falta un programa opcional** (`nmcli`, `ddcutil`, `cava`, `wlsunset`/`hyprsunset`, `curl`, `nvidia-smi`): esa parte se oculta o avisa una vez. → Tarea 5, `snapshot_without_nmcli_is_unavailable`; Tarea 7, `command_without_tools_is_none`; Tarea 15, `cava_fallback_when_missing`; Tarea 18, `night_without_tools_reports_error`.
5. **El OSD aparece solo**: al arrancar, al cambiar de dispositivo de salida o al mover el volumen desde el Centro de control. Solo tiene que aparecer cuando cambia el volumen del mismo sink y no hay un panel abierto. → Tarea 16, `osd_step_*`.

---

## Decisiones de este plan

Lo que el diseño deja abierto o lo que la realidad obliga a cambiar:

- **Reserva aparte.** En layer-shell, una superficie anclada a los 4 bordes no puede reservar una zona exclusiva. Por eso:
  - `Bar` ocupa toda la pantalla, con `ExclusionMode.Ignore`;
  - una `Reserve` invisible y sin entrada reserva `alto + 2·separacion`.
- **Foco de teclado.** El diseño pide `OnDemand` solo cuando hay campos de texto. Acá vale `OnDemand` mientras haya cualquier panel en pantalla, y `None` si no hay ninguno.
  - Hace falta para que Esc cierre el panel y para poder responder desde el aviso.
  - `OnDemand` no le saca el foco a la ventana hasta que se hace clic en el panel.
- **Clic afuera.** Mientras hay un panel de verdad abierto, la máscara cubre la pantalla entera de **todos** los monitores.
  - El clic afuera cierra el panel y no llega a la ventana de abajo: en Wayland no se puede dejar pasar.
- **Red por `nmcli`**, no por D-Bus: así no hacen falta crates nuevos. `nmcli monitor` avisa los cambios.
- **Brillo de notebook.** Se lee de `/sys/class/backlight` y se escribe con `busctl` a logind (`SetBrightness`), que no pide permisos. Si eso falla, se escribe directo el archivo de sysfs.
- **Claves de config nuevas**, con los nombres y valores de `R` del prototipo: `city: ''`, `tapas: 1`, `dnd: 0`, `tn: '5'`, `hist: 1`, `crit: 1`, `night: 0`, `warm: 60`. Hasta la etapa 4 se editan a mano en `config.json`.
- **Música.** Mpris no tiene "me gusta", así que el quinto botón de `.ctl` pasa a ser **Repetir** (`repeat`/`repeat_one`).
- **Avisos.**
  - El historial guarda hasta 50; el 6 del prototipo es de demo.
  - Un clic sin arrastre corre la acción por defecto del aviso y lo descarta.
- **Isla `lang`** (idioma del teclado). Necesita eventos de teclado de los 4 compositores, así que queda para la etapa 4 y sigue sin archivo.
- **Botón Ajustes (`tune`) del Centro de control:** oculto hasta la etapa 4.
- **Nombres para IPC.** Las claves de `DF` (`dash`, `music`, `ctl`, `notes`, `pow`, `osd`, `toast`), más el alias `energia` → `pow`.

## Orden y paralelismo

| Ola | Tareas | Paralelo |
|---|---|---|
| A | 1, 2 | **sí, las 2**: declaran todo lo que comparten las demás |
| B | 3, 4, 5, 6, 7, 8, 9, 10, 11 | **sí, las 9**: cada una toca solo sus archivos |
| C | 12, 13, 14, 15, 16, 17 | **sí, las 6**: usan lo de las Tareas 9, 10 y 11 |
| D | 18 | no |

Igual que en la etapa 1 (R1, R6), cada tarea corre en su worktree.

La ola A deja declarado todo lo compartido:
- los módulos de Rust y las variantes del protocolo;
- el despacho de `serve` y sus hilos trabajadores;
- las claves de config y los singletons;
- los mapas `MO`, `OPEN` y `DF`;
- los archivos stub.

Así las olas B y C no comparten archivos. Si una tarea necesita tocar uno ajeno, lo dice como concern.

## Estructura de archivos

```
core/src/lib.rs                      + pub mod sys;
core/src/proto.rs                    + Ap, eventos Sys/Network/Brightness/Night/Weather, comandos nuevos
core/src/serve.rs                    + despacho y trabajadores de red, luz cálida y clima
core/src/sys/{mod.rs,cmd.rs,feeds.rs,stats.rs,net.rs,brightness.rs,night.rs,weather.rs}
core/tests/fixtures/weather/{geo.json,forecast.json}
shell/core/{config.js,core.js,Core.qml,Theme.qml,qmldir}     (ampliados)
shell/core/{Panels.qml,Notifs.qml,Ctl.qml}                   singletons nuevos
shell/widgets/{widgets.js,Ease.qml,Label.qml,Card.qml,Btn.qml,Tile.qml,Slider.qml,Seg.qml,IconCircle.qml,
               Field.qml,ListItem.qml,Gauge.qml,Calendar.qml,Blob.qml,Cover.qml,Viz.qml,Empty.qml,Head.qml,Opt.qml}
shell/panels/{panels.js,morph.js,PanelHost.qml,PanelItem.qml,Shadow.qml,Ipc.qml}
shell/panels/{Dash.qml,dash.js,MusicPanel.qml,Wave.qml,music.js,Control.qml,Osd.qml,VolumeWatch.qml,ctl.js,
              Notes.qml,Toast.qml,NoteCard.qml,notifs.js,NotifServer.qml,PowerPanel.qml}
shell/bar/{Bar.qml,Island.qml,bar.js,Reserve.qml,Rec.qml,Sys.qml,Weather.qml,Power.qml,Status.qml,Bell.qml,Music.qml,islands.js}
shell/shell.qml                      + NotifServer, Ipc, VolumeWatch (fuera del Variants)
shell/tests/...                      tests nuevos por tarea; stubs: FileView con registro por ruta
```

---

### Task 1: Andamiaje del núcleo (ola A)

**Files:**
- Modify: `core/src/lib.rs`, `core/src/proto.rs`, `core/src/serve.rs`
- Create: `core/src/sys/{mod.rs,cmd.rs,feeds.rs,stats.rs,net.rs,brightness.rs,night.rs,weather.rs}`

**Interfaces:**
- Produces (`proto.rs`):
  - `#[derive(Serialize, Clone, Debug, PartialEq)] pub struct Ap { pub ssid: String, pub signal: u8, pub secure: bool, pub active: bool }`
  - Eventos nuevos:
    - `Sys { cpu: u8, gpu: Option<u8>, ram: u8, temp: Option<i32> }`
    - `Network { available: bool, wifi: bool, kind: String, ssid: String, signal: u8, networks: Vec<Ap> }`, con `kind` igual a `"wifi"`, `"ethernet"` o `"none"`
    - `Brightness { available: bool, percent: u8 }`
    - `Night { on: bool, tool: String }`
    - `Weather { city: String, temp: i32, max: i32, icon: String, desc: String }`, donde `city` es el texto pedido, tal cual
  - Comandos nuevos: `Watch { source: String }`, `Unwatch { source: String }`, `SetBrightness { percent: u8 }`, `WifiRadio { on: bool }`, `WifiConnect { ssid: String, password: Option<String> }`, `WifiDisconnect`, `Night { on: bool, warm: u8 }` y `Weather { city: String }`.
- Produces (`sys/mod.rs`):
  - `pub type Emit = Arc<dyn Fn(Event) + Send + Sync>;`
  - `pub type Source = fn(&AtomicBool, &dyn Fn(Event));`
  - `pub fn source(name: &str) -> Option<Source>`: `"sys"` → `stats::run`, `"net"` → `net::run`, `"brightness"` → `brightness::run`.
- Produces (`sys/cmd.rs`, **completo**):
  - `pub fn run(prog: impl AsRef<OsStr>, args: &[&str], timeout: Duration) -> io::Result<String>`. Devuelve stdout si sale con 0. Si no, `io::Error::other` con stderr. Si se pasa del tiempo, lo mata y devuelve `ErrorKind::TimedOut`.
  - `pub fn which(prog: &str, path: Option<&str>) -> Option<PathBuf>`
  - `pub fn installed(prog: &str) -> bool`: `which` con el `PATH` del proceso.
- Produces (**stubs** que llenan las Tareas 3 a 8; compilan sin warnings y devuelven un valor neutro):
  - `feeds::Feeds::{new(Emit) -> Feeds, with_lookup(Emit, fn(&str) -> Option<Source>) -> Feeds, set(&mut self, &str, bool), stop_all(&mut self)}`
  - `stats::run`, `net::run` y `brightness::run`, con la firma de `Source`.
  - `net::{snapshot() -> Event, radio(bool) -> Result<(), String>, connect(&str, Option<&str>) -> Result<(), String>, disconnect() -> Result<(), String>}`
  - `brightness::setter(Emit) -> Sender<u8>`
  - `night::Night::{new() -> Night, apply(&mut self, Option<Kind>, bool, u8, &dyn Fn(&str) -> Option<PathBuf>) -> Result<Event, String>}`
  - `weather::{fetch(&str) -> Result<Event, String>, Cache::{new() -> Cache, get(&mut self, &str, Instant, &dyn Fn(&str) -> Result<Event, String>) -> Result<Event, String>}}`

- [ ] **Step 1: Tests que fallan.**
  - En `proto.rs`:
    - `new_commands_parse`: cada JSON de ejemplo se deserializa a su variante. Los ejemplos son `{"cmd":"watch","source":"sys"}`, `{"cmd":"wifi_disconnect"}`, `{"cmd":"wifi_connect","ssid":"Casa"}` (con `password == None`), `{"cmd":"night","on":true,"warm":60}` y `{"cmd":"weather","city":"Tucumán"}`.
    - `sys_event_serializes_null_gpu`: da `{"ev":"sys","cpu":18,"gpu":null,"ram":41,"temp":52}`.
  - En `cmd.rs`:
    - `run_returns_stdout`: `run("sh", &["-c","echo hola"], 1s) == "hola\n"`.
    - `run_reports_stderr`: `sh -c 'echo malo >&2; exit 3'` da un `Err` que contiene `"malo"`.
    - `run_times_out`: `sleep 5` con 200 ms da `TimedOut` en menos de 1 s.
    - `which_finds_only_executables`: en un `tempdir` con `a` (755) y `b` (644), `which("a", Some(dir))` encuentra a `a`. `which("b", …)` y `which("a", None)` dan `None`.
- [ ] **Step 2:** `cd core && cargo test`. Esperado: FAIL (no compila).
- [ ] **Step 3: Implementar.**
  - **`cmd.rs`:** stdout y stderr se leen en hilos para no trabar las tuberías. La espera es con `try_wait` cada 20 ms.
  - **El despacho en `serve.rs`.** Los pedidos lentos van a trabajadores, con el mismo patrón que `spawn_palettes`: un hilo con su canal, que atiende de a uno y en orden.
    - `spawn_net`: recibe `NetAction::{Radio(bool), Connect(String, Option<String>), Disconnect}`. Corre la acción de `net`. Si sale `Err(msg)`, emite `Error { msg }`; si sale bien, emite `net::snapshot()`.
    - `spawn_night`: dueño de `Night`. Recibe `(on, warm)`. Llama a `apply(kind, on, warm, &|p| cmd::which(p, path.as_deref()))`, donde `path` es el `PATH` de `shared.env`, y emite el evento o el error.
    - `spawn_weather`: dueño de `weather::Cache`. Recibe la ciudad, llama a `get(&city, Instant::now(), &weather::fetch)` y emite el evento o el error.
    - En el hilo de entrada quedan:
      - `feeds = Feeds::new(emit.clone())`, con `Watch`/`Unwatch` → `feeds.set(&source, true/false)`;
      - `bright = brightness::setter(emit.clone())`, con `SetBrightness` → `bright.send(percent)` (si falla, se ignora).
  - **Al cerrarse la entrada:**
    1. `feeds.stop_all()`;
    2. se sueltan todos los `Sender`;
    3. se hace `join` del trabajador de paletas (ya existe) y del de luz cálida, para que su `Drop` mate el proceso;
    4. los de red y clima no se esperan, porque `nmcli … connect` puede tardar 30 s. Lo que emitan después lo descarta `closed`.
- [ ] **Step 4:** `cd core && cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: todo pasa, sin warnings.
- [ ] **Step 5: Commit:** `git commit -m "Andamiaje del núcleo para la etapa 2" -- core`

### Task 2: Andamiaje de la shell (ola A)

**Files:**
- Modify: `shell/core/{config.js,core.js,Core.qml,Theme.qml,qmldir}`, `shell/bar/bar.js`, `shell/tests/{config.test.mjs,core.test.mjs,bar.test.mjs}`, `shell/tests/stubs/Quickshell/Io/{Stub.qml,FileView.qml}`
- Create: `shell/core/{Panels.qml,Notifs.qml,Ctl.qml}`, `shell/panels/panels.js`, `shell/bar/{Sys.qml,Weather.qml,Power.qml}` (stubs: `Island { shown: false }`), `shell/tests/{panels.test.mjs,tst_panels_state.qml}`

**Interfaces:**
- Produces (`config.js`):
  - En `DEF`: `city: ''`, `tapas: 1`, `dnd: 0`, `tn: '5'`, `hist: 1`, `crit: 1`, `night: 0`, `warm: 60`.
  - En `ENUMS`: `tn: ['3','5','10']`, y `[0, 1]` para `tapas`, `dnd`, `hist`, `crit` y `night`.
  - En `RANGES`: `warm: [0, 100]`.
  - En `STRINGS`: `city`.
- Produces (`core.js`):
  - `initial()` suma:
    - `sys: null`
    - `net: {available:false, wifi:false, kind:'none', ssid:'', signal:0, networks:[]}`
    - `brightness: {available:false, percent:0}`
    - `night: {on:false, tool:''}`
    - `weather: null`
  - `reduce` atiende `sys`, `network` (→ `net`), `brightness`, `night` y `weather`. Guarda el evento sin `ev`.
  - `watchStep(counts, source, delta) -> {counts, cmd}`. `cmd` es `{cmd:'watch'|'unwatch', source}` al pasar de 0 a 1 o de 1 a 0, y `null` en los demás casos. La cuenta nunca baja de 0.
  - `watchCommands(counts) -> [...]`: un `watch` por cada fuente con cuenta > 0.
  - `nightRequest(c) -> {cmd:'night', on: c.night === 1, warm: c.warm}`
  - `weatherRequest(c) -> {cmd:'weather', city} | null`: `null` si `city` está vacía.
  - `focusedOutput(outputs) -> string`
  - `startCommands(c, fondosDir, th, home)`: lo de antes, más `nightRequest(c)` si `c.night === 1`.
- Produces (`Core.qml`):
  - `property var sys`, `net`, `brightness`, `night` y `weather`, que se asignan solo si cambian.
  - `function watch(source)` y `unwatch(source)`, con conteo.
  - En `onStarted`, primero `watchCommands` (no dependen de `config.json`). Después, si `Config.leido`, lo de siempre.
  - `setBrightness(p)` manda `set_brightness` y pone `brightness.percent = p` enseguida.
  - `wifiRadio(on)`, `wifiConnect(ssid, password)`, `wifiDisconnect()` y `refreshWeather()`.
  - `readonly property string _noche`: `Config.leido ? JSON.stringify(K.nightRequest(Config.c)) : ""`. Se manda cuando cambia y no está vacío, igual que `_paleta`.
- Produces (`Theme.qml`):
  - `property color panel`: `surface` con alfa `max(opacidad, 78)/100`.
  - `readonly property string family`: `c.letra` si está instalada; si no, `"Nunito"`.
- Produces (`Ctl.qml`, singleton, completo):
  - `property real rec: 0`: el `Date.now()` del comienzo; 0 = no graba.
  - `property bool awake: false`
  - `function toggleRec()`
- Produces (`panels.js`):
  - `DF`: clave → `{s, w, a, file, tr?}`.

    | Clave | `s` | `w` | `a` | `file` | `tr` |
    |---|---|---|---|---|---|
    | `dash` | `#p-clock` | 44 | `c` | `Dash.qml` | |
    | `osd` | `#p-clock` | 20 | `c` | `Osd.qml` | 1400 |
    | `music` | `#mus` | 25 | `r` | `MusicPanel.qml` | |
    | `ctl` | `#p-ctl` | 27 | `r` | `Control.qml` | |
    | `notes` | `#p-bell` | 26 | `r` | `Notes.qml` | |
    | `toast` | `#p-bell` | 25 | `r` | `Toast.qml` | 5000 |
    | `pow` | `#p-pow` | 19 | `r` | `PowerPanel.qml` | |

  - `ALIAS = {energia: 'pow'}`
  - `resolve(name) -> string`: la clave, o `''` si no existe.
  - `duration(name, c) -> ms`: `osd` 1400, `toast` `Number(c.tn)·1000`, el resto 0.
- Produces (`Panels.qml`, singleton, completo):
  - `property var shown: ({name:'', screen:''})`, que siempre se asigna entero.
  - `readonly property string current: shown.name`
  - `signal flashed(string name, string screen)`
  - `toggle(name, screen)`:
    - si el nombre es de paso, hace `flash`;
    - si es el mismo nombre en el mismo monitor, hace `close()`;
    - si no, asigna `shown = {name, screen}`;
    - si el nombre no existe, `console.warn` y nada más.
  - `close()`
  - `flash(name)`: emite `flashed(name, focusedScreen())`.
  - `focusedScreen()`: `K.focusedOutput(Core.outputs)`.
  - Un `screen` vacío lo atiende el monitor principal.
- Produces (`Notifs.qml`, stub con la API final; lo completa la Tarea 11):
  - `property var list: []`, `readonly property int count`, `readonly property bool dnd: Config.c.dnd === 1`.
  - Funciones vacías: `push(n, live)`, `update(key, fields)`, `dismiss(key)`, `clear()`, `reply(key, text)`, `invoke(key)` y `setDnd(on)`.
- Produces (`bar.js`):
  - `MO.sys[1] = 'Sys.qml'`, `MO.wea[1] = 'Weather.qml'` y `MO.pow[1] = 'Power.qml'`.
  - `OPEN = {clock:'dash', sys:'dash', mus:'music', ctl:'ctl', bell:'notes', pow:'pow'}`.
- Stubs de tests:
  - `Stub.archivos`: ruta → `FileView`. Todos se registran ahí.
  - `Stub.archivo` sigue siendo solo el `FileView` cuya ruta termina en `config.json`, y `Stub.respaldo`, el `.roto`. Así un `FileView` de `avisos.json` no pisa a los de `config.json`.

- [ ] **Step 1: Tests que fallan.**
  - `config.test.mjs`:
    - `sanitize_stage_two_keys`: `sanitize({tn:'7', dnd:2, warm:300, city:5})` da `tn '5'`, `dnd 0`, `warm 100` y `city ''`.
    - Los valores por defecto de las 8 claves nuevas.
  - `core.test.mjs`:
    - `reduce_new_events`: `reduce(initial(), {ev:'network', wifi:true, …}).net.wifi === true`, y lo mismo con `sys`, `brightness`, `night` y `weather`.
    - `watch_step_counts`: dos +1 dan un solo `watch`; dos −1, un solo `unwatch`; un −1 de más da `null` y la cuenta queda en 0.
    - `watch_commands_only_positive`: `{sys:1, net:0}` da solo el `watch` de `sys`.
    - `start_commands_resend_night`: con `night: 1`, incluye `{cmd:'night', on:true, warm:60}`; con `night: 0`, no.
    - `focused_output` y `weather_request_only_with_city`.
  - `panels.test.mjs`:
    - `df_matches_prototype`: se lee `const DF={…}` del prototipo y se le sacan las claves `f`. Cada clave nuestra tiene los mismos `s`, `w`, `a` y `tr`. `run` y `clip` quedan afuera.
    - `resolve_alias_and_unknown`
    - `duration_uses_tn`: `tn '10'` → 10000.
  - `bar.test.mjs`:
    - Cambiar `module_files_exist_and_stage_two_islands_have_none` por `module_files_exist_and_only_lang_has_none`.
    - `open_matches_prototype_data_open`: para cada clave de `OPEN`, el elemento del prototipo con el selector de `MO` tiene `data-open` igual al valor.
  - `tst_panels_state.qml`:
    - `toggle` abre y un segundo `toggle` cierra;
    - `toggle('energia', 'DP-1')` deja `current === 'pow'`;
    - `toggle('nada')` no cambia nada;
    - `toggle('osd', '')` emite `flashed` (con `SignalSpy`) y no cambia `current`.
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL.
- [ ] **Step 3: Implementar** según las Interfaces.
- [ ] **Step 4: Verificar.**
  - `node --test shell/tests/*.test.mjs`: todo pasa.
  - `bash shell/tests/lint.sh`: sale con 0.
  - `qmltestrunner` sobre `tst_panels_state.qml` y sobre los `tst_*.qml` de la etapa 1 (`tst_singletons`, `tst_config_leido`, `tst_config_roto`, `tst_core_arranque`, `tst_bar`): todo pasa.
- [ ] **Step 5: Commit:** `git commit -m "Andamiaje de la shell para la etapa 2" -- shell`

---

### Task 3: Fuentes vigiladas (ola B)

**Files:** `core/src/sys/feeds.rs`, `core/tests/serve.rs`

**Interfaces:**
- Consumes: `Emit` y `Source` (Tarea 1).
- Produces: `Feeds`, como lo declaró la Tarea 1.
  - `set(name, true)`: si la fuente no estaba corriendo, arranca un hilo con ella.
  - `set(name, false)`: levanta el `stop` de la fuente y la saca de la lista.
  - Una fuente desconocida emite `Error { msg: "no conozco la fuente <name>" }`.
  - `Drop` llama a `stop_all`.

- [ ] **Step 1: Tests que fallan.**
  - En `feeds.rs`, con `with_lookup` y una fuente de prueba. La fuente emite `Error{msg:"tic"}` cada 20 ms hasta `stop`, y cuenta sus arranques en un `static AtomicUsize`.
    - `set_starts_once`: dos `set("x", true)` dan 1 arranque, y llegan eventos en menos de 1 s.
    - `unset_stops`: 100 ms después de `set("x", false)`, no llega nada en 300 ms.
    - `unknown_source_reports`
    - `drop_stops_all`
  - En `tests/serve.rs`:
    - `watch_unknown_source_reports_error`: `{"cmd":"watch","source":"nada"}` da un `error` que contiene `"nada"`.
- [ ] **Step 2:** `cargo test feeds`. Esperado: FAIL.
- [ ] **Step 3: Implementar.** Una `Arc<AtomicBool>` por fuente. El hilo recibe `&*emit`.
- [ ] **Step 4:** `cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Fuentes que corren solo mientras se miran" -- core`

### Task 4: Uso del sistema (ola B)

**Files:** `core/src/sys/stats.rs`

**Interfaces:**
- Produces:
  - `pub struct CpuTimes { pub idle: u64, pub total: u64 }`
  - `pub fn cpu_times(stat: &str) -> Option<CpuTimes>`
  - `pub fn cpu_percent(prev: CpuTimes, now: CpuTimes) -> u8`
  - `pub fn ram_percent(meminfo: &str) -> Option<u8>`
  - `pub struct Sensor { pub chip: String, pub label: String, pub millideg: i64 }`
  - `pub fn pick_temp(s: &[Sensor]) -> Option<i32>`
  - `pub fn nvidia_util(out: &str) -> Option<u8>`
  - `pub fn amd_busy(text: &str) -> Option<u8>`
  - `pub fn sample(prev: &mut Option<CpuTimes>) -> Event`
  - `pub fn run(stop: &AtomicBool, emit: &dyn Fn(Event))`

- [ ] **Step 1: Tests que fallan.**
  - `cpu_times_first_line`: `"cpu  4705 356 584 3699 23 23 0 0 0 0\ncpu0 …"` da `idle 3722` (idle + iowait) y `total 9390` (los 8 primeros campos).
  - `cpu_percent_half`: de `{3722, 9390}` a `{3822, 9590}` da 50. Si el delta es 0, da 0.
  - `ram_from_available`: `MemTotal: 16000000 kB` con `MemAvailable: 9440000 kB` da 41.
  - `temp_prefers_cpu_package`:
    - `[acpitz "" 40000, k10temp "Tctl" 52125, nvme "Composite" 38000]` → 52;
    - `[coretemp "Core 0" 58000, coretemp "Package id 0" 61000]` → 61;
    - `[]` → `None`.
  - `gpu_parsers`: `nvidia_util("34\n10\n") == Some(34)`, `nvidia_util("[N/A]") == None` y `amd_busy("12\n") == Some(12)`.
  - `sample_reads_this_machine`: en el contenedor, dos `sample` seguidos dan un `Sys` con `cpu <= 100` y `ram <= 100`.
- [ ] **Step 2:** `cargo test stats`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
  - **Temperatura.** Se lee de `/sys/class/hwmon/hwmon*/{name,temp*_label,temp*_input}`.
    - Prioridad de chip: `k10temp`, `zenpower`, `coretemp`, `cpu_thermal`, `acpitz`.
    - Dentro de un chip, la etiqueta `Package id 0`, `Tctl` o `Tdie`; si no hay, la primera.
    - En grados redondeados.
  - **GPU.**
    1. `nvidia-smi --query-gpu=utilization.gpu --format=csv,noheader,nounits` (solo si `cmd::installed`, con 2 s de límite);
    2. si no, `/sys/class/drm/card*/device/gpu_busy_percent`;
    3. si no, `None`.
  - **`run`.** La primera lectura sale a los 500 ms y después cada 2 s. Mira `stop` cada 250 ms y emite solo si cambió.
- [ ] **Step 4:** `cargo test stats && cargo clippy --all-targets -- -D warnings`. Esperado: 6 passed.
- [ ] **Step 5: Commit:** `git commit -m "CPU, GPU, RAM y temperatura" -- core/src/sys/stats.rs`

### Task 5: Red con `nmcli` (ola B)

**Files:** `core/src/sys/net.rs`

**Interfaces:**
- Produces:
  - `pub fn split_terse(line: &str) -> Vec<String>`: corta en `:` y respeta `\:` y `\\`.
  - `pub fn parse_aps(out: &str) -> Vec<Ap>`
  - `pub fn parse_kind(devices: &str) -> &'static str`
  - `pub fn build(radio: &str, devices: &str, aps: &str) -> Event`
  - `pub fn snapshot_with(run: &dyn Fn(&[&str]) -> io::Result<String>) -> Event` y `snapshot()`
  - `run`, `radio`, `connect` y `disconnect`, con las firmas de la Tarea 1.

Pedidos a `nmcli -t`:

| Para | Argumentos |
|---|---|
| radio | `-f WIFI general` |
| dispositivos | `-f TYPE,STATE,CONNECTION device` |
| redes | `-f ACTIVE,SSID,SIGNAL,SECURITY device wifi list --rescan no` |
| cambios | `monitor` |
| prender o apagar | `radio wifi on\|off` |
| conectar | `device wifi connect <ssid> [password <pw>]` (30 s) |
| desconectar | `-f NAME,TYPE connection show --active`, y con la primera de tipo `802-11-wireless`, `connection down id <NAME>` |

- [ ] **Step 1: Tests que fallan.**
  - `split_terse_escapes`: `r"yes:Casa\:5G:72:WPA2"` da `["yes","Casa:5G","72","WPA2"]`.
  - `aps_dedupe_and_order`: con `Café` repetido (40 y 55), un SSID vacío y `Casa` activa con 72, da `[Casa(active, 72, secure), Café(55, abierta)]`. Una seguridad vacía o `--` cuenta como abierta.
  - `kind_from_devices`:
    - `"wifi:connected:Casa\nethernet:unavailable:\nloopback:connected (externally):lo"` → `"wifi"`;
    - con `ethernet:connected:Cable` → `"ethernet"`;
    - sin nada conectado → `"none"`.
  - `build_wifi`: `ssid` y `signal` salen de la red activa, y `wifi == (radio == "enabled")`.
  - `snapshot_without_nmcli_is_unavailable`: con un `run` que siempre devuelve `Err(NotFound)`, el evento trae `available == false`, `kind == "none"` y la lista vacía.
- [ ] **Step 2:** `cargo test net`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
  - **`run`:**
    1. Emite `snapshot()`.
    2. Arranca `nmcli monitor`. Un hilo pasa sus líneas a un canal.
    3. Lee el canal con `recv_timeout(250 ms)`. Si llegan líneas, espera a que pasen 300 ms sin más y emite si cambió.
    4. Al levantarse `stop`, mata el proceso hijo.
    5. Si no está `nmcli`, emite una vez el snapshot no disponible y espera a `stop`.
  - **Errores** en español: "no se pudo conectar a <ssid>: <stderr>".
- [ ] **Step 4:** `cargo test net && cargo clippy --all-targets -- -D warnings`. Esperado: 5 passed.
- [ ] **Step 5: Commit:** `git commit -m "Red con nmcli" -- core/src/sys/net.rs`

### Task 6: Brillo (ola B)

**Files:** `core/src/sys/brightness.rs`

**Interfaces:**
- Produces:
  - `pub enum Backend { Backlight { dir: PathBuf }, Ddc { displays: Vec<u32> }, None }`
  - `pub fn percent(cur: u64, max: u64) -> u8` y `pub fn raw(percent: u8, max: u64) -> u64` (las dos redondean)
  - `pub fn parse_ddc_detect(out: &str) -> Vec<u32>` y `pub fn parse_getvcp(out: &str) -> Option<(u64, u64)>`
  - `pub fn detect(class_dir: &Path) -> Backend`
  - `pub fn read(b: &Backend) -> Event`
  - `pub fn write(b: &Backend, percent: u8) -> Result<(), String>`
  - `pub fn setter_with(emit: Emit, write: impl Fn(u8) -> Result<Event, String> + Send + 'static) -> Sender<u8>` y `setter(emit)`
  - `run`, con la firma de `Source`.

- [ ] **Step 1: Tests que fallan.**
  - `percent_and_raw`: `percent(480, 960) == 50`, `raw(50, 960) == 480`, `raw(1, 960) == 10` y `raw(0, 960) == 0`.
  - `ddc_parsers`:
    - `parse_getvcp("VCP 10 C 50 100") == Some((50, 100))`;
    - `parse_ddc_detect("Display 1\n   I2C bus: /dev/i2c-4\nInvalid display\nDisplay 2\n") == [1, 2]`.
  - `detect_prefers_firmware`: un `tempdir` con `intel_backlight` (`type` raw) y `acpi_video0` (`type` firmware) elige `acpi_video0`. Una carpeta vacía da `None` si no hay `ddcutil` (así es en el contenedor).
  - `read_backlight`: `brightness 480` con `max_brightness 960` da `Brightness{available:true, percent:50}`.
  - `setter_coalesces_to_last_value`: con un `write` que tarda 100 ms y anota cada valor, mandar del 1 al 20 seguidos da como mucho 3 escrituras. La última es 20, y el último evento trae `percent 20`.
- [ ] **Step 2:** `cargo test brightness`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
  - **`detect`, en orden:**
    1. `/sys/class/backlight`, con preferencia por `type` `firmware` > `platform` > `raw`;
    2. si no hay, `ddcutil detect --terse` (si está instalado);
    3. si no, `None`.
  - **Escribir en backlight:** `busctl call org.freedesktop.login1 /org/freedesktop/login1/session/auto org.freedesktop.login1.Session SetBrightness ssu backlight <nombre> <raw>`. Si falla, se escribe en `brightness`.
  - **DDC:** `ddcutil --display N getvcp 10 --brief` para leer y `setvcp 10 <raw(percent, max)>` en cada monitor para escribir, con 5 s de límite.
  - **`run`:** emite `read()` al empezar. Con backlight vuelve a leer cada 2 s. Con DDC no, porque es lento.
  - **`setter_with`:** un hilo que vacía el canal y aplica solo el último valor.
- [ ] **Step 4:** `cargo test brightness && cargo clippy --all-targets -- -D warnings`. Esperado: 5 passed.
- [ ] **Step 5: Commit:** `git commit -m "Brillo por backlight o ddcutil" -- core/src/sys/brightness.rs`

### Task 7: Luz cálida (ola B)

**Files:** `core/src/sys/night.rs`

**Interfaces:**
- Produces:
  - `pub fn kelvin(warm: u8) -> u32`: `6500 − 35·min(warm, 100)`.
  - `pub fn command(kind: Option<Kind>, which: &dyn Fn(&str) -> Option<PathBuf>, warm: u8) -> Option<Vec<String>>`
  - `Night::{new, apply}`. Su `Drop` mata el proceso hijo.

- [ ] **Step 1: Tests que fallan.**
  - `kelvin_scale`: 0 → 6500, 60 → 4400, 100 → 3000 y 200 → 3000.
  - `hyprsunset_on_hyprland`: con los dos instalados, `Some(Hyprland)` y warm 60 dan `[<ruta>/hyprsunset, "-t", "4400"]`.
  - `wlsunset_elsewhere`:
    - `Some(Niri)` da `[<ruta>/wlsunset, "-t","4400","-T","4401","-S","06:00","-s","18:00"]`;
    - `Some(Hyprland)` sin hyprsunset también usa wlsunset.
  - `command_without_tools_is_none`
  - `apply_starts_and_stops`: con un `which` que apunta a un script `#!/bin/sh\nsleep 30` en un `tempdir`:
    - `apply(on)` da `Night{on:true, tool:"wlsunset"}` y el hijo sigue vivo;
    - `apply(off)` da `Night{on:false, …}` y el hijo ya terminó.
  - `apply_reports_early_exit`: con un script que sale con 1 da un `Err` que nombra la herramienta.
- [ ] **Step 2:** `cargo test night`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
  - **Prender:** mata al hijo anterior y arranca uno nuevo. Así un cambio de `warm` reinicia el programa.
  - **Arranque fallido:** a los 300 ms mira con `try_wait`. Si el hijo ya salió, `Err("<tool> terminó enseguida: <stderr>")`.
  - **Sin herramienta:** `Err("no está instalado wlsunset ni hyprsunset")`.
  - Las opciones de wlsunset quedan "a verificar en la PC de la persona".
- [ ] **Step 4:** `cargo test night && cargo clippy --all-targets -- -D warnings`. Esperado: 6 passed.
- [ ] **Step 5: Commit:** `git commit -m "Luz cálida con wlsunset o hyprsunset" -- core/src/sys/night.rs`

### Task 8: Clima (ola B)

**Files:** `core/src/sys/weather.rs`, `core/tests/fixtures/weather/{geo.json,forecast.json}`

**Interfaces:**
- Produces:
  - `pub fn encode(s: &str) -> String`: porcentaje sobre UTF-8; solo quedan sin codificar `A-Za-z0-9-_.~`.
  - `pub fn geo_url(city: &str) -> String` y `pub fn forecast_url(lat: f64, lon: f64) -> String`
  - `pub fn parse_geo(v: &Value) -> Option<(f64, f64)>`
  - `pub fn wmo(code: u32, day: bool) -> (&'static str, &'static str)`
  - `pub fn parse_forecast(v: &Value, city: &str) -> Option<Event>`
  - `fetch` y `Cache` (Tarea 1), con `pub const TTL: Duration` de 15 min.
- URLs (las dos con `curl -fsS --max-time 10`):
  - `https://geocoding-api.open-meteo.com/v1/search?name=<enc>&count=1&language=es&format=json`
  - `https://api.open-meteo.com/v1/forecast?latitude=<lat>&longitude=<lon>&current=temperature_2m,weather_code,is_day&daily=temperature_2m_max&timezone=auto&forecast_days=1`

- [ ] **Step 1: Tests que fallan.**
  - `encode_utf8`: `encode("San Miguel de Tucumán") == "San%20Miguel%20de%20Tucum%C3%A1n"`.
  - `parse_geo_fixture`: `geo.json`, con el formato real `results[0].latitude/longitude`, da `(-26.82, -65.22)`. Sin resultados, `None`.
  - `parse_forecast_fixture`: `{"current":{"temperature_2m":25.6,"weather_code":2,"is_day":1},"daily":{"temperature_2m_max":[31.2]}}` da `Weather{city:"Tucumán", temp:26, max:31, icon:"partly_cloudy_day", desc:"Algo nublado"}`.
  - `wmo_table`:

    | Código | Ícono | Texto |
    |---|---|---|
    | 0 | `clear_day` / `clear_night` | Despejado |
    | 1–2 | `partly_cloudy_day` / `partly_cloudy_night` | Algo nublado |
    | 3 | `cloud` | Nublado |
    | 45, 48 | `foggy` | Niebla |
    | 51–57 | `rainy` | Llovizna |
    | 61–67 | `rainy` | Lluvia |
    | 71–77, 85–86 | `weather_snowy` | Nieve |
    | 80–82 | `rainy` | Chaparrones |
    | 95–99 | `thunderstorm` | Tormenta |
    | cualquier otro | `cloud` | Nublado |

  - `cache_ttl`: con un `fetch` de prueba que cuenta llamadas, dos `get` dentro del TTL lo llaman una vez, y con `now + TTL + 1 s` lo llaman de nuevo. Un `Err` no se guarda. La clave es la ciudad en minúsculas y sin espacios en los bordes.
- [ ] **Step 2:** `cargo test weather`. Esperado: FAIL.
- [ ] **Step 3: Implementar.** Errores:
  - "no encontré la ciudad <city>";
  - "no está instalado curl", si `run` da `NotFound`;
  - "no se pudo consultar el clima: <e>".
- [ ] **Step 4:** `cargo test weather && cargo clippy --all-targets -- -D warnings`. Esperado: 5 passed.
- [ ] **Step 5: Commit:** `git commit -m "Clima de Open-Meteo" -- core/src/sys/weather.rs core/tests/fixtures/weather`

### Task 9: Kit de piezas (ola B)

**Files:**
- Create: `shell/widgets/{widgets.js,Ease.qml,Label.qml,Card.qml,Btn.qml,Tile.qml,Slider.qml,Seg.qml,IconCircle.qml,Field.qml,ListItem.qml,Gauge.qml,Calendar.qml,Blob.qml,Cover.qml,Viz.qml,Empty.qml,Head.qml,Opt.qml}`
- Test: `shell/tests/{widgets.test.mjs,tst_widgets.qml}`

**Interfaces:**
- Consumes: `Config`, `Theme`, `Motion`, `spring.js`, `shapes.js`, `bar/Icon.qml`, `bar/TagShape.qml` y `B.sample`.
- Produces (`widgets.js`):
  - `sliderParts(p, W, rem) -> {fill, rest, handle}`:
    - `fill = max(0, p·(W−.3rem)/100 − .35rem)`
    - `rest = max(0, (100−p)·(W−.3rem)/100 − .35rem)`
    - `handle = p·(W−.3rem)/100`
  - `iconLow(p) -> p < 12`
  - `gaugeSweep(v) -> grados` (`null` → 0)
  - `calendar(date) -> [{n, kind: 'o'|'h'|''}]`: la grilla de `dash()`, empezando el lunes.
  - `oklch(l, c, h) -> '#rrggbb'`: la misma fórmula que `color::hex`.
  - `coverSpec(seed) -> {h, a, b}`, como `cov()`:
    - para cada letra, `hash = (hash·31 + código) >>> 0`;
    - `i = hash % 8` y `h = hash % 360`;
    - `a = (i·3+1) % 8` y `b = (i+3) % 8`.
- Produces (componentes; medidas en `em`, con `rk = redondez/100`):

  | Componente | Propiedades | Cómo se ve |
  |---|---|---|
  | `Ease` | `kind` (`fast`/`sp`), `goal`, `value` | El `Ease` de `Island.qml`, generalizado. |
  | `Label` | `size` (em, 1), `weight` (500), `dim`, `tabular` | Letra `Theme.family`. |
  | `Card` | `pad` (1), `gap` (.5), `color` (s1); el contenido por defecto va en una `Column` | Radio 1.4·rk. |
  | `Btn` | `icon`, `text`, `kind` (`''`/`p`/`t`), `square`, `on`, `signal clicked` | Abajo. |
  | `Tile` | `icon`, `text`, `checked`, `signal clicked` | Abajo. |
  | `Slider` | `value` 0–100, `icon`, `thin`, `signal moved(real value)` | Abajo. |
  | `Seg` | `options: [[valor, texto]]`, `current`, `signal picked(var value)` | Como `.seg`. |
  | `IconCircle` | `icon`, `source` (imagen opcional) | Círculo de 2.6, pric/onpric. |
  | `Field` | `icon`, `placeholder`, `h` (3.4), `property alias text`, `signal accepted(string text)` | Radio 1.7·min(1,rk), s2. Con foco, borde interior de 2 px en pri. Letra 1.1, peso 600. |
  | `ListItem` | `icon`, `text`, `trailing`, `selected`, `signal clicked` | Como `.it`. |
  | `Gauge` | `value` (o `null`), `unit`, `label` | Abajo. |
  | `Calendar` | `date` | Abajo. |
  | `Blob` | `n`, `color` | `TagShape` con `a = b = SH[n % 8]`. |
  | `Cover` | `url`, `seed` | Abajo. |
  | `Viz` | `values: real[]` | Como `.viz`: alto 3.2, 3 px entre barras, barras pri con radio arriba de 3 px y `scaleY = max(.04, v)` desde abajo. |
  | `Empty` | `text` | Relleno 2 1, centrado, dim. |
  | `Head` | `title`; lo de la derecha como contenido | `h2` 1.15, peso 700, que ocupa todo el ancho libre. |
  | `Opt` | `label`, `valueText`; el control abajo como contenido | Como `.opt`: fila .94 peso 600 con el valor en dim; separación .45. |

  - **`Btn`** (`.btn`):
    - alto 2.75, relleno 0 1.1, radio 1.4·min(1,rk);
    - al apretar, radio .6·rk y escala .95 (fast);
    - fondo s2, y s3 con el puntero encima;
    - `p`: pri/onpri; `t`: pric/onpric; `on` se ve como `p`.
  - **`Tile`** (`.tile`):
    - alto mínimo 4.6, relleno .75 .85 (1.2 a la izquierda), radio 2.3·min(1,rk);
    - `checked`: pri/onpri y radio 1.1·rk (sp);
    - al apretar, escala .94 y radio .8·rk (fast);
    - letra .9, peso 650.
  - **`Slider`** (`.sl`):
    - alto 2.9 (1.5 si es `thin`);
    - relleno pri y resto s3, con radio 1·rk (.7 si es `thin`) y .25 del lado de la manija;
    - manija de .3 de ancho, que sobresale .2 arriba y abajo; al apretar, escala .6 × 1.08;
    - ícono a .8 en onpri; con `iconLow`, en `on` y a 1.6;
    - el clic y el arrastre emiten `moved`.
  - **`Gauge`** (`.gau`): en una caja de 100,
    - círculo de radio 40 con trazo 11 en s3;
    - arco pri con punta redonda que empieza en −90°;
    - texto 22 peso 750 con `v+unit` (o `–`) y `label` dim de .86.
  - **`Calendar`** (`.cal`):
    - encabezado `L M M J V S D` en dim, celdas de 2 de alto;
    - días `o` con opacidad .35;
    - día `h` con un `Blob` n 0 de 2.3 en pri detrás y el número en onpri, peso 800.
  - **`Cover`** (`.cover`): cuadrada, radio 1.6·rk.
    - Con `url`, una `Image`.
    - Sin `url`, la tapa de `cov()`: fondo `oklch(.42,.13,h)`, forma `a` en `oklch(.72,.15,h+40)` (trasladada 8 14, escala 1.15) y forma `b` en `oklch(.93,.07,h+80)` (34 40, escala .5).

- [ ] **Step 1: Tests de Node que fallan** (`widgets.test.mjs`):
  - `slider_parts`: `sliderParts(50, 400, 16)` da `{fill: 192, rest: 192, handle: 197.6}` (con tolerancia 1e-9). Con `p = 0`, `fill 0` y `rest 389.6`.
  - `calendar_december_2026`: `calendar(new Date(2026, 11, 23))` tiene 35 celdas:
    - `[0]` es `{n:30, kind:'o'}`;
    - `[1]` es `{n:1, kind:''}`;
    - `[23]` es `{n:23, kind:'h'}`;
    - `[34]` es `{n:3, kind:'o'}`.
  - `oklch_red`: `oklch(0.627955, 0.257683, 29.2339) === '#ff0000'`.
  - `cover_spec_is_stable`: la misma semilla da lo mismo, `h` cae en [0, 360), y `a` y `b` siguen la fórmula.
  - `gauge_sweep`: 52 → 187.2 y `null` → 0.
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL.
- [ ] **Step 3: Implementar.** Ningún componente importa Quickshell ni `QtQuick.Effects`.
- [ ] **Step 4: Tests de QML** (`tst_widgets.qml`):
  - `test_slider_click_and_drag`: un clic al 75 % del ancho emite `moved` ≈ 75 (±2); arrastrar hasta el borde da 100.
  - `test_tile_checked_color`: con `checked`, el fondo va hacia `Theme.pri`.
  - `test_btn_click`
  - `test_field_accepts_on_enter`: escribir `hola` y Enter emite `accepted("hola")`.
  - `test_seg_picks`
  - `test_gauge_text`: `value 52, unit "°"` muestra `52°`; con `null` muestra `–`.
  - `test_calendar_today`: hay 35 celdas, más las 7 del encabezado.
- [ ] **Step 5:** `qmltestrunner … -input shell/tests/tst_widgets.qml` y `bash shell/tests/lint.sh`. Esperado: todo pasa.
- [ ] **Step 6: Commit:** `git commit -m "Kit de piezas del prototipo" -- shell/widgets shell/tests`

### Task 10: El panel que nace de la isla (ola B)

**Files:**
- Create: `shell/panels/{morph.js,PanelHost.qml,PanelItem.qml,Shadow.qml}`
- Test: `shell/tests/{morph.test.mjs,tst_panel_host.qml,fixtures/Contenido.qml}`

**Interfaces:**
- Consumes: `Panels`, `P.DF`, `P.duration`, `Spring`, `Config`, `Theme.panel` y `Motion` (Tarea 2).
- Produces (`morph.js`), con `geo = {W, H, em, gap, bar, redondez, abajo, desprende}` y `src = {x, y, w, h}`:
  - `source(name, islands) -> entrada | null`. `islands` es `[{sel, zone, …}]`, ya visibles y en orden. Devuelve:
    1. la isla de `DF[name].s`;
    2. si no está, la primera de la zona 2 (para `notes` y `toast`) o de la zona 1 (para el resto);
    3. si no, la primera;
    4. si no hay ninguna, `null`.
  - `anchor(name, zone) -> 'l'|'c'|'r'`: `'lcr'[zone]` o, si no, `DF[name].a`.
  - `virtualSource(geo) -> src`: `{x: W/2, y: abajo ? H−gap−bar : gap, w: 0, h: bar}`.
  - `maxHeight(geo) = H − 2·gap − off`, con `off = desprende ? bar + gap : 0`.
  - `target(name, a, src, geo, contentH) -> {x, y, w, h, r, o}`:
    - `w = min(DF.w·em, W − 2·gap)`
    - `h = min(contentH, maxHeight)`
    - `x = clamp(a=='c' ? (W−w)/2 : a=='l' ? src.x : src.x+src.w−w, gap, max(gap, W−w−gap))`
    - `y = abajo ? src.y+src.h−off : src.y+off`
    - `r = min(1.9·em·redondez/100, h/2)`
    - `o = 1`
  - `rest(src, geo) -> {x: src.x, y: abajo ? src.y+src.h : src.y, w: src.w, h: src.h, r: src.h/2·min(1, redondez/100), o: 0}`
  - `frame(s, ctx) -> {x, y, w, h, radius, inOpacity, inScale, inLeft, ghostOpacity, ghostLeft}`, con `ctx = {a, on, old, abajo, desprende, targetW, inW, ghostW}`. Es `tick()` sin el DOM:
    - `w = max(8, s.w)` y `h = max(8, s.h)`;
    - `q = clamp((clamp(s.o) − .2)/.7)`, que es `inOpacity`;
    - `inScale = .92 + .08·q`;
    - `y = abajo ? s.y − h : s.y`;
    - `radius = clamp(s.r, 0, min(w, h)/2)`;
    - `ghostOpacity = desprende && !old ? 0 : clamp(1 − o/.4)`;
    - `inLeft` y `ghostLeft` como en `tick()`.
  - `done(f, t, moving) -> bool`: `!moving || (o < .02 && |f.w−t.w| < 2 && |f.h−t.h| < 2 && |f.x−t.x| < 2)`.
- Produces (`PanelHost.qml`, un `FocusScope` que no importa Quickshell):
  - `property var bar`, que tiene `islands() -> [{sel, zone, island}]`;
  - `property string screenName` y `property bool primary`;
  - `property var resolveFile: name => Qt.resolvedUrl(P.DF[name].file)`;
  - `readonly property bool busy`: hay al menos un `PanelItem`;
  - `readonly property Item area`: el rectángulo que une todos los `PanelItem`, para la máscara;
  - `readonly property var instances`;
  - `function relayout()`;
  - `Keys.onEscapePressed: Panels.close()`.
- Produces (`PanelItem.qml`):
  - `name`, `entry`, `on`, `old`, `transient`;
  - 6 `Spring`: `x`, `y`, `w`, `h`, `r` (`sp`) y `o` (`fx`);
  - el contenido en un `Flickable` con relleno de 1.1;
  - el fantasma de la isla: `ShaderEffectSource { sourceItem: island.face; hideSource: c.abrir === 'transforma' }`;
  - `retarget(name)`, `shut()`, `rearm()` y `signal finished`.
- **Contrato del contenido** (Tareas 13 a 17):
  - la raíz es un `Column` con `spacing: .9 * Config.em`;
  - el host le fija `width = targetW − 2.2·em` y lee su `implicitHeight`;
  - si tiene `property var panel`, el host le asigna un objeto con `close()`, `name` y `transient`.
- **Contrato de la isla** (lo implementa la Tarea 12): `island.face` es el `Item` con el contenido, e `island.morphed` es un bool que asigna el host.

- [ ] **Step 1: Tests de Node que fallan** (`morph.test.mjs`). Con `G = {W:1920, H:1080, em:16, gap:8, bar:40, redondez:100, abajo:false, desprende:false}` y `S = {x:1500, y:8, w:120, h:40}`:
  - `target_right_panel_from_status_island`: `target('ctl','r',S,G,300)` da `{x:1188, y:8, w:432, h:300, r:30.4, o:1}`.
  - `target_center_and_left`: `dash` con `c` da `x 608, w 704`; `music` con `l` y `src.x 8` da `x 8`.
  - `target_clamps_to_screen`: con `W 400` da `w 384, x 8`.
  - `target_desprende_drops_below_the_bar`: `y 56` y `maxHeight 1016`. Con 5000 de contenido y sin `desprende`, `h 1064`.
  - `target_bottom_bar`: con `abajo` y `src.y 1032`, `y 1072`.
  - `rest_is_the_island_pill`: `{x:1500, y:8, w:120, h:40, r:20, o:0}`; con `redondez 50`, `r 10`.
  - `frame_fades_content_after_twenty_percent`:
    - con `o .2`: `inOpacity 0`, `inScale .92` y `ghostOpacity .5`;
    - con `o .55`: `inOpacity .5`;
    - con `o .4`: `ghostOpacity 0`;
    - con `desprende` y sin `old`: `ghostOpacity 0`.
  - `frame_offsets_and_bottom`:
    - `r` abierto: `inLeft = w − targetW`; cerrándose: `w − inW`;
    - `c` cerrándose: `(w − inW)/2`;
    - `abajo`: `y = s.y − h`;
    - `w 3` da 8; `r 50` con 20 × 30 da 10.
  - `source_falls_back_center_then_any_then_null`:
    - `source('music', [{sel:'#tags',zone:0},{sel:'#p-clock',zone:1},{sel:'#p-bell',zone:2}])` → `#p-clock`;
    - `source('toast', [{'#tags',0},{'#p-clock',1},{'#p-ctl',2}])` → `#p-ctl`;
    - `source('notes', [{'#tags',0}])` → `#tags`;
    - `source('dash', [])` → `null`.
  - `virtual_source_when_no_island`: `{x:960, y:8, w:0, h:40}`; con `abajo`, `y 1032`.
  - `done_when_settled_or_nearly_gone`
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL.
- [ ] **Step 3: Implementar `morph.js`, `PanelItem.qml` y `PanelHost.qml`.**
  - **Un `PanelItem` por isla de origen.** La clave es `sel`, o `'@'` si sale de `virtualSource`.
  - **Abrir** (como `open` del prototipo):
    - Si esa isla ya tiene un `PanelItem`, se reusa con `retarget(name)`:
      - el contenido actual pasa a ser el fantasma, con `old = true`;
      - el resorte `o` salta a 0;
      - `on` vuelve a true;
      - si el panel nuevo no es de paso, deja de serlo.
    - Si no tiene, se crea uno con los resortes en `rest`. Se pone `island.morphed = true` y se apunta a `target`.
    - Si había otro panel de verdad abierto, recibe `shut()`.
  - **Dos `Loader` que se turnan**, uno para el contenido actual y otro para el viejo. El viejo se descarta cuando su opacidad llega a 0.
  - **Cuando cambia `Panels.shown`:**
    - si `name` no está vacío y el panel es de este monitor (o `screen === ''` y es el principal), se abre;
    - si no, se cierra el actual.
  - **Con `Panels.flashed(name, screen)`**, si es de este monitor y `Panels.current === ''`: se hace `rearm()` del panel de paso con ese nombre, o se lo abre.
  - **Cerrar** (`shut`):
    - `on = false`;
    - si había `old`, se suelta el contenido viejo y el fantasma vuelve a ser la isla;
    - los destinos pasan a `rest` de la isla actual;
    - un `FrameAnimation` evalúa `done`. Al cumplirse, emite `finished`, y el host lo destruye y pone `island.morphed = false`.
  - **Paneles de paso:** un `Timer` con `P.duration(name, Config.c)`. Se pausa con el puntero encima (`HoverHandler`) y al salir vuelve a contar desde cero. `rearm()` lo reinicia.
  - **Fondo:** un `Rectangle` con `Theme.panel` y `clip: true`.
  - **Sombra:** en `Shadow.qml` (`MultiEffect`, `shadowVerticalOffset 1.2·em`, `shadowBlur 1`, `shadowColor "#66000000"`). Se carga con un `Loader`, para que los tests en Qt 6.4 sigan andando.
  - **Fantasma:** en `ghostLeft`, arriba (o abajo si `abajo`). Tiene el tamaño de la isla, y el `face` queda en el `x/y` que tiene dentro de ella.
  - **Recalcular destinos:** con `relayout()` y cuando cambia el `implicitHeight` del contenido.
- [ ] **Step 4: Test de QML** (`tst_panel_host.qml`). Preparación:
  - un `bar` de mentira con dos islas (`Item` con `face` y `morphed`): `#p-clock` en la zona 1 y `#p-ctl` en la 2;
  - `screenName "DP-1"` y `primary true`;
  - `resolveFile` apunta a `fixtures/Contenido.qml`, un `Column` con un rectángulo de 200 de alto y `property var panel`.

  Tests:
  - `test_open_grows_from_the_island_and_marks_it`: `Panels.toggle('ctl','DP-1')` hace que el ancho del panel llegue a `27·Config.em`, con `morphed` y `busy` en true.
  - `test_close_returns_and_frees_the_island`: `Panels.close()` deja `instances.length` en 0 antes de 3 s, y `morphed` vuelve a false.
  - `test_same_island_retargets`: `toggle('dash')` y después `toggle('music')` (que cae en el reloj) dan una sola instancia, con `name 'music'` y `old`.
  - `test_transient_closes_itself_and_pauses_on_hover`: `flash('osd')` abre. Con el mouse encima sigue abierto a los 2 s; al sacarlo, se cierra antes de 3 s.
  - `test_flash_ignored_while_a_panel_is_open`
  - `test_other_screen_ignores`: `toggle('ctl','HDMI-A-1')` no crea nada.
  - `test_area_follows_the_open_panels`: el ancho de `area` es > 0 con un panel y 0 sin ninguno.
  - `test_escape_closes`
- [ ] **Step 5:** `qmltestrunner … -input shell/tests/tst_panel_host.qml`, `node --test shell/tests/*.test.mjs` y `bash shell/tests/lint.sh`. Esperado: todo pasa.
- [ ] **Step 6: Commit:** `git commit -m "Paneles que nacen de su isla" -- shell/panels shell/tests`

### Task 11: Avisos: almacén y servidor (ola B)

**Files:** `shell/core/Notifs.qml` (reemplaza al stub), `shell/panels/{notifs.js,NotifServer.qml}`, `shell/tests/{notifs.test.mjs,tst_notifs.qml}`

**Interfaces:**
- Consumes: la API de `Notifs` (Tarea 2), `Panels.flash`, `Panels.current`, `Config.c.{dnd,crit,hist}` y `Config.dir`.
- Produces (`notifs.js`):
  - `MAX = 50`
  - `make(n, now, seq) -> nota`. Una nota es `{key, app, icon, image, title, body, time, urgent, reply, transient}`, con `key = String(n.id) + ':' + seq`.
  - `add(list, nota) -> list`: la nota va primera y la lista se corta en `MAX`.
  - `update(list, key, fields) -> list`: cambia la nota en el mismo lugar.
  - `remove(list, key) -> list`
  - `ago(now, time)`:

    | Tiempo | Texto |
    |---|---|
    | menos de 60 s | `ahora` |
    | menos de 60 min | `hace N min` |
    | menos de 24 h | `hace N h` |
    | más | `hace N d` |

  - `shouldToast(dnd, crit, urgent, panelOpen) = !panelOpen && (!dnd || (urgent && crit))`
  - `serialize(list)`: sin las de paso, con `reply: false` y como mucho `MAX`.
  - `parse(text) -> list`: descarta lo que no tenga `key`, `title` y `time`. Si el JSON es inválido, `[]`.
- Produces (`Notifs.qml`): lo de la Tarea 2, con un mapa `key → Notification` viva.
  - `push`: agrega la nota y, si `shouldToast(…, Panels.current !== '')`, llama a `Panels.flash('toast')`.
  - `reply`: `live.sendInlineReply(text)` y saca la nota.
  - `invoke`: corre la acción `default` (o la primera) y saca la nota.
  - `dismiss`: llama a `live.dismiss()` si existe.
  - **Historial** en `Config.dir + '/avisos.json'`, con `FileView`. Igual que `Config`, no guarda nada antes de haber intentado leer.
    - Se carga al arrancar si `hist === 1`.
    - Se guarda con una demora de 500 ms.
    - Con `hist === 0` se escribe `[]`.
- Produces (`NotifServer.qml`): un `NotificationServer` con `keepOnReload: false`, y con `bodySupported`, `imageSupported`, `actionsSupported` e `inlineReplySupported` en true.
  - `onNotification`: `n.tracked = true` y `Notifs.push(…, n)`, con `urgent` si es `NotificationUrgency.Critical`.
  - Con `summaryChanged` o `bodyChanged`, `Notifs.update`.
  - Con `closed(reason)` y `reason !== Dismissed`, saca la nota sin volver a llamar a `dismiss`.

- [ ] **Step 1: Tests de Node que fallan** (`notifs.test.mjs`):
  - `add_caps_at_50`
  - `update_replaces_in_place`: la posición queda igual y cambian `title` y `body`.
  - `ago_steps`: 30 s → `ahora`, 2 min → `hace 2 min`, 90 min → `hace 1 h` y 49 h → `hace 2 d`.
  - `should_toast_urgent_with_crit`: `(1,1,true,false)` → true, `(1,0,true,false)` → false, `(0,1,false,true)` → false y `(0,1,false,false)` → true.
  - `serialize_skips_transient_and_reply`
  - `parse_garbage_is_empty`: `parse('{')` y `parse('[{"x":1}]')` dan `[]`.
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4: Test de QML** (`tst_notifs.qml`, con stubs):
  - dos `push` dejan `count 2`, y `list[0]` es la última;
  - `dismiss` y `clear` funcionan;
  - con `hist 1`, a los 600 ms `Stub.archivos[<dir>/avisos.json].disco` contiene el título;
  - `setDnd(true)` deja `Config.c.dnd === 1`.
- [ ] **Step 5:** `qmltestrunner … -input shell/tests/tst_notifs.qml` y `bash shell/tests/lint.sh`. Esperado: todo pasa.
- [ ] **Step 6: Commit:** `git commit -m "Almacén y servidor de avisos" -- shell/core/Notifs.qml shell/panels shell/tests`

---

### Task 12: La superficie de la barra (ola C, necesita 9 y 10)

**Files:** `shell/bar/{Bar.qml,Island.qml,bar.js,Reserve.qml,Rec.qml}`, `shell/tests/{bar.test.mjs,tst_bar.qml}`

**Interfaces:**
- Consumes: `PanelHost` (Tarea 10), `Panels`, `Ctl`, `B.OPEN` (Tarea 2) y `widgets/Ease.qml` (Tarea 9).
- Produces:
  - `Island.face` e `Island.morphed`. Con `morphed` y `abrir === 'transforma'`, el fondo de la isla queda con opacidad 0.
  - `Bar.islands()`: `[{sel, zone, island}]` de las islas cargadas y a la vista, ordenadas por zona y por `mods`. Mientras se graba, incluye `#rec` en la zona 1.
  - `B.zoneIndex(mods, key) -> 0|1|2|-1` y `B.fullMask(current) -> current !== ''`.
  - `Rec.qml`: una isla con fondo `Theme.err`, texto `#2b0805`, el ícono `stop_circle` y el `mmss` de lo que lleva grabando (con un Timer de 1 s mientras se ve). El clic llama a `Ctl.toggleRec()`.

- [ ] **Step 1: Tests que fallan.**
  - `bar.test.mjs`: `zone_index` y `full_mask_only_with_a_real_panel`.
  - `tst_bar.qml`:
    - `test_island_hides_its_background_when_morphed`: 0 con `transforma`, 1 con `desprende`.
    - `test_rec_shows_elapsed_and_stops`: con `Ctl.rec = Date.now() − 65000` muestra `1:05`, y un clic deja `Ctl.rec === 0`.
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
  - **`Reserve.qml`:** una `PanelWindow` anclada al borde de la barra, a la izquierda y a la derecha.
    - `implicitHeight` y `exclusiveZone` valen `round(alto + 2·sep)`;
    - transparente, con `mask: Region {}` y `namespace "smooty-reserva"`.
  - **`Bar.qml`:**
    - anclada a los 4 bordes, con `exclusionMode: ExclusionMode.Ignore` y una `Reserve { screen: bar.screen }` adentro;
    - `fila.y = abajo ? height − sep − alto : sep`;
    - encima de `fila`, `PanelHost { bar: bar; screenName: bar.screen.name; primary: Quickshell.screens[0] === bar.screen }`;
    - debajo de todo, un `MouseArea` de pantalla completa, habilitado cuando `B.fullMask(Panels.current)`, que en `onPressed` llama a `Panels.close()`;
    - `mask: Region { item: B.fullMask(Panels.current) ? todo : fila; Region { item: host.area } }`;
    - `WlrLayershell.keyboardFocus: host.busy ? OnDemand : None`;
    - al cargar cada isla, su `activated` llama a `Panels.toggle(B.OPEN[clave], bar.screen.name)` si la clave está en `OPEN`;
    - `onLayChanged` y los cambios de tamaño llaman a `host.relayout()`;
    - `Rec` va en la zona central, después del reloj, mientras `Ctl.rec`; nunca se esconde;
    - `IdleInhibitor { window: bar; enabled: Ctl.awake }`.
  - **`Island.qml`:** su `Ease` de adentro se reemplaza por `../widgets/Ease.qml` con `kind: "fast"`.
- [ ] **Step 4:** `node --test shell/tests/*.test.mjs`, `bash shell/tests/lint.sh` y `qmltestrunner … -input shell/tests/tst_bar.qml`. Esperado: todo pasa.
- [ ] **Step 5: Commit:** `git commit -m "La barra como superficie de los paneles" -- shell/bar shell/tests`

### Task 13: Islas nuevas y Apagar (ola C, necesita 9 y 11)

**Files:** `shell/bar/{Status.qml,Bell.qml,Sys.qml,Weather.qml,Power.qml,islands.js}`, `shell/panels/PowerPanel.qml`, `shell/tests/{islands.test.mjs,tst_power.qml}`

**Interfaces:**
- Consumes: `Core.{net,sys,weather,watch,unwatch,refreshWeather}`, `Notifs.{count,dnd}`, `Config.c.city` y el kit (Tarea 9).
- Produces (`islands.js`):
  - `netIcon(net)`: `''` si `!available`, `'lan'` si `kind === 'ethernet'`, `'wifi'` si `kind === 'wifi'`, y `'wifi_off'` en el resto de los casos.
  - `badge(n)`: `''` si es 0; si no, `String(n)`.
  - `bellIcon(dnd)`: `notifications_paused` o `notifications`.
  - `sysParts(sys)`: `[['memory', 'cpu %'], ['developer_board', 'gpu %']]`, sin la segunda si `gpu` es `null`.
  - `weatherShown(c, w)`: `c.city !== '' && w && w.city === c.city`.
- Produces (`PowerPanel.qml`): un `Head` "Apagar" y 4 `ListItem`. Cada fila llama a `Quickshell.execDetached` y después a `panel.close()`.

  | Ícono | Fila | Comando |
  |---|---|---|
  | `lock` | Bloquear | `["loginctl","lock-session"]` |
  | `bedtime` | Suspender | `["systemctl","suspend"]` |
  | `restart_alt` | Reiniciar | `["systemctl","reboot"]` |
  | `power_settings_new` | Apagar | `["systemctl","poweroff"]` |

- [ ] **Step 1: Tests que fallan.**
  - `islands.test.mjs`: `net_icon`, `badge_text`, `sys_parts_without_gpu` y `weather_shown_needs_same_city`.
  - `tst_power.qml`: un clic en cada fila deja su comando de la tabla al final de `Quickshell.ejecutado` y llama a `panel.close()` (un `panel` de mentira que cuenta las llamadas).
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
  - **`Status`:** el ícono de wifi es `netIcon(Core.net)`, oculto si es `''`. Vigila `net` mientras se ve.
  - **`Bell`:** `bellIcon` y la insignia `.badge`: mínimo 1.25 em, radio 1, ter/onter, .8 peso 750, y oculta si está vacía.
  - **`Sys`:** un botón con `sysParts`. Se muestra solo si hay `Core.sys`. Vigila `sys` mientras se ve.
  - **`Weather`:** con `button: false`, el ícono del clima y `temp°`. Se muestra según `weatherShown`. Al aparecer llama a `refreshWeather()`, y mientras se ve, cada 30 min.
  - **`Power`:** el ícono `power_settings_new`.
- [ ] **Step 4:** `node --test shell/tests/*.test.mjs`, `qmltestrunner … -input shell/tests/tst_power.qml` y `bash shell/tests/lint.sh`. Esperado: todo pasa.
- [ ] **Step 5: Commit:** `git commit -m "Islas de sistema, clima y apagar, y panel Apagar" -- shell/bar shell/panels/PowerPanel.qml shell/tests`

### Task 14: Dashboard (ola C, necesita 9)

**Files:** `shell/panels/{Dash.qml,dash.js}`, `shell/tests/{dash.test.mjs,tst_dash.qml}`

**Interfaces:**
- Consumes: el kit, `Core.{sys,weather,watch,unwatch,refreshWeather}`, `Config.c`, `B.clock` y `weatherShown` de `islands.js`. Si la Tarea 13 todavía no está, se pone la misma condición inline y se avisa como concern.
- Produces (`dash.js`):
  - `dateLong(d)`: `"miércoles 23 de diciembre"`.
  - `monthTitle(d)`: `"Diciembre"`.
  - `weatherLine(w)`: `"Algo nublado, máxima 31°"`.
  - `gauges(sys)`: `[['CPU',cpu,'%'],['GPU',gpu,'%'],['RAM',ram,'%'],['Temp.',temp,'°']]`, con `null` donde no hay dato (o en todos, sin `sys`).

- [ ] **Step 1: Tests que fallan.**
  - `dash.test.mjs`: los cuatro de arriba, con `new Date(2026, 11, 23)`.
  - `tst_dash.qml`. Los eventos se inyectan con `Stub.proceso.stdout.read`, y se arranca con `Config.leido` en true, como en `tst_singletons`.
    - Al crearse manda `{"cmd":"watch","source":"sys"}`, y al destruirse, `unwatch`.
    - Sin `city` no hay tarjeta de clima.
    - Con `Config.set('city','Tucumán')` manda `{"cmd":"weather","city":"Tucumán"}`. Con el evento `weather` de esa ciudad, la tarjeta muestra `26°`.
    - Un `sys` con `cpu 18` muestra `18%` en el primer `Gauge`.
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL.
- [ ] **Step 3: Implementar `Dash.qml`** como `dash()`. Es una grilla de 2 columnas (1 : 1.15) con .7 de separación.
  - **Izquierda:**
    - Tarjeta del reloj: fondo pric, texto onpric, relleno 1.3 y separación .5.
      - La hora va en `.big`: 4.3 em, peso 800, interletra −.03 em, alto de línea .95 y números tabulares. El texto es `B.clock(now, {…c, segundos:'no'}).time` y se actualiza cada minuto.
      - Debajo, `dateLong` con peso 650.
    - Tarjeta del clima, solo con `weatherShown`: un `Blob` n 3 de 3.4 em en ter con el ícono en onter, `temp°` de 1.5 em peso 700 y `weatherLine` en dim .86.
  - **Derecha:** una tarjeta con `h2` `monthTitle` (margen de abajo .4) y el `Calendar`.
  - **Abajo, a todo el ancho:** una `Card` con los 4 `Gauge` en una grilla de 4 y .5 de separación.
  - Al abrirse llama a `refreshWeather()`.
- [ ] **Step 4:** `qmltestrunner … -input shell/tests/tst_dash.qml`, `node --test …` y `lint.sh`. Esperado: todo pasa.
- [ ] **Step 5: Commit:** `git commit -m "Dashboard" -- shell/panels/Dash.qml shell/panels/dash.js shell/tests`

### Task 15: Música (ola C, necesita 9)

**Files:** `shell/panels/{MusicPanel.qml,Wave.qml,music.js}`, `shell/bar/Music.qml`, `shell/tests/music.test.mjs`

**Interfaces:**
- Consumes: el kit (`Cover`, `Viz`, `Btn`, `Label`, `Empty`), `B.lvl`, `Spring`, `Config.c.tapas` y `Config.dir`.
- Produces (`music.js`):
  - `pickPlayer(players)`: el primero que está sonando; si ninguno suena, el primero; si no hay, `null`.
  - `mmss(s)`
  - `wavePath(w, pos, amp, t, k) -> {played, rest, hx}`: el `beat()` del prototipo, con todas las medidas multiplicadas por `k = em/16`.
    - `h = 16k` y `x = pos·(w−10k) + 5k`.
    - `played`: empieza con `M3k y` y sigue con `L q y`, con `q` desde `5k` hasta `x − 9k` cada `3k`. `y = h + 4k·amp·sin(q/(7k) − t/260)`, con `toFixed(2)`. Queda vacío si `x ≤ 14k`.
    - `rest`: `M(x+10k) h L(w−3k) h`. Queda vacío si `x ≥ w − 14k`.
    - `hx = x − 2.5k`.
  - `parseCava(line, n) -> real[] | null`: los valores separados por `;`, divididos por 1000 y recortados a [0, 1]. Si no son `n`, `null`.
  - `cavaConfig(n)`: un texto con `[general] bars = n, framerate = 60` y `[output] method = raw, raw_target = /dev/stdout, data_format = ascii, ascii_max_range = 1000`.
  - `loopIcon(state)`: `repeat_one` si repite la pista; si no, `repeat`.
  - `vizLevels(cava, t, playing, n)`: los niveles de `cava` si no es `null`; si no, `B.lvl(i, n, t, playing)`.

- [ ] **Step 1: Tests de Node que fallan.**
  - `pick_player`: prefiere el que suena; `[]` da `null`.
  - `mmss_214`: `"3:34"`.
  - `wave_path_prototype_values`: con `w 300, pos .31, amp 1, t 0, k 1`:
    - `played` empieza con `"M3 17.66"`;
    - `hx ≈ 92.4`;
    - `rest === "M104.9 16L297 16"`.

    Con `pos 0`, `played === ''`; con `pos 1`, `rest === ''`.
  - `parse_cava`: `parseCava("0;500;1000;", 3)` da `[0, .5, 1]`; con otra cantidad, `null`.
  - `cava_config_is_raw_ascii`
  - `cava_fallback_when_missing`: `vizLevels(null, …)` da los valores de `B.lvl`.
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
  - **`MusicPanel`** (como `music()`), de arriba abajo:
    - Fila con la tapa y el título:
      - `Cover` de 7.5 em, con `url` si `tapas === 1` y hay `trackArtUrl`, y si no, `seed` = `trackTitle`;
      - título `h2` de 1.4 em con alto de línea 1.15;
      - artista en dim, con margen de arriba .3.
    - `Viz` de 32 barras.
    - `Wave`, con la fila de tiempos en dim .86 tabular.
    - Los controles (`.ctl`), en columnas 2.9 | 3.6 | 1fr | 3.6 | 2.9 con .35 de separación:

      | Botón | Cómo es | Qué hace |
      |---|---|---|
      | `shuffle` | alto 2.9 | `on = player.shuffle`; oculto si no hay `shuffleSupported` |
      | `skip_previous` | `t`, alto 3.6 | `previous()` |
      | play/pausa | `p`, alto 3.6, ícono `pause` o `play_arrow`; radio 1.8 que pasa a `1·rk` mientras suena (sp) | `togglePlaying()` |
      | `skip_next` | `t`, alto 3.6 | `next()` |
      | Repetir | `loopIcon`, alto 2.9; `on` si no es `None` | rota None → Playlist → Track |

    - Sin reproductor: `Empty` "No hay nada sonando."
  - **Animación.** `amp` es un `Spring` `sp` con destino `isPlaying ? 1 : 0`. Un `FrameAnimation` corre mientras el panel se ve, (suena o `amp` se mueve) y no hay `Motion.still`.
  - **Posición.** Mientras suena, un Timer de 1 s llama a `player.positionChanged()`, y `pos = position/length`.
  - **Adelantar.** Arrastrar sobre `Wave` mueve `pos` en el momento. Al soltar, `player.position = pos·length` (si `canSeek`).
  - **`cava`:**
    - Al abrirse, se fija si está instalado con un `Process` `sh -c 'command -v cava'`.
    - Si está, escribe `Config.dir + '/cava.conf'` con `cavaConfig(32)`.
    - Corre `cava -p <archivo>` con `SplitParser`, solo mientras el panel se ve y suena.
    - Si no arranca o se corta, usa `B.lvl`.
  - **`bar/Music.qml`:** `player = M.pickPlayer(Mpris.players.values)`.
- [ ] **Step 4:** `node --test …` y `lint.sh`. Esperado: todo pasa.
- [ ] **Step 5: Commit:** `git commit -m "Panel de música" -- shell/panels shell/bar/Music.qml shell/tests`

### Task 16: Centro de control y OSD (ola C, necesita 9 y 10)

**Files:** `shell/panels/{Control.qml,Osd.qml,VolumeWatch.qml,ctl.js}`, `shell/tests/ctl.test.mjs`

**Interfaces:**
- Consumes:
  - el kit;
  - `Core.{net,brightness,night,watch,unwatch,wifiRadio,setBrightness}` y `Config.set('night', …)`;
  - `Notifs.{dnd,setDnd}` y `Ctl.{awake,rec,toggleRec}`;
  - `Panels.{current,flash}`;
  - `Pipewire` y `Bluetooth.defaultAdapter`.
- Produces (`ctl.js`):
  - `TILES`: `[['wifi','wifi','Wi-Fi'], ['bt','bluetooth','Bluetooth'], ['dnd','do_not_disturb_on','No molestar'], ['night','nightlight','Luz cálida'], ['awake','coffee','Sin suspender'], ['rec','radio_button_checked','Grabar']]`.
  - `pct(v)`: `v + ' %'`.
  - `osdStep(st, sinkId, ready, volume) -> {st, show}`:
    - con el primer valor listo, o con un `sinkId` nuevo, guarda el valor como base y no muestra nada;
    - si cambia el volumen del mismo sink, `show`;
    - si el volumen es el mismo, no muestra nada.

- [ ] **Step 1: Tests de Node que fallan.**
  - `tiles_match_prototype`: `TILES` es igual a los `tile(…)` de `ctl()` del prototipo, leídos con una regex.
  - `osd_step_ignores_first_value_and_sink_change`
  - `osd_step_shows_on_change`
  - `pct_text`
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
  - **`Control`** (como `ctl()`):
    - `Head` "Centro de control", con un `Btn` cuadrado `lock` que corre `loginctl lock-session` y cierra el panel. El botón `tune` falta hasta la etapa 4.
    - Grilla de 3 `Tile` con .5 de separación:

      | Tile | Prendido cuando | Al tocarlo |
      |---|---|---|
      | Wi-Fi | `Core.net.wifi` | `wifiRadio(!wifi)`; deshabilitado si `!available` |
      | Bluetooth | `adapter.enabled` | lo invierte; deshabilitado si no hay adaptador |
      | No molestar | `Notifs.dnd` | `setDnd` |
      | Luz cálida | `Core.night.on` | `Config.set('night', on ? 0 : 1)` |
      | Sin suspender | `Ctl.awake` | lo invierte |
      | Grabar | `Ctl.rec !== 0` | `toggleRec` |

    - Tres `Opt` con `Slider`:
      - "Volumen", `volume_up`: `sink.audio.volume·100`;
      - "Brillo del monitor", `brightness_6`: oculto si `!Core.brightness.available`; `moved` → `setBrightness`;
      - "Micrófono", `mic`: `Pipewire.defaultAudioSource`; oculto si no hay.
    - Vigila `net` y `brightness` mientras está abierto, con `PwObjectTracker` sobre el sink y la fuente.
  - **`Osd`** (como `osd()`): una fila con el `Slider` de volumen, que ocupa el ancho libre, y `pct` en negrita, de 2.6 em de ancho, alineado a la derecha. Cada `moved` llama a `Panels.flash('osd')` para que no se cierre.
  - **`VolumeWatch`:** sigue al sink por defecto con `PwObjectTracker`. En cada cambio de `volume` o de `muted` corre `osdStep`. Si da `show` y `Panels.current === ''`, llama a `Panels.flash('osd')`.
- [ ] **Step 4:** `node --test …` y `lint.sh`. Esperado: todo pasa.
- [ ] **Step 5: Commit:** `git commit -m "Centro de control y OSD de volumen" -- shell/panels shell/tests`

### Task 17: Notificaciones y avisos en pantalla (ola C, necesita 9 y 11)

**Files:** `shell/panels/{Notes.qml,Toast.qml,NoteCard.qml,notifs.js}`, `shell/tests/{notifs.test.mjs,tst_notes.qml}`

**Interfaces:**
- Consumes: `Notifs` y `notifs.js` (Tarea 11), el kit (`Head`, `Btn`, `Empty`, `IconCircle`, `Field`, `Label`) y `Spring`.
- Produces:
  - En `notifs.js`, con los px del prototipo:
    - `swipeOpacity(dx) = 1 − clamp(|dx|/260)`
    - `swipeDismiss(dx) = |dx| > 90`
  - `NoteCard { note; signal gone() }`

- [ ] **Step 1: Tests que fallan.**
  - `notifs.test.mjs`: `swipe_rules` (130 → opacidad .5; 91 → se descarta; 90 → no).
  - `tst_notes.qml`:
    - `Notes` vacío muestra "Estás al día. No hay avisos pendientes." y no tiene "Limpiar";
    - con 2 avisos muestra 2 `NoteCard`, y "Limpiar" deja `Notifs.count === 0`;
    - arrastrar una tarjeta 120 px la descarta;
    - arrastrarla 50 px la devuelve a `x 0`;
    - "Responder", escribir `hola` y Enter saca el aviso.
- [ ] **Step 2:** `node --test …`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
  - **`NoteCard`** (`.note`, `note()`):
    - Fondo s1, radio 1.3·rk, relleno .8 .9.
    - Grilla `2.6 | 1fr | auto` con separación .1 .75:
      - un `IconCircle` con la `image`, el `icon` o el símbolo `notifications`;
      - el título en negrita, `ago` en dim .86 (se recalcula cada 30 s) y el cuerpo en dim, cortado;
      - un `Btn` cuadrado `t` con `reply`, si el aviso admite respuesta.
    - **Arrastre horizontal:** `x = dx` y `opacity = swipeOpacity`. Al soltar:
      - si `swipeDismiss`, llama a `Notifs.dismiss` y emite `gone()`;
      - si no, un `Spring` `fast` la vuelve a 0.
    - **Clic sin arrastre:** `Notifs.invoke`.
    - **Responder:** la tarjeta pasa a mostrar un `IconCircle reply` y un `Field` de alto 2.75 y relleno 0 1, que ocupa dos columnas, con el texto de ejemplo "Escribí y Enter". `accepted` llama a `Notifs.reply` y emite `gone()`.
  - **`Notes`** (`notes()`):
    - `Head` "Notificaciones", con un `Btn` "Limpiar" si hay avisos;
    - la lista de `NoteCard` con .4 de separación;
    - debajo, "Deslizá un aviso hacia un costado para descartarlo." en dim .86;
    - sin avisos, un `Empty` con "Estás al día. No hay avisos pendientes.".
  - **`Toast`** (`toast()`): el `NoteCard` de `Notifs.list[0]`, con márgenes de −.4 em. Si la lista queda vacía o la tarjeta emite `gone`, llama a `panel.close()`.
- [ ] **Step 4:** `qmltestrunner … -input shell/tests/tst_notes.qml`, `node --test …` y `lint.sh`. Esperado: todo pasa.
- [ ] **Step 5: Commit:** `git commit -m "Panel de notificaciones y avisos en pantalla" -- shell/panels shell/tests`

---

### Task 18: Atajos, arranque, README y verificación (ola D)

**Files:** `shell/panels/Ipc.qml`, `shell/shell.qml`, `core/tests/serve.rs`, `README.md`

**Interfaces:**
- Produces: `IpcHandler { target: "panel"; function toggle(name: string): void; function close(): void }`.
  - `toggle` llama a `Panels.toggle(name, Panels.focusedScreen())`.
  - Ejemplo: `qs -c smooty ipc call panel toggle energia`.

- [ ] **Step 1: Tests de integración** en `core/tests/serve.rs`:
  - `watch_sys_emits_and_unwatch_stops`: con `watch sys` llega un `{"ev":"sys"}` antes de 5 s, con `cpu ≤ 100`. Después de `unwatch`, y tras 2.5 s de margen, no llega otro `sys` en 3 s.
  - `night_without_tools_reports_error`: con `PATH` en un `tempdir` vacío, `{"cmd":"night","on":true,"warm":60}` da un `error` que contiene `"wlsunset"`.
- [ ] **Step 2:** `cd core && cargo test --test serve`. Esperado: pasan. Si alguno falla, se corrige en el módulo de su tarea.
- [ ] **Step 3: Arranque.** `shell.qml` suma `NotifServer {}`, `Ipc {}` y `VolumeWatch {}`, una vez cada uno, fuera del `Variants`.
- [ ] **Step 4: README.md.** Explicá:
  - **Atajos de ejemplo** para cada compositor, con `qs -c smooty ipc call panel toggle <nombre>`: Super+D `ctl`, Super+N `notes` y Super+Esc `energia`. Desde la etapa 4 los escribe Smooty.
  - **Dependencias opcionales**, y qué pasa si faltan: NetworkManager (`nmcli`), `ddcutil`, `cava`, `wlsunset`/`hyprsunset`, `curl` y `nvidia-smi`.
  - **Notificaciones:** no puede haber otro demonio corriendo (mako, dunst, swaync).
  - **Desenfoque en Hyprland:** blur para `smooty-barra` más `ignorealpha 0.2`, porque la superficie ocupa toda la pantalla. La sintaxis queda a verificar según la versión.
  - **Claves para editar a mano** hasta la etapa 4: `city`, `tapas`, `dnd`, `tn`, `hist`, `crit`, `night` y `warm`.
  - **Qué falta:** las etapas 3 y 4, y la isla de idioma.
- [ ] **Step 5: Verificación completa.** Corré:
  - `cd core && cargo test && cargo clippy --all-targets -- -D warnings`;
  - `node --test shell/tests/*.test.mjs`;
  - `bash shell/tests/lint.sh`;
  - `qmltestrunner` sobre cada `shell/tests/tst_*.qml`.

  Esperado: todo en verde.
- [ ] **Step 6: Commit:** `git commit -m "Atajos de paneles, arranque y README de la etapa 2" -- shell core/tests README.md`
- [ ] **Step 7: Push** a `feature/fervent-feynman-wjla8i`. El PR borrador se actualiza solo (R15).
