# Smooty, etapa 3 (herramientas): plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** El lanzador con calculadora, el portapapeles con historial y fijados, la captura de área y de pantalla, la grabación de verdad y la pantalla de bloqueo, con el aspecto del prototipo y con acciones por IPC para los atajos de la etapa 4.

**Architecture:**
- **Paneles nuevos.** `run` (lanzador) y `clip` (portapapeles) entran en `DF` y nacen de la isla del reloj, con el mismo `PanelHost` de la etapa 2. Mientras uno de los dos está abierto, la barra de ese monitor pide el teclado en modo `Exclusive`.
- **El núcleo** suma dos trabajadores con su propio bucle, cada uno dueño de sus procesos:
  - `clip`: mantiene vivo `wl-paste --watch cliphist store`, lista el historial mientras se mira, decodifica miniaturas y maneja los fijados;
  - `rec`: arranca y para `gpu-screen-recorder` o `wf-recorder`, y al cerrarse la shell para la grabación con `INT`, para que el archivo quede bien.
- **La shell** hace lo corto:
  - la captura (`grim` + `wl-copy` en un `sh -c`) con su capa de selección por monitor;
  - el lanzador (`DesktopEntries`);
  - el bloqueo (`WlSessionLock` + `PamContext`).
- **IPC.** `Ipc.qml` suma los blancos `shot`, `rec` y `lock`.

**Tech Stack:** Rust (edition 2024; `serde`, `serde_json`, `image`; `tempfile` en tests), Quickshell + QML (Qt 6; `DesktopEntries`, `WlSessionLock`, `PamContext`, `IpcHandler`, `Process`), Node 22 (`node:test`).

**Spec:** `docs/superpowers/specs/2026-12-23-smooty-design.md`.
- **Referencia de valores, textos y comportamiento:** `docs/prototipo/smooty.html`. Lo que importa: `DF`, `calc`, `run`, `runL`, `pick`, `nrm`, `clip`, `clipL`, el CSS de `.it`, `.field`, `.list`, `.empty`, `#shot`, `#flash`, `#lock`, `#keys`, `pop` y `no`, `ACT.rec`, `ACT.shot`, `ACT.lock`, `keys()`, el manejo de `#pw` y el bloque `/* captura */`.
- **Plan y bitácora de la etapa 2:** `docs/superpowers/plans/2026-12-23-smooty-etapa-2.md` y `.superpowers/sdd/2026-12-23-smooty-etapa-2/{progress.md,wave-c-notes.md,t18-notes.md}`.

## Global Constraints

- **Base.** Se arranca desde la punta de `feature/fervent-feynman-wjla8i` **después** de que se haya unido la Tarea 18 de la etapa 2. Esa tarea dejó `shell/panels/Ipc.qml`, `NotifServer {}` y `VolumeWatch {}` en `shell.qml`, el pid de la luz cálida en `night.rs` y `panic_text` como `pub(crate)` en `sys/mod.rs`.
- **Worktrees.** Cada tarea corre en su worktree. Si arranca en `main`, hay que hacer `git reset --hard feature/fervent-feynman-wjla8i` (con el worktree limpio) antes de empezar.
- **Idioma y textos.** Todo en español rioplatense, con los textos copiados del prototipo. El texto de demo del bloqueo ("Demo: escribí cualquier cosa…") no va.
- **Valores.** Valores, tiempos, radios y fórmulas salen del prototipo. Equivalencias de la etapa 2:
  - `1rem` = `Config.em`;
  - `--rk` = `Config.c.redondez / 100`;
  - `--df/--ef` = `Ease { kind: "fast" }` y `--ds/--es` = `Ease { kind: "sp" }`;
  - `vw` = ancho del monitor / 100.
- **Código ajeno.** No se copia ni se adapta código de Serpantinum ni de `serpantinum-core`.
- **Qué escribe Smooty.** Solo estas rutas, nada más:
  - `~/.config/smooty/`: `config.json`, `avisos.json`, `cava.conf` y la carpeta `pinned/`;
  - `$XDG_RUNTIME_DIR/smooty/`: los pid y las miniaturas de `clip/`;
  - `<XDG_PICTURES_DIR>/Screenshots/` y `<XDG_VIDEOS_DIR>/Recordings/`.
- **Seguridad del bloqueo.** Solo `PamResult.Success` desbloquea. La contraseña no se guarda en ningún archivo ni sale en un log.
- **Grabación.** Se para con `INT` y se espera hasta 5 s. `KILL` va solo después de esa espera.
- **Solo mientras se ven.** El historial del portapapeles se lista solo con el panel abierto (`watch clip`). El reloj del bloqueo y los timers de la captura corren solo mientras se ven. La única excepción es el vigía `wl-paste --watch`, que tiene que correr siempre para guardar lo que se copia.
- **Programas que faltan.** La shell y el núcleo no se caen nunca. Según el caso:
  - en el portapapeles, el panel lo dice;
  - en la grabación, un `error` y la isla vuelve a 0;
  - en la captura, un aviso.
- **Rust.** Estable ≥ 1.88, sin `unsafe` y sin dependencias nuevas. Las señales se mandan con el programa `kill`. Un trabajador atrapa el pánico de cada mensaje y sigue atendiendo, como `shielded`.
- **Rulings vigentes:**
  - lib+bin, y módulos declarados en `src/lib.rs` y `sys/mod.rs`;
  - `qmldir` sin `module` e imports QML relativos;
  - singletons en `shell/core/`;
  - un singleton no importa un módulo de Quickshell sin stub en `shell/tests/stubs`;
  - Qt 6.4 en el contenedor: `bar/Icon.qml` y `QtQuick.Effects` se cargan con `Loader`;
  - `ClippingRectangle` para recortes redondeados;
  - los paneles se quedan con su mouse.
- **JS de QML.** Un `.pragma library` puede usar `.import "otro.js" as X`. `run.mjs` lo soporta desde la Tarea 2.
- **Commits.** En español, sin líneas de atribución y sin menciones a Claude ni a herramientas de IA. Sin push: lo hace el controlador.
- **Comandos de verificación:**
  - `cd core && cargo test && cargo clippy --all-targets -- -D warnings`
  - `node --test shell/tests/*.test.mjs`
  - `bash shell/tests/lint.sh`
  - `QT_QPA_PLATFORM=offscreen /usr/lib/qt6/bin/qmltestrunner -import shell -import shell/tests/stubs -input shell/tests/<archivo>.qml`

  La salida queda limpia: sin `QWARN` nuevos y sin warnings.

## Review Focus

1. **El bloqueo se abre sin la contraseña correcta.** Puede pasar con Enter vacío, una contraseña mal, un error de PAM o `MaxTries` (faillock), o si se escribe mientras PAM verifica. En todos esos casos la sesión sigue bloqueada, y el error de PAM se ve. → Tarea 8: `test_empty_enter_does_nothing`, `test_wrong_password_shakes_and_stays_locked`, `test_pam_error_shows_message`, `test_typing_while_checking_is_ignored` y `test_only_success_unlocks`.
2. **La grabación queda rota.** Parar con `KILL`, cerrar la shell mientras graba o que el grabador muera solo deja un mp4 inservible o la isla trabada. → Tarea 4: `stop_sends_int_and_keeps_file`, `stop_kills_after_wait`, `died_on_its_own_is_reported`, `eof_finalizes_recording` (en `core/tests/rec.rs`) y `test_failure_resets_without_notice`.
3. **Historial raro.** Binarios que no son imágenes, textos con tabulaciones, un id que ya no existe, cliphist que falta o un fijado que se pierde al copiarlo de vuelta. → Tarea 3: `parse_list_skips_garbage`, `non_image_binary_is_skipped`, `copy_missing_id_reports_error`, `snapshot_without_cliphist_is_unavailable` y `copy_pinned_keeps_pin`.
4. **La captura sale mal.**

   | Caso | Qué tiene que pasar |
   |---|---|
   | Selección de menos de 8 px | no captura |
   | La capa oscura | no sale en la imagen: se esconde y se espera |
   | Monitor corrido (`x`/`y` ≠ 0) | la geometría suma su posición |
   | `grim` falla | aviso de error |

   → Tarea 7: `valid_needs_eight`, `geometry_adds_screen_offset`, `test_small_drag_does_not_choose`, `test_capture_runs_after_delay` y `test_failure_notice`.
5. **El teclado queda tomado.** `Exclusive` vale solo en el monitor del lanzador o del portapapeles, y solo mientras están abiertos. Si no, las ventanas se quedan sin teclado. → Tarea 2: `test_typing_only_for_run_and_clip`.

---

## Decisiones de este plan

- **Fijados del portapapeles.** Viven en `~/.config/smooty/pinned/`, un archivo por fijado: `<hash>.txt`, o `<hash>.<ext>` si es imagen. El hash es FNV-1a de 64 bits del contenido, en 16 dígitos hex.
  - Por qué: `cliphist` cambia el id de una entrada cada vez que se vuelve a copiar, así que un fijado por id se perdería justo al usarlo.
  - **Fijar** escribe el archivo y borra la entrada de `cliphist`.
  - **Desfijar** la devuelve con `cliphist store` y borra el archivo.
  - Si una entrada de texto tiene la misma vista previa que un fijado, no se muestra en el historial.
- **Vigía del portapapeles en el núcleo.** El trabajador `clip` mantiene `wl-paste --watch cliphist store`:
  - lo relanza si se cae, esperando 1 s la primera vez y el doble cada vez, hasta 30 s;
  - anota su pid en `clip.pid`;
  - al cerrarse la entrada lo cierra.

  Si la persona ya tiene su propio vigía, no pasa nada: `cliphist` descarta los repetidos.
- **Miniaturas** en `$XDG_RUNTIME_DIR/smooty/clip/<id>.<ext>`. Se decodifican solo con el panel abierto, hasta las 30 imágenes más nuevas. Las de ids que ya no están se borran.
- **Carpetas.** Salen de `~/.config/user-dirs.dirs` (`XDG_PICTURES_DIR`, `XDG_VIDEOS_DIR`). Si no hay, `~/Pictures` y `~/Videos`. Se suman las subcarpetas `Screenshots` y `Recordings`.
  - Nombres de archivo: `Screenshot 2026-12-23 14-05-09.png` y `Recording 2026-12-23 14-05-09.mp4`.
- **Captura.**
  - La capa de selección aparece en **todos** los monitores. Se elige dentro de uno.
  - Al soltar, se esconde y `grim` corre a los 150 ms, para no salir en la imagen.
  - "Capturar pantalla" es el monitor con foco (`grim -o`). Espera 600 ms si había un panel abierto (lo cierra) y 150 ms si no.
  - El destello va después de la captura, no antes como en el prototipo, para no salir en la imagen.
- **Grabación.**
  - Con `gpu-screen-recorder` si está instalado; si no, `wf-recorder`.
  - Graba el monitor con foco, sin audio. El audio puede sumarse como opción en Ajustes, en la etapa 4.
- **Bloqueo.**
  - `PamContext` con la configuración del sistema `login` (la de fábrica de Quickshell).
  - Fondo: el fondo de pantalla, desenfocado (`MultiEffect`, si hay), con `surface` al 62 % encima. En un bloqueo de sesión no hay nada detrás que desenfocar.
  - La línea `#lmsg` muestra los errores de PAM, como el de faillock.
  - Esc borra lo escrito.
  - Bloquean el IPC, la fila Bloquear de Apagar y el botón del Centro de control (`Ctl.lock()`), en vez de `loginctl lock-session`.
  - Quedan para la etapa 4, junto con los ajustes de Energía y bloqueo: escuchar el `Lock` de logind (`loginctl lock-session` y bloquear antes de suspender) y el bloqueo por inactividad con `IdleMonitor`.
- **Lanzador.**
  - Orden: alfabético; los que empiezan con lo buscado van primero; 6 resultados (prototipo).
  - Las apps de terminal se abren con `${TERMINAL:-kitty} -e`, hasta que la etapa 4 traiga la terminal de Apps.
  - Enter sobre una cuenta copia el texto que se ve (formato es-AR), como el prototipo.
  - El formato lo hace `fmt()` propio, porque `Number.toLocaleString` de QML no es el de ECMA.
- **Portapapeles.**
  - Se maneja con el teclado igual que el lanzador. El prototipo no tenía, y Super+V lo pide.
  - Supr borra la entrada elegida.
  - Clic o Enter copian y cierran.
  - Muestra hasta 7 filas, con los fijados primero.
- **Nombres para IPC:**

  | Acción | Llamada |
  |---|---|
  | Lanzador | `panel toggle run` (alias `lanzador`) |
  | Portapapeles | `panel toggle clip` (alias `portapapeles`) |
  | Capturar área | `shot area` |
  | Capturar pantalla | `shot screen` |
  | Grabar | `rec toggle` |
  | Bloquear | `lock lock` |

- **Teclado.** Mientras `run` o `clip` están abiertos, la barra de ese monitor pide `Exclusive`, no `OnDemand` como dice el diseño. Se abren con un atajo y hay que poder escribir enseguida; con `OnDemand` el compositor no da el teclado sin un clic. Al cerrarse vuelve a lo de la etapa 2.
- **Sin claves de config nuevas.**
- **Avisos propios** con un ícono de Material Symbols (`symbol`):
  - "Captura copiada", con `<w> × <h>, también en Pictures/Screenshots`;
  - "Grabación guardada", con `Videos/Recordings`;
  - `Pictures/Screenshots` y `Videos/Recordings` son la carpeta real relativa a `~`.
- **Textos nuevos** que no están en el prototipo:
  - "No se pudo hacer la captura" (cuerpo: la última línea de stderr o "Revisá que estén instalados grim y wl-clipboard.");
  - "Para tener historial hace falta cliphist.".

## Orden y paralelismo

| Ola | Tareas | Paralelo |
|---|---|---|
| A | 1, 2 | **sí**: declaran todo lo que comparten las demás |
| B | 3, 4, 5, 6, 7, 8 | **sí, las 6**: cada una toca solo sus archivos |
| C | 9 | no |

## Estructura de archivos

```
core/src/proto.rs                    + ClipItem, eventos Clip/Rec, comandos clip_*/rec
core/src/serve.rs                    + trabajadores clip y rec; watch "clip" va al trabajador
core/src/sys/{mod.rs,cmd.rs}         + módulos clip, rec, pidfile; cmd::pipe y cmd::feed
core/src/sys/{clip.rs,rec.rs,pidfile.rs}   (pidfile sale de night.rs)
core/tests/common/mod.rs             ayudas de serve compartidas; serve.rs las usa
core/tests/{clip.rs,rec.rs}
shell/core/{core.js,Core.qml,Ctl.qml,qmldir}   + clip, rec, locked/lock()
shell/core/{Dirs.qml,dirs.js,Shot.qml}         singletons nuevos (Shot lo completa la Tarea 7)
shell/panels/{panels.js,PanelHost.qml,Ipc.qml,notifs.js,NoteCard.qml,PowerPanel.qml,Control.qml}
shell/panels/{tools.js,launcher.js,Launcher.qml,clip.js,Clip.qml,ClipRow.qml}
shell/overlays/{shot.js,ShotArea.qml,ShotOverlay.qml,lock.js,LockState.qml,LockView.qml,LockBlur.qml,Lock.qml}
shell/widgets/{IconCircle.qml,ListItem.qml}
shell/bar/{Bar.qml,bar.js}
shell/shell.qml                      + ShotOverlay por monitor, Lock una vez
shell/tests/stubs/Quickshell/...     DesktopEntries, screens, Wayland, Services/Pam, Io (Process, StdioCollector)
```

---

### Task 1: Andamiaje del núcleo (ola A)

**Files:**
- Modify: `core/src/proto.rs`, `core/src/serve.rs`, `core/src/sys/{mod.rs,cmd.rs,night.rs}`, `core/tests/serve.rs`
- Create: `core/src/sys/{pidfile.rs,clip.rs,rec.rs}`, `core/tests/common/mod.rs`

**Interfaces:**
- Produces (`proto.rs`):
  - `#[derive(Serialize, Clone, Debug, PartialEq)] pub struct ClipItem { pub id: String, pub kind: String, pub text: String, pub image: String, pub info: String }`:
    - `kind` vale `"text"` o `"image"`;
    - `image` es una ruta absoluta o `""`;
    - `info` vale, por ejemplo, `"png 1920x1080"`, o `""` en el texto.
  - Eventos:
    - `Clip { available: bool, pins: Vec<ClipItem>, items: Vec<ClipItem> }`
    - `Rec { on: bool, path: String, tool: String }`
  - Comandos:
    - `ClipCopy { id: String, pinned: bool }`, `ClipDelete { id: String, pinned: bool }` y `ClipPin { id: String, pinned: bool }`. En `ClipPin`, `pinned: true` desfija.
    - `Rec { on: bool, #[serde(default)] output: String, #[serde(default)] path: String }`
- Produces (`cmd.rs`, **completo**):
  - `pub fn pipe(prog: impl AsRef<OsStr>, args: &[&str], input: &[u8], timeout: Duration) -> io::Result<Vec<u8>>`:
    - escribe `input` en stdin desde un hilo y lo cierra;
    - devuelve los bytes de stdout;
    - los errores son los de `run`.
    - `run` pasa a ser `pipe` con entrada vacía y texto con pérdida.
  - `pub fn feed(prog: impl AsRef<OsStr>, args: &[&str], input: &[u8], timeout: Duration) -> io::Result<()>`:
    - stdout y stderr van a `null`, porque `wl-copy` deja un hijo en segundo plano con las tuberías;
    - espera solo al hijo directo;
    - si sale con otro código: `io::Error::other("<prog> terminó con <status>")`.
- Produces (`pidfile.rs`, **completo**; sale del manejo de pid que dejó la Tarea 18 en `night.rs`, que pasa a usarlo):
  - `pub fn path(env: &Env, name: &str) -> Option<PathBuf>`: `$XDG_RUNTIME_DIR/smooty/<name>.pid`.
  - `pub fn save(file: &Path, pid: u32)`: crea la carpeta e ignora errores.
  - `pub fn clear(file: &Path)`
  - `pub fn alive(pid: u32) -> bool`: existe y no es zombi.
  - `pub fn signal(pid: u32, sig: &str) -> bool`: `kill -s <sig> <pid>` con stdio nulo; true si salió con 0.
  - `pub fn reap(file: &Path, comms: &[&str], sig: &str, wait: Duration)`: lee el pid y borra el archivo. Si `/proc/<pid>/comm` está en `comms`, le manda `sig` y espera hasta `wait` a que muera. Es `kill_stale` generalizado.
  - En `night.rs`: `pid_file(env)` → `pidfile::path(env, "night")`, y `kill_stale(f)` → `reap(f, &TOOLS, "TERM", STALE_WAIT)`.
- Produces (stubs que completan las Tareas 3 y 4; compilan sin warnings):
  - `clip.rs`: `pub enum ClipMsg { Watch(bool), Copy { id: String, pinned: bool }, Delete { id: String, pinned: bool }, Pin { id: String, pinned: bool } }` y `pub fn worker(env: Env, rx: Receiver<ClipMsg>, emit: &dyn Fn(Event))` (el stub solo consume `rx`).
  - `rec.rs`: `pub enum RecMsg { Start { output: String, path: String }, Stop }` y `pub fn worker(env: Env, rx: Receiver<RecMsg>, emit: &dyn Fn(Event))`.
- Produces (`serve.rs`):
  - `type Worker<M> = fn(Env, mpsc::Receiver<M>, &dyn Fn(Event));`
  - `fn spawn_worker<W: Write + Send + 'static, M: Send + 'static>(shared: Arc<Shared<W>>, work: Worker<M>) -> (mpsc::Sender<M>, JoinHandle<()>)`, que corre `work(shared.env.clone(), rx, &|e| shared.emit(&e))`.
  - Despacho:

    | Pedido | Va a |
    |---|---|
    | `Watch`/`Unwatch` con `source == "clip"` | `ClipMsg::Watch(true/false)` |
    | `Watch`/`Unwatch` de otras fuentes | `feeds`, como antes |
    | `ClipCopy`, `ClipDelete`, `ClipPin` | su `ClipMsg` |
    | `Rec { on: true, … }` | `RecMsg::Start` |
    | `Rec { on: false, … }` | `RecMsg::Stop` |

  - Al cerrarse la entrada se sueltan los `Sender` de clip y rec, y se hace `join` de los dos hilos antes de marcar `closed`. El de rec puede tardar 5 s (guarda el archivo), y el de clip cierra el vigía.
- Produces (`core/tests/common/mod.rs`): `Lines` y `Serve` (con `start`, `send`, `next` y `next_within`, y lo demás genérico que ya tenga), con `#![allow(dead_code)]`. `tests/serve.rs` los usa con `mod common;`.

- [ ] **Step 1: Tests que fallan.**
  - `proto.rs`:
    - `stage_three_commands_parse`: `{"cmd":"clip_copy","id":"12","pinned":false}`, `{"cmd":"clip_pin","id":"a1.txt","pinned":true}`, `{"cmd":"rec","on":false}` (con `output` y `path` vacíos) y `{"cmd":"rec","on":true,"output":"DP-1","path":"/v/a.mp4"}`.
    - `clip_event_serializes`: da `{"ev":"clip","available":true,"pins":[],"items":[{"id":"3","kind":"text","text":"hola","image":"","info":""}]}`.
  - `cmd.rs`:
    - `pipe_passes_stdin_and_returns_bytes`: `pipe("sh", &["-c","cat"], b"\x00\xffhola", 1s) == b"\x00\xffhola"`.
    - `feed_does_not_wait_for_background_children`: `sh -c 'cat >/dev/null; sleep 3 & exit 0'` con 1 s da `Ok` en menos de 1 s.
    - `feed_reports_status`: `exit 2` da un `Err` con `"terminó"`.
  - `pidfile.rs`: los tests de pid que dejó la Tarea 18, movidos, más:
    - `reap_signals_only_matching_comm`: un `sleep 30` anotado, con `reap(f, &["sleep"], "TERM", 1s)`, muere antes de 1 s y el archivo desaparece. Con `&["otro"]` sigue vivo (después se lo mata a mano).
  - `tests/serve.rs`:
    - `watch_clip_is_not_a_feed`: `{"cmd":"watch","source":"clip"}` y después una línea inválida. El primer evento después de `compositor` es el `error` de "pedido inválido", no "no conozco la fuente".
- [ ] **Step 2:** `cd core && cargo test`. Esperado: FAIL (no compila).
- [ ] **Step 3: Implementar** según las Interfaces. `clip` y `rec` se declaran en `sys/mod.rs` como `pub mod`, igual que `pidfile`.
- [ ] **Step 4:** `cd core && cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa todo, sin warnings, y los tests de la luz cálida siguen pasando.
- [ ] **Step 5: Commit:** `git commit -m "Andamiaje del núcleo para la etapa 3" -- core`

### Task 2: Andamiaje de la shell (ola A)

**Files:**
- Modify:
  - `shell/panels/{panels.js,PanelHost.qml,Ipc.qml,notifs.js,NoteCard.qml,PowerPanel.qml,Control.qml}`
  - `shell/bar/{bar.js,Bar.qml}`
  - `shell/core/{core.js,Core.qml,Ctl.qml,qmldir}`
  - `shell/widgets/{IconCircle.qml,ListItem.qml}`
  - `shell/shell.qml`, `shell/tests/run.mjs`
  - `shell/tests/stubs/Quickshell/{qmldir,Quickshell.qml}`, `shell/tests/stubs/Quickshell/Io/{qmldir,Process.qml,Stub.qml}`
  - tests: `shell/tests/{panels.test.mjs,bar.test.mjs,core.test.mjs,notifs.test.mjs,tst_power.qml,tst_widgets.qml,tst_panel_host.qml}`
- Create:
  - `shell/core/{Dirs.qml,dirs.js,Shot.qml}` y `shell/panels/tools.js`
  - stubs de contenido: `shell/panels/{Launcher.qml,Clip.qml}` y `shell/overlays/{Lock.qml,ShotOverlay.qml}`
  - `shell/tests/stubs/Quickshell/DesktopEntries.qml`
  - `shell/tests/stubs/Quickshell/Wayland/{qmldir,WlSessionLock.qml,WlSessionLockSurface.qml}`
  - `shell/tests/stubs/Quickshell/Services/Pam/{qmldir,PamContext.qml,PamResult.qml}`
  - `shell/tests/stubs/Quickshell/Io/StdioCollector.qml`
  - tests: `shell/tests/{tools.test.mjs,dirs.test.mjs,tst_tools_state.qml,fixtures/importa.js}`

**Interfaces:**
- Produces (`panels.js`):
  - `DF.run = {s:'#p-clock', w:34, a:'c', file:'Launcher.qml'}`
  - `DF.clip = {s:'#p-clock', w:32, a:'c', file:'Clip.qml'}`
  - `ALIAS = {energia:'pow', lanzador:'run', portapapeles:'clip'}`
  - `typing(name) -> bool`: true solo para `run` y `clip`.
- Produces (`bar.js`): `OPEN.run = 'run'`.
- Produces (`PanelHost.qml`): `readonly property bool typing`, que vale `_cur !== null && _cur.on && P.typing(_cur.name)`.
- Produces (`Bar.qml`): `WlrLayershell.keyboardFocus` es `Exclusive` si `host.typing`; si no, `OnDemand` si `host.busy`; si no, `None`.
- Produces (`tools.js`, **completo**):
  - `nrm(s)`: minúsculas, `normalize('NFD')` y sin marcas `\u0300-\u036f`, como el prototipo;
  - `step(sel, n, dir)`: `(sel + dir + n) % Math.max(1, n)`.
- Produces (`run.mjs`): una línea `.import "<ruta>" as <Nombre>` carga ese archivo, relativo al que lo importa, y lo deja en `ctx[Nombre]`.
- Produces (`dirs.js`, **completo**):
  - `userDir(text, key, home) -> string`:
    - lee la línea `XDG_<key>_DIR="…"` y cambia `$HOME` por `home`;
    - una ruta relativa se toma desde `home`;
    - devuelve `''` si no hay línea, o si la ruta es `home` mismo (así se indica una carpeta apagada).
  - `FALLBACK = {PICTURES:'Pictures', VIDEOS:'Videos'}`
  - `stamp(d)`: `"2026-12-23 14-05-09"`.
  - `file(dir, prefix, d, ext)`: `dir + '/' + prefix + ' ' + stamp(d) + '.' + ext`.
  - `relHome(path, home)`: `path` sin el `home + '/'` del principio.
- Produces (`Dirs.qml`, singleton, **completo**):
  - `pictures`, `videos`, `shots` (`pictures + '/Screenshots'`) y `recordings` (`videos + '/Recordings'`).
  - `shotFile(d)` y `recFile(d)`, con los prefijos `Captura`/`png` y `Grabación`/`mp4`.
  - Un `FileView` sobre `Config.home + '/.config/user-dirs.dirs'`, con `watchChanges` y `printErrors: false`.
- Produces (`core.js`):
  - `initial()` suma `clip: null` y `rec: {on:false, path:'', tool:''}`.
  - `reduce` guarda `clip` y `rec` con `withEvent`.
- Produces (`Core.qml`):
  - `property var clip` y `property var rec`, en la lista de claves que se asignan solo si cambian.
  - `clipCopy(id, pinned)`, `clipDelete(id, pinned)` y `clipPin(id, pinned)`: mandan `clip_copy`, `clip_delete` y `clip_pin` con `{id, pinned}`.
  - `record(on, output, path)`: manda `{cmd:'rec', on, output, path}`.
- Produces (`Ctl.qml`):
  - `property bool locked: false`
  - `function lock()`: si ya está bloqueado, nada. Si no, `Panels.close()`, `Shot.cancel()` y `locked = true`.
  - `toggleRec` no cambia acá (lo cambia la Tarea 4).
- Produces (`Shot.qml`, singleton con la API final; lo completa la Tarea 7):
  - `property bool selecting: false` y `property bool busy: false`
  - `signal flashed(string screen)`
  - `area()`: si no está bloqueado, `Panels.close()` y `selecting = true`.
  - `cancel()`: `selecting = false`.
  - `screen()` y `capture(screenName, x, y, w, h)`: vacías.
- Produces (`notifs.js` y `NoteCard.qml`):
  - `make()` copia `symbol: n.symbol || ''`.
  - El círculo de `NoteCard` muestra `note.symbol` si no hay imagen; si tampoco hay `symbol`, `notifications`.
- Produces (widgets):
  - `IconCircle`: `property bool fit: false`. Con `fit`, la imagen va centrada al 65 % del círculo, con `PreserveAspectFit` y sin recorte, sobre el color del círculo.
  - `ListItem`: `property string source`, `property bool fit` (los pasa al `IconCircle`) y `property real textSize: 1` (en em, para el texto principal).
- Produces (`PowerPanel.qml` y `Control.qml`): Bloquear llama a `Ctl.lock()`. La fila no tiene `command` y no corre nada.
- Produces (`Ipc.qml`): cada blanco tiene su `IpcHandler`. Si la Tarea 18 lo dejó como un `IpcHandler` suelto, se lo envuelve en un `Scope`.

  | Blanco | Función | Llama a |
  |---|---|---|
  | `shot` | `area(): void` | `Shot.area()` |
  | `shot` | `screen(): void` | `Shot.screen()` |
  | `rec` | `toggle(): void` | `Ctl.toggleRec()` |
  | `lock` | `lock(): void` | `Ctl.lock()` |

- Produces (`shell.qml`): `ShotOverlay { screen: monitor.modelData }` dentro del `Scope` de cada monitor, y `Lock {}` una vez, fuera del `Variants` (import `"overlays"`).
- Stubs de contenido:
  - `Launcher.qml` y `Clip.qml`: `Column { property var panel }`;
  - `Lock.qml`: `Scope {}`;
  - `ShotOverlay.qml`: `Scope { property var screen }`.
- Stubs de tests:
  - `Quickshell.screens: []`, que los tests pueden asignar.
  - `DesktopEntries` (singleton de `Quickshell`): `property var applications: ({ values: [] })`.
  - `Process`:
    - suma `signal exited(int exitCode, int exitStatus)`, `property QtObject stderr` y `property var environment`;
    - se registra en `Stub.procesos` (lista nueva);
    - `Stub.proceso` pasa a ser solo el del núcleo (el `command` termina en `"serve"`). Si la Tarea 18 ya lo cambió, se conserva lo suyo y se suma lo que falta.
  - `StdioCollector`: `property string text`, `property bool waitForEnd` y `signal streamFinished`.
  - `WlSessionLock`: `QtObject { property bool locked; property bool secure; default property Component surface }`.
  - `WlSessionLockSurface`: `Item { property var screen; property color color }`.
  - `PamContext`:
    - propiedades `config: "login"`, `active`, `responseRequired`, `message` y `messageIsError`;
    - para que los tests miren: `arranques` (cuenta) y `respuestas` (lista);
    - `signal completed(int result)` y `signal pamMessage`;
    - `start()` (pone `active` en true, suma un arranque y devuelve true), `respond(r)` (lo agrega a `respuestas`) y `abort()`.
  - `PamResult`: singleton con `enum Result { Success, Failed, Error, MaxTries }`, como el stub de `FileViewError`.

- [ ] **Step 1: Tests que fallan.**
  - `panels.test.mjs`:
    - `df_matches_prototype`: ahora incluye `run` y `clip`, con los archivos `Launcher.qml` y `Clip.qml`.
    - `resolve_alias_and_unknown`: con los 3 alias.
    - `typing_only_run_and_clip`
  - `bar.test.mjs`: `open_matches_prototype_data_open` espera `run: 'run'`.
  - `core.test.mjs`: `reduce_clip_and_rec` (y los valores iniciales `clip === null` y `rec.on === false`).
  - `notifs.test.mjs`: `make_keeps_symbol`.
  - `tools.test.mjs`:
    - `nrm('Código') === 'codigo'`;
    - `step(0, 3, -1) === 2`, `step(2, 3, 1) === 0` y `step(0, 0, 1) === 0`;
    - `import_loads_relative_library`: `fixtures/importa.js` importa `../../panels/tools.js` y su `f('Ñandú')` da `'nandu'`.
  - `dirs.test.mjs`:
    - `user_dir_parses_home`: `XDG_PICTURES_DIR="$HOME/Imágenes"` con home `/home/p` da `/home/p/Imágenes`;
    - una ruta absoluta queda igual;
    - sin línea, o con `"$HOME/"`, da `''`;
    - `stamp(new Date(2026,11,23,14,5,9)) === '2026-12-23 14-05-09'`;
    - `relHome('/home/p/Videos/Recordings', '/home/p') === 'Videos/Recordings'`.
  - `tst_panel_host.qml`: `test_typing_only_for_run_and_clip`. `toggle('run','DP-1')` da `host.typing` true; `toggle('ctl','DP-1')`, false; `close()`, false.
  - `tst_power.qml`: Bloquear deja `Ctl.locked === true`, no suma nada a `Quickshell.ejecutado` y cierra el panel. Las otras 3 filas siguen igual.
  - `tst_widgets.qml`: `test_list_item_image_fit`. `ListItem { source: "fixtures/cian.png"; fit: true }` tiene un `IconCircle` con `hasImage`, y la imagen mide 0.65 del círculo (±1 px).
  - `tst_tools_state.qml`, con `Config.leido` como en `tst_singletons`:
    - `Core.clipCopy('7', false)` deja en `Stub.proceso.escrito` la línea `{"cmd":"clip_copy","id":"7","pinned":false}`, y `Core.record(true,'DP-1','/v/a.mp4')`, la de `rec`.
    - Un evento `{"ev":"rec","on":true,"path":"/v/a.mp4","tool":"wf-recorder"}` deja `Core.rec.on` en true.
    - Con `Panels.toggle('ctl','DP-1')` y `Shot.selecting = true`, `Ctl.lock()` deja `locked`, `Panels.current === ''` y `selecting` false.
    - `Dirs.shots === '/home/prueba/Pictures/Screenshots'`. Después de poner `XDG_PICTURES_DIR="$HOME/Fotos"` en el `FileView` de `user-dirs.dirs` y avisar `loaded`, vale `/home/prueba/Fotos/Screenshots`.
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL.
- [ ] **Step 3: Implementar** según las Interfaces. `qmldir` suma `singleton Dirs 1.0 Dirs.qml` y `singleton Shot 1.0 Shot.qml`.
- [ ] **Step 4: Verificar.**
  - `node --test shell/tests/*.test.mjs` y `bash shell/tests/lint.sh` pasan.
  - `qmltestrunner` pasa sobre todos los `shell/tests/tst_*.qml`, sin `QWARN` nuevos.
- [ ] **Step 5: Commit:** `git commit -m "Andamiaje de la shell para la etapa 3" -- shell`

---

### Task 3: Portapapeles en el núcleo (ola B)

**Files:** `core/src/sys/clip.rs`, `core/tests/clip.rs`, `core/tests/fixtures/clip/punto.png` (un PNG de 2×2)

**Interfaces:**
- Consumes: `ClipMsg`, `worker`, `ClipItem` y `Event::Clip` (Tarea 1), `cmd::{pipe, feed, which}` y `pidfile`.
- Produces:
  - `pub fn parse_list(out: &str) -> Vec<(String, String)>`: líneas `id\tvista`. Se saltean las que no tienen tabulación o cuyo id no es un número. La vista puede tener más tabulaciones: se corta en la primera.
  - `pub fn binary_info(preview: &str) -> Option<(String, String)>`: `"[[ binary data 12 KiB png 1920x1080 ]]"` da `("png", "1920x1080")`. Vale solo para `png`, `jpeg`, `jpg`, `gif`, `webp` y `bmp`; el resto da `None`, y la entrada no se muestra. El formato queda a verificar en la PC.
  - `pub fn preview(text: &str) -> String`: sin espacios en los bordes, con cada racha de espacios en blanco convertida en un espacio y cortado a 100 caracteres más `…`. Es la vista de `cliphist`; a verificar.
  - `pub fn hash(bytes: &[u8]) -> String`: FNV-1a de 64 bits en 16 dígitos hex.
  - `pub fn sniff(bytes: &[u8]) -> Option<&'static str>`: `png`, `jpeg`, `gif`, `webp` o `bmp`, según la firma del principio.
  - `pub struct Paths { pub db: PathBuf, pub cache: PathBuf, pub pins: PathBuf }`
  - `impl Paths { pub fn from_env(env: &Env) -> Option<Paths> }`:

    | Campo | Ruta | Si falta |
    |---|---|---|
    | `db` | `$XDG_CACHE_HOME/cliphist/db` | `$HOME/.cache/cliphist/db` |
    | `cache` | `$XDG_RUNTIME_DIR/smooty/clip` | `$HOME/.cache/smooty/clip` |
    | `pins` | `$HOME/.config/smooty/pinned` | |

    Sin `HOME`, devuelve `None`, y el trabajador contesta cada `Watch(true)` con `Clip { available: false, pins: [], items: [] }`.
  - `pub struct Tools<'a> { pub pipe: &'a dyn Fn(&str, &[&str], &[u8]) -> io::Result<Vec<u8>>, pub feed: &'a dyn Fn(&str, &[&str], &[u8]) -> io::Result<()> }`. En producción son `cmd::pipe` y `cmd::feed`, con el programa buscado en el `PATH` de `env` y 5 s de límite.
  - `pub fn snapshot(p: &Paths, t: &Tools) -> Event`:
    - `items` sale de `cliphist list`, en su orden (lo más nuevo primero):
      - texto: `kind "text"` y `text = vista`;
      - imagen: `kind "image"`, `info "png 1920x1080"` e `image = cache/<id>.<ext>` si ese archivo ya existe.
    - `pins` sale de los archivos de `p.pins`, del más nuevo (`mtime`) al más viejo, con `id = nombre del archivo`:
      - `.txt`: `text = preview(contenido)`;
      - imagen: `image = la ruta del archivo` e `info = "<ext>"`.
    - Una entrada de texto cuya vista es igual a la de un fijado de texto no va en `items`.
    - `available = false` si `cliphist` da `NotFound`. En ese caso las dos listas van vacías, pero los fijados igual se leen.
  - `pub fn fill_thumbs(p: &Paths, items: &[ClipItem], t: &Tools, max: usize) -> bool`:
    - decodifica con `cliphist decode`, entrada `"<id>\t\n"`, hasta `max` imágenes sin miniatura, de las más nuevas;
    - borra de `cache` los archivos de ids que no están en `items`;
    - devuelve true si escribió alguna.
  - `pub fn copy(p: &Paths, id: &str, pinned: bool, t: &Tools) -> Result<(), String>`:
    - del historial: `cliphist decode` y después `wl-copy` con esos bytes;
    - de un fijado: los bytes del archivo a `wl-copy`;
    - si `sniff` reconoce una imagen, `wl-copy -t image/<ext>`.
  - `pub fn delete(p: &Paths, id: &str, pinned: bool, t: &Tools) -> Result<(), String>`: `cliphist delete` con `"<id>\t\n"`, o borra el archivo del fijado.
  - `pub fn pin(p: &Paths, id: &str, pinned: bool, t: &Tools) -> Result<(), String>`:
    - para fijar (`pinned == false`): decodifica, escribe `<hash>.<sniff o txt>` y después `cliphist delete`;
    - para desfijar: `cliphist store` con los bytes del archivo y después lo borra.
  - `worker` (completo):
    - Al arrancar: `pidfile::reap(path(env,"clip"), &["wl-paste"], "TERM", 1 s)`.
    - Bucle con `recv_timeout(500 ms)`:
      - **Vigía.** Si están `wl-paste` y `cliphist`, mantiene `wl-paste --watch cliphist store` (stdio nulo). Lo relanza con espera de 1 s, después el doble, hasta 30 s, y anota su pid.
      - **`Watch(true)`.** Emite `snapshot`. Si `fill_thumbs(…, 30)` escribió algo, emite otro.
      - **Mientras se mira.** En cada vuelta compara el `mtime` de `db` y el de `pins`. Si cambió alguno, vuelve a emitir.
      - **`Copy`, `Delete` y `Pin`.** Un `Err` se emite como `Error`. Después, si se mira, emite `snapshot`.
    - Cada mensaje corre dentro de `catch_unwind`; un pánico da `Error { "falló el portapapeles: <texto>" }`.
    - Al soltarse el canal: `TERM` al vigía, 1 s de espera, `kill`, `pidfile::clear`, y fin.
  - Errores:
    - "no está instalado cliphist";
    - "no está instalado wl-copy";
    - "no se pudo copiar: <e>";
    - "no encontré la entrada <id>", si `decode` sale vacío o con error.

- [ ] **Step 1: Tests unitarios que fallan.** Usan un `Tools` de mentira que anota cada llamada (programa, argumentos y entrada) y contesta desde una tabla.
  - `parse_list_skips_garbage`: `"12\thola\tmundo\nbasura\nx\tno\n3\t[[ binary data 1 KiB png 2x2 ]]\n"` da `[("12","hola\tmundo"), ("3","[[ binary data 1 KiB png 2x2 ]]")]`.
  - `binary_info_png`, y `non_image_binary_is_skipped`: `[[ binary data 4 KiB zip ]]` da `None` y no aparece en `snapshot`.
  - `preview_collapses_and_cuts`: `"  a\n\tb  "` da `"a b"`; 101 `x` dan 100 `x` más `…`.
  - `hash_stable`: `hash(b"") == "cbf29ce484222325"`.
  - `sniff_formats`: la firma PNG da `png`, `\xFF\xD8\xFF` da `jpeg` y `hola` da `None`.
  - `snapshot_orders_and_hides_pinned_text`: en un `tempdir`, con un fijado `x.txt` que dice `"hola  mundo"` y `list = "5\thola mundo\n4\tchau\n"`, `items` tiene solo `4`, `pins[0].text == "hola mundo"` y `pins[0].id == "x.txt"`.
  - `snapshot_without_cliphist_is_unavailable`
  - `fill_thumbs_limits_and_cleans`: con 3 imágenes y `max 2` decodifica 2 (las primeras) y borra un `cache/9.png` viejo.
  - `pin_moves_entry_to_pins`: el archivo queda en `pins` con el nombre `hash(contenido).txt`, y la última llamada es `cliphist delete` con la entrada `b"12\t\n"`.
  - `unpin_stores_back_and_removes`: `cliphist store` recibe los bytes y el archivo se va.
  - `copy_pinned_image_uses_mime`: `wl-copy -t image/png` con los bytes del PNG.
  - `copy_pinned_keeps_pin`: copiar un fijado no toca la carpeta `pins`.
  - `copy_missing_id_reports_error`: `decode` vacío da un `Err` que contiene `"no encontré la entrada"`.
- [ ] **Step 2:** `cargo test clip`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4: Test de integración** (`core/tests/clip.rs`, con `mod common;`). Preparación:
  - un `tempdir` con scripts de mentira y `PATH = <tempdir>/bin:/usr/bin:/bin`, con `HOME`, `XDG_RUNTIME_DIR` y `XDG_CACHE_HOME` dentro del `tempdir`, y `cache/cliphist/db` creado;
  - `cliphist`:
    - `list` imprime `"2\thola\n1\t[[ binary data 1 KiB png 2x2 ]]\n"`;
    - `decode` lee el id de stdin y saca `punto.png` para el 1 y `hola` para el 2;
  - `wl-copy` guarda stdin en `<tempdir>/copiado`;
  - `wl-paste` anota sus argumentos y hace `exec sleep 30`.

  Tests:
  - `watch_lists_then_thumbs`: `watch clip` da un evento `clip` con 2 `items`. Antes de 5 s llega otro con `items[1].image` que no está vacía y existe.
  - `copy_reaches_wl_copy`: `{"cmd":"clip_copy","id":"2","pinned":false}` deja `copiado == "hola"`.
  - `watcher_runs_and_dies_with_serve`: el pid de `run/smooty/clip.pid` está vivo. Al cerrar la entrada, ese proceso termina antes de 3 s.
- [ ] **Step 5:** `cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 6: Commit:** `git commit -m "Portapapeles en el núcleo: historial, miniaturas y fijados" -- core`

### Task 4: Grabar (ola B)

**Files:** `core/src/sys/rec.rs`, `core/tests/rec.rs`, `shell/core/Ctl.qml`, `shell/tests/tst_rec.qml`

**Interfaces:**
- Consumes: `RecMsg`, `worker`, `Event::Rec` y `pidfile` (Tarea 1), `Core.record`, `Core.rec`, `Dirs` y `Panels.focusedScreen` (Tarea 2), y `Notifs.push`.
- Produces (`rec.rs`):
  - `pub const TOOLS: [&str; 2] = ["gpu-screen-recorder", "wf-recorder"];`
  - `pub fn pick(which: &dyn Fn(&str) -> Option<PathBuf>) -> Option<(&'static str, PathBuf)>`: el primero de `TOOLS` que esté.
  - `pub fn argv(tool: &str, bin: PathBuf, output: &str, file: &str) -> Vec<String>`. A verificar en la PC:
    - `wf-recorder`: `[bin, "-f", file]`, más `["-o", output]` si `output` no está vacío;
    - `gpu-screen-recorder`: `[bin, "-w", output o "screen", "-f", "60", "-o", file]`.
  - `pub struct Recorder` con `pub fn new(stop_wait: Duration) -> Recorder`. En producción, 5 s.
    - `start(&mut self, output: &str, path: &str, which: &dyn Fn(&str) -> Option<PathBuf>, pid: Option<&Path>) -> Result<Event, String>`:
      - si ya graba, devuelve el `Rec` actual;
      - crea la carpeta de `path`;
      - lanza el programa con stdin y stdout nulos y el final de stderr guardado, como `tail` de `night.rs`;
      - si muere en los primeros 300 ms, da `Err` con su stderr;
      - anota el pid;
      - da `Rec { on: true, path, tool }`.
    - `stop(&mut self) -> Option<Result<Event, String>>`:
      - `None` si no graba;
      - `pidfile::signal(pid, "INT")`, espera hasta `stop_wait` con `try_wait` y, si sigue, `kill`;
      - `pidfile::clear`;
      - `Ok(Rec { on: false, path, tool })` si el archivo existe y no está vacío;
      - si no, `Err("la grabación no quedó guardada")`.
    - `poll(&mut self) -> Option<Result<Event, String>>`: si el programa murió solo, da `Err(<stderr>, o "<tool> se cerró")`.
    - `Drop` llama a `stop`.
  - `worker` (completo):
    - Al arrancar: `reap(path(env,"rec"), &["wf-recorder","gpu-screen-reco"], "INT", 5 s)`. `comm` tiene como mucho 15 letras.
    - Bucle con `recv_timeout(500 ms)`:

      | Llega | Hace |
      |---|---|
      | `Start` | `start` y emite el resultado |
      | `Stop` | `stop` y emite el resultado; sin grabación, `Rec{on:false, path:"", tool:""}` |
      | nada (timeout) | `poll` |
      | canal suelto | `stop`, emite y termina |

    - Todo `Err(msg)` se emite como `Error { msg }` y después `Rec { on: false, path: "", tool }`.
    - Sin programas: "no está instalado wf-recorder ni gpu-screen-recorder".
    - Pánico por mensaje: "falló la grabación: <texto>".
- Produces (`Ctl.qml`):
  - `toggleRec()`:
    - grabando: `rec = 0` y `Core.record(false, "", "")`;
    - si no: `rec = Date.now()` y `Core.record(true, Panels.focusedScreen(), Dirs.recFile(new Date()))`.
  - Con `Connections` sobre `Core.recChanged`:
    - si `Core.rec.on` y `rec === 0`, `rec = Date.now()`;
    - si `!on`, `rec = 0` y, si `path !== ''`, `Notifs.push({id:'smooty', appName:'Smooty', summary:'Grabación guardada', body: D.relHome(Dirs.recordings, Config.home), symbol:'videocam'}, null)`.

- [ ] **Step 1: Tests unitarios que fallan** (`rec.rs`). Los scripts de mentira van en un `tempdir`:
  - `pick_prefers_gpu_screen_recorder`
  - `argv_both_tools`: con y sin `output`.
  - `missing_tools_is_error`: el mensaje contiene `"wf-recorder"`.
  - `stop_sends_int_and_keeps_file`: un `wf-recorder` de mentira hace `trap 'echo listo > "$f"; exit 0' INT` (con `f` sacado de `-f`) y espera. `stop` da `Ok(Rec{on:false, path})` y el archivo dice `listo`.
  - `stop_kills_after_wait`: con un script que ignora `INT`, `Recorder::new(300 ms)` termina antes de 1 s y da `Err("la grabación no quedó guardada")`.
  - `died_on_its_own_is_reported`: un script que escribe `sin salida` en stderr y sale a los 500 ms. `poll` da un `Err` que contiene `"sin salida"`.
  - `start_twice_keeps_one`
- [ ] **Step 2:** `cargo test rec`. Esperado: FAIL.
- [ ] **Step 3: Implementar `rec.rs`.**
- [ ] **Step 4: Integración** (`core/tests/rec.rs`, con `mod common;` y el `wf-recorder` de mentira en el `PATH` de `env`):
  - `start_and_stop_through_serve`: `{"cmd":"rec","on":true,"output":"DP-1","path":"<tmp>/v/a.mp4"}` da `{"ev":"rec","on":true,…,"tool":"wf-recorder"}`. `{"cmd":"rec","on":false}` da `on:false` con ese `path`.
  - `eof_finalizes_recording`: se arranca y se cierra la entrada sin parar. Cuando `serve` termina, el archivo dice `listo`.
- [ ] **Step 5: Test de QML** (`tst_rec.qml`, con `Config.leido`):
  - `test_toggle_sends_rec`: `Ctl.toggleRec()` manda `rec` con `on:true`, `output` = `Panels.focusedScreen()` y un `path` que empieza con `/home/prueba/Videos/Recordings/Recording ` y termina en `.mp4`. `Ctl.rec` no es 0.
  - `test_saved_notice`: el evento `{"ev":"rec","on":false,"path":"/x/a.mp4","tool":"wf-recorder"}` deja `Ctl.rec === 0` y, en `Notifs.list[0]`, el título "Grabación guardada" y el cuerpo "Videos/Recordings".
  - `test_failure_resets_without_notice`: un `error` y después `rec` off con `path ""` dejan `Ctl.rec === 0` y no suman avisos.
- [ ] **Step 6:**
  - `cargo test && cargo clippy --all-targets -- -D warnings`;
  - `qmltestrunner … -input shell/tests/tst_rec.qml` y también `tst_bar.qml` (el clic en Rec sigue dejando `Ctl.rec === 0`);
  - `bash shell/tests/lint.sh`.

  Esperado: todo pasa.
- [ ] **Step 7: Commit:** `git commit -m "Grabar de verdad con gpu-screen-recorder o wf-recorder" -- core shell/core/Ctl.qml shell/tests/tst_rec.qml`

### Task 5: Lanzador con calculadora (ola B)

**Files:** `shell/panels/{launcher.js,Launcher.qml}`, `shell/tests/{launcher.test.mjs,tst_launcher.qml}`

**Interfaces:**
- Consumes: `tools.js` (`nrm`, `step`), `Field`, `ListItem` (`source`, `fit`, `textSize`), `Empty`, `DesktopEntries`, `Quickshell.iconPath` y `Quickshell.execDetached`.
- Produces (`launcher.js`, con `.import "tools.js" as T`):
  - `calc(s)`: el `calc()` del prototipo, **igual**. Saca los espacios, cambia `,` por `.` y tira una excepción si no entiende.
  - `fmt(v)`, como `toLocaleString('es-AR', {maximumFractionDigits: 8})`:
    - redondea con `toFixed(8)` y saca los ceros del final;
    - agrupa la parte entera con `.` de a 3 y usa `,` como separador decimal;
    - nunca da `-0`;
    - con `|v| ≥ 1e21`, da `String(v)`.
  - `apps(values) -> [{name, generic, keys, icon, terminal, entry}]`: sin las de `noDisplay`, y ordenadas por `nrm(name)`.
  - `hits(list, q) -> {hits, empty}`. Cada hit es `{t, i, s, c, icon, entry}`.
    - Si `q[0] === '='`:
      - `[{t: fmt(calc(q.slice(1))), i:'calculate', s:'Enter copia el resultado', c:1}]`;
      - si `calc` falla, `hits` vacío y `empty` "Escribí una cuenta, por ejemplo =(12+8)*3".
    - Si no:
      - filtra por `nrm(name + ' ' + generic + ' ' + keys.join(' ')).includes(nrm(q))`;
      - ordena primero los que empiezan con `nrm(q)` (orden estable);
      - corta en 6;
      - cada hit lleva `t:name`, `i:'apps'`, `s:generic`, `icon` y `entry`;
      - `empty`: "Ninguna app coincide.".
  - `terminalCommand(command) -> argv`: `['sh', '-c', 'exec "${TERMINAL:-kitty}" -e "$@"', 'sh'].concat(command)`.
- Produces (`Launcher.qml`), como `run()` y `runL()`:
  - Raíz `Column` con `property var panel`.
  - Un `Field` con el ícono `search` y el texto de ejemplo "Buscar apps, o = para calcular". Toma el foco con `forceActiveFocus()` en `Component.onCompleted`.
  - La lista (`.list`, separación .2) con un `ListItem` por hit:
    - `selected` en `sel`;
    - `icon: i`;
    - `source`: `Quickshell.iconPath(icon, true)`, con `fit: true`;
    - `textSize`: 1.5 si `c`;
    - `trailing: s`.
  - Sin hits, un `Empty` con `empty`.
  - Teclado y clic:

    | Tecla | Qué hace |
    |---|---|
    | escribir | `sel = 0` |
    | ↓ / ↑ | `sel = T.step(sel, hits.length, ±1)` |
    | Enter (el `accepted` del `Field`) | `pick(sel)` |
    | clic en una fila | `pick(i)` |
    | Esc | cierra (ya lo hace `PanelHost`) |

  - `pick(i)`:
    - una cuenta: `Quickshell.execDetached(["wl-copy", "--", t])`;
    - una app de terminal: `Quickshell.execDetached(L.terminalCommand(entry.command))`;
    - cualquier otra app: `entry.execute()`;
    - después, `panel.close()`.

- [ ] **Step 1: Tests de Node que fallan** (`launcher.test.mjs`):
  - `calc_matches_prototype`. Se carga el `calc` del prototipo con una regex y se compara con el nuestro en:
    - `(12+8)*3` = 60;
    - `2^3^2` = 512;
    - `-2^2` = −4;
    - `1,5*2` = 3;
    - `10%4` = 2;
    - `.5+.5` = 1;
    - `3 4` = 34.
  - `calc_rejects`: `''`, `'2+'`, `'(1'`, `'1/0'`, `'a'` y `'2**3'` tiran.
  - `fmt_matches_intl`: para 60, 0.1+0.2, 1/3, 2/3, 1234567.891, −2.5, 1e15 y 123456789.123456789, `fmt(v) === v.toLocaleString('es-AR', {maximumFractionDigits: 8})`. Además, `fmt(-1e-9) === '0'`.
  - `apps_filter_sort_and_hide`: `noDisplay` queda afuera y el orden es alfabético.
  - `hits_prefix_first_and_six`: con 8 apps que contienen "a", da 6. Con `q 'ma'`, "Mapas" va antes que "Cámara", aunque la C va antes en el alfabeto.
  - `hits_accents`: `'codigo'` encuentra "Código".
  - `hits_calc_and_error`: `'=2+2'` da `t '4'` y `c 1`; `'=2+'` da `hits []` y el `empty` de la cuenta; `'zzz'` da "Ninguna app coincide.".
  - `terminal_command`
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4: Test de QML** (`tst_launcher.qml`). `DesktopEntries.applications.values` tiene 3 apps de mentira con `execute()`, que cuenta, y una con `runInTerminal` y `command: ['btop']`. El `panel` de mentira cuenta los cierres.
  - `test_field_has_focus`
  - `test_arrows_wrap_and_enter_launches`: ↑ desde 0 elige la última. Enter llama a su `execute` una vez y cierra.
  - `test_terminal_app_uses_terminal`: el último de `Quickshell.ejecutado` es `terminalCommand(['btop'])`.
  - `test_calc_copies`: escribir `=2+2` muestra "4". Enter deja `["wl-copy","--","4"]` al final de `Quickshell.ejecutado` y cierra.
  - `test_empty_texts`
- [ ] **Step 5:** `qmltestrunner … -input shell/tests/tst_launcher.qml`, `node --test …` y `lint.sh`. Esperado: todo pasa.
- [ ] **Step 6: Commit:** `git commit -m "Lanzador con calculadora" -- shell/panels shell/tests`

### Task 6: Panel del portapapeles (ola B)

**Files:** `shell/panels/{clip.js,Clip.qml,ClipRow.qml}`, `shell/tests/{clip.test.mjs,tst_clip.qml}`

**Interfaces:**
- Consumes: `Core.{clip,watch,unwatch,clipCopy,clipDelete,clipPin}` (Tarea 2), con la forma de `Event::Clip` (Tarea 1); `tools.js`, `Head`, `Field`, `Btn`, `IconCircle`, `Label` y `Empty`.
- Produces (`clip.js`, con `.import "tools.js" as T`):
  - `MAX = 7`
  - `look(item) -> {icon, swatch, label, sub}`:

    | Entrada | `icon` | `swatch` | `label` | `sub` |
    |---|---|---|---|---|
    | imagen | `image` | | `Imagen, W × H`, de `info` (sin medidas: `Imagen`) | `Imagen` |
    | texto `/^#[0-9a-f]{6}$/i` | `''` | el texto | el texto | `Color` |
    | texto `/^(https?|ftp):\/\/\S+$/` | `link` | | el texto | `Enlace` |
    | otro texto | `content_copy` | | el texto | `Texto` |

  - `rows(clip, q) -> [{id, pinned, label, sub, icon, swatch, image}]`:
    - los fijados (`pinned: true`) primero, después el historial;
    - filtra por `T.nrm(label).includes(T.nrm(q))`;
    - corta en `MAX`.
  - `url(path)`: `'file://'` más cada parte de la ruta con `encodeURIComponent`. Vacía si no hay ruta.
- Produces (`ClipRow.qml`, como el `.it` de `clipL()`):
  - Grilla `2.6 | 1fr | auto` con .8 de separación, y relleno .45 .3 .45 .6 (el derecho más chico).
  - `IconCircle`:
    - `color` = `swatch` si hay;
    - `source` = `url(image)`;
    - si no, `icon`.
  - El texto, cortado, y debajo `sub` en dim .86.
  - Un `Btn` cuadrado con `keep`, `kind 'p'` si está fijado, que emite `pin()`.
  - `selected` como `ListItem`: pric/onpric y radio 1·rk. Con el puntero encima, s2.
  - El clic en la fila emite `clicked()`.
- Produces (`Clip.qml`), como `clip()`:
  - `Head` "Portapapeles".
  - `Field` con el ícono `search` y el texto de ejemplo "Buscar en el historial". Toma el foco al crearse.
  - La lista de `ClipRow`, con .2 de separación.
  - Textos vacíos:
    - con `Core.clip === null`, nada;
    - con `available === false`, "Para tener historial hace falta cliphist.";
    - si no coincide nada, "Nada copiado coincide.".
  - Mira `clip` mientras existe (`Core.watch("clip")` al crearse, `unwatch` al destruirse).
  - Teclas:

    | Tecla | Qué hace |
    |---|---|
    | ↑ ↓ | como el lanzador |
    | Enter, o clic en una fila | `Core.clipCopy(id, pinned)` y `panel.close()` |
    | Supr | `Core.clipDelete(id, pinned)` |
    | botón `keep` | `Core.clipPin(id, pinned)` |

- [ ] **Step 1: Tests de Node que fallan** (`clip.test.mjs`):
  - `look_kinds`: los 4 casos de la tabla; `info "png 1920x1080"` da `Imagen, 1920 × 1080`.
  - `rows_pins_first_filter_and_cap`: con 2 fijados y 9 entradas, sin búsqueda da 7, con las 2 primeras `pinned`. `q 'CAFE'` encuentra "café".
  - `url_encodes`: `/run/user/1000/smooty/clip/3.png` da `file:///run/user/1000/smooty/clip/3.png`, y una ruta con espacio la codifica.
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4: Test de QML** (`tst_clip.qml`). Los eventos se inyectan con `Stub.proceso.stdout.read`:
  - Al crearse manda `{"cmd":"watch","source":"clip"}`, y al destruirse, `unwatch`.
  - Con `available:false` muestra el texto de cliphist.
  - Con un fijado y 2 entradas muestra 3 `ClipRow`, y el primero tiene el botón en `p`.
  - ↓ y Enter mandan `clip_copy` con el id de la segunda fila y cierran.
  - Supr manda `clip_delete`.
  - El botón manda `clip_pin` con `pinned:true` en el fijado.
  - Escribir algo que no está muestra "Nada copiado coincide.".
- [ ] **Step 5:** `qmltestrunner … -input shell/tests/tst_clip.qml`, `node --test …` y `lint.sh`. Esperado: todo pasa.
- [ ] **Step 6: Commit:** `git commit -m "Panel del portapapeles" -- shell/panels shell/tests`

### Task 7: Captura de área y de pantalla (ola B)

**Files:** `shell/core/Shot.qml` (reemplaza al stub), `shell/overlays/{shot.js,ShotArea.qml,ShotOverlay.qml}` (`ShotOverlay` reemplaza al stub), `shell/tests/{shot.test.mjs,tst_shot.qml}`

**Interfaces:**
- Consumes:
  - de la Tarea 2: `Shot` (API), `Dirs.{shotFile,pictures}`, `dirs.js relHome`, `Panels.{close,current,focusedScreen}`, `Ctl.locked`, `Notifs.push` con `symbol`, `Quickshell.screens` y los stubs de `Process` y `StdioCollector`;
  - `Motion.still` y `Theme`.
- Produces (`shot.js`):
  - `rect(a, b) -> {x, y, w, h}`: `x = min`, `y = min`, `w = |Δx|` y `h = |Δy|`.
  - `valid(r)`: `r.w >= 8 && r.h >= 8`. El prototipo descarta lo menor a 8.
  - `label(r)`: `Math.round(w) + ' × ' + Math.round(h)`.
  - `geometry(screen, r)`: `(screen.x + round(r.x)) + ',' + (screen.y + round(r.y)) + ' ' + round(w) + 'x' + round(h)`.
  - `SCRIPT = 'mkdir -p "$1" && grim "$3" "$4" "$2" && wl-copy -t image/png < "$2" >/dev/null 2>&1'`
  - `command(flag, value, file, dir) -> ['sh', '-c', SCRIPT, 'sh', dir, file, flag, value]`. `flag` es `-g` o `-o`.
  - `DELAY = 150` y `DELAY_PANEL = 600`.
  - `failBody(stderr)`: la última línea no vacía, o "Revisá que estén instalados grim y wl-clipboard.".
- Produces (`Shot.qml`):
  - `area()` y `cancel()`, como el stub.
  - `capture(screenName, x, y, w, h)`. Las coordenadas son del monitor.
    1. Si `busy` o no es `valid`, no hace nada.
    2. Pone `selecting = false` y `busy = true`.
    3. A los `DELAY` ms corre un `Process` con `command('-g', geometry(screen, r), Dirs.shotFile(new Date()), Dirs.shots)`. El monitor sale de `Quickshell.screens` por nombre.
  - `screen()`: con el monitor con foco y `-o <nombre>`. Si `Panels.current !== ''`, primero `Panels.close()` y espera `DELAY_PANEL`.
  - Al terminar el `Process` (`exited`):

    | Código | Qué hace |
    |---|---|
    | 0 | `flashed(screenName)` y el aviso "Captura copiada" |
    | otro | el aviso "No se pudo hacer la captura" |

    - "Captura copiada" lleva el cuerpo `label + ', también en ' + relHome(Dirs.shots, Config.home)` y `symbol` `screenshot_region` (área) o `screenshot_monitor` (pantalla). En pantalla, la medida es la del monitor.
    - "No se pudo hacer la captura" lleva el cuerpo `failBody(stderr)` y `symbol` `broken_image`. El stderr se junta con un `StdioCollector`. Si en la PC llega vacío por el orden de las señales, el cuerpo es el de `failBody('')`, y está bien.
    - Después, `busy = false`.
  - Con `Ctl.locked`, `area()` y `screen()` no hacen nada.
- Produces (`ShotArea.qml`, un `Item` sin Quickshell, que se puede probar):
  - Props: `active`. Señales: `chosen(real x, real y, real w, real h)` y `cancelled()`.
  - Sin selección:
    - fondo `#77000000` (el `#0007` del prototipo);
    - centrado, "Arrastrá para elegir un área. Esc cancela.", con relleno .8 1.3, radio 2, fondo `Theme.surface` y peso 650.
  - Arrastrando:
    - sin fondo;
    - un `Rectangle` con borde de `max(width, height)` en `#77000000` y radio `.6em + ese borde`, que oscurece afuera con la esquina redonda, como `box-shadow 0 0 0 200vmax`;
    - otro `Rectangle` con borde de 2.5 px en `Theme.pri` y radio .6em;
    - la medida (`label`) abajo a la derecha, a .4: relleno .15 .6, radio 1, pri/onpri, .86 peso 700 y números tabulares.
  - Al soltar:
    - con un `rect` válido, `chosen`;
    - si no, vuelve a la vista sin selección y sigue activa.
  - Esc da `cancelled`. El cursor es `Qt.CrossCursor`.
- Produces (`ShotOverlay.qml`):
  - `PanelWindow` en la capa `WlrLayer.Overlay`, con `namespace "smooty-captura"`, anclada a los 4 bordes, `ExclusionMode.Ignore` y transparente.
  - `visible: Shot.selecting || flashing`.
  - `keyboardFocus`: `Exclusive` mientras `Shot.selecting`; si no, `None`.
  - Mientras destella, `mask: Region {}`.
  - `ShotArea { active: Shot.selecting }`:
    - `onChosen` → `Shot.capture(screen.name, …)`;
    - `onCancelled` → `Shot.cancel()`.
  - Con `Shot.flashed` de este monitor: un `Rectangle` blanco con opacidad de .6 a 0 en 300 ms, lineal. Con `Motion.still`, no se muestra.

- [ ] **Step 1: Tests de Node que fallan** (`shot.test.mjs`):
  - `rect_from_any_corner`
  - `valid_needs_eight`: 8 × 8 vale; 7 × 100 no.
  - `label_rounds`: 300.4 × 199.6 da `300 × 200`.
  - `geometry_adds_screen_offset`: el monitor `{x:1920, y:0}` con `{x:100, y:50, w:300, h:200}` da `2020,50 300x200`.
  - `command_shape`: la lista exacta, con `SCRIPT`.
  - `fail_body_last_line`
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4: Test de QML** (`tst_shot.qml`). `Quickshell.screens = [{name:'DP-1', x:1920, y:0, width:2560, height:1440}]` y `Config.leido`.
  - `test_drag_chooses`: en un `ShotArea` de 800 × 600, arrastrar de (100, 100) a (400, 300) emite `chosen(100, 100, 300, 200)`, y la medida mostraba `300 × 200`.
  - `test_small_drag_does_not_choose`: 5 px no emite, y vuelve el texto de ayuda.
  - `test_escape_cancels`
  - `test_capture_runs_after_delay`: `Shot.capture('DP-1', 100, 50, 300, 200)` pone `selecting` en false.
    - antes de 150 ms no hay ningún `Process` de `sh` corriendo;
    - después, el `Process` de `Shot` (con `objectName "captura"`, buscado en `Stub.procesos`) está corriendo, con `command[7] === '2020,50 300x200'` y un `command[5]` que empieza con `/home/prueba/Pictures/Screenshots/Captura `.
  - `test_success_notice_and_flash`: `exited(0, 0)` emite `flashed('DP-1')`, y `Notifs.list[0]` tiene el título "Captura copiada" y el cuerpo "300 × 200, también en Pictures/Screenshots".
  - `test_failure_notice`: con el stderr en `"grim: no output\n"` y `exited(1, 0)`, el aviso es "No se pudo hacer la captura" con el cuerpo `grim: no output`, y no hay destello.
  - `test_locked_ignores`
- [ ] **Step 5:** `qmltestrunner … -input shell/tests/tst_shot.qml`, `node --test …` y `lint.sh`. Esperado: todo pasa.
- [ ] **Step 6: Commit:** `git commit -m "Captura de área y de pantalla" -- shell/core/Shot.qml shell/overlays shell/tests`

### Task 8: Pantalla de bloqueo (ola B)

**Files:** `shell/overlays/{lock.js,LockState.qml,LockView.qml,LockBlur.qml,Lock.qml}` (`Lock.qml` reemplaza al stub), `shell/tests/{lock.test.mjs,tst_lock.qml}`

**Interfaces:**
- Consumes:
  - `Ctl.locked` (Tarea 2) y los stubs de `WlSessionLock` y `PamContext`;
  - `Blob`, `Btn` y `Label`;
  - `B.clock` y `B.nextTick` (`bar.js`), `dateLong` (`panels/dash.js`) y `K.wallpaperPath` (`core.js`);
  - `Ease` y `Motion.still`.
- Produces (`lock.js`):
  - `MAX = 24`
  - `grow(shapes, len) -> shapes`: es `keys()` del prototipo. Corta la lista a `len`. Mientras sea más corta, agrega `(i·3 + len) % 7`, con `i` = el largo actual. Lo que ya estaba no cambia.
  - `tone(i)`: `'ter'` si `i % 3 === 1`; si no, `'pri'`.
  - `bigSize(w, em) = clamp(5·em, .16·w, 11·em)`
  - `SHAKE = [-1.2, 1, -.5, 0]`: em a los 25, 50, 75 y 100 % de 400 ms.
  - `edit(pw, key, text) -> pw`:

    | Tecla | Resultado |
    |---|---|
    | `'back'` | saca el último carácter |
    | `'clear'` | `''` |
    | `'text'` | suma `text` sin caracteres de control y corta en `MAX` |

- Produces (`LockState.qml`, un `QtObject` sin Wayland):
  - `pw`, `shapes`, `busy`, `msg` y `bad` (cuenta los intentos fallidos);
  - `signal unlocked`;
  - `type(text)`, `back()`, `clear()`, `submit()` y `reset()`.
  - Adentro, `PamContext { objectName: "pam" }`.
  - Las teclas no hacen nada mientras `busy`.
  - `submit()`: si `pw` está vacía o `busy`, nada. Si no, `busy = true`, `msg = ''` y `pam.start()`.
  - `onPamMessage`:
    - si `responseRequired`, `respond(pw)`;
    - si `messageIsError`, `msg = message`.
  - `onCompleted(result)`:
    - con `PamResult.Success`, emite `unlocked` y nada más;
    - con cualquier otro: `busy = false`, `bad++`, `pw = ''` y, a los 350 ms, `shapes = grow(shapes, 0)`. Si no hubo mensaje de error, `msg` queda vacío.
- Produces (`LockView.qml`, un `FocusScope` con `property var state` y `property bool leaving`), como `#lock`:
  - **Fondo:**
    - una `Image` con `K.wallpaperPath(...)` en `PreserveAspectCrop`;
    - encima, `LockBlur.qml` (`MultiEffect`, `blur 1`, `blurMax 64`) cargado con `Loader`;
    - encima, `Theme.surface` con alfa .62.
  - **Columna centrada** con 1.6 de separación:
    - la hora: `bigSize(width)`, peso 800, interletra −.03 em, alto de línea .95, `Theme.pri` y números tabulares. Texto `B.clock(d, {…c, segundos:'no'}).time`, que se actualiza con `B.nextTick`;
    - la fecha: `dateLong(d)`, 1.3 em, peso 650;
    - `#keys`: un `Flow` centrado con .45 de separación, alto mínimo 3.2 y ancho máximo .9·ancho. Lleva un `Blob` de 2.8 em por forma (`n = shapes[i]`, color `Theme[tone(i)]`), con `pop` (escala de 0 a 1 y giro de −90 a 0 con `Ease sp`) al aparecer;
    - `msg` en dim, visible si no está vacío;
    - `Btn { kind: "t"; text: "Desbloquear" }`, que llama a `submit()`.
  - **Teclado** (`Keys.onPressed`):

    | Tecla | Llama a |
    |---|---|
    | texto imprimible sin Ctrl ni Alt | `type(event.text)` |
    | Backspace | `back()` |
    | Enter o Return | `submit()` |
    | Esc | `clear()` |

  - **Temblor.** Cuando cambia `bad`, `#keys` se mueve con `SHAKE` en 400 ms (cada tramo con `Easing.Bezier [.25,.1,.25,1,1,1]`, la `ease` de CSS).
  - **Entrada:** opacidad de 0 a 1 en 300 ms y escala de 1.08 a 1 con `Ease sp`.
  - **Salida** (`leaving`): opacidad a 0 en 300 ms.
  - Con `Motion.still`, todo salta.
- Produces (`Lock.qml`):
  - `Scope` con un `LockState { id: st }`.
  - `WlSessionLock { locked: Ctl.locked }`, con `WlSessionLockSurface { color: Theme.surface; LockView { anchors.fill: parent; state: st; leaving: lock.leaving; focus: true } }`.
  - `st.onUnlocked`: `leaving = true` y, a los 300 ms (0 con `still`), `Ctl.locked = false`, `leaving = false` y `st.reset()`.

- [ ] **Step 1: Tests de Node que fallan** (`lock.test.mjs`):
  - `grow_matches_prototype`: tipeando de a uno hasta 4 da `[1, 5, 2, 6]`, porque `(4i + 1) % 7`. `grow([1,5,2,6], 2)` da `[1, 5]`. `grow([], 3)` de una vez da `[3, 6, 2]`.
  - `tone_every_third`
  - `big_size_clamps`: con `em 16`, 400 → 80, 1000 → 160 y 2000 → 176.
  - `edit_caps_and_controls`: 30 letras dan 24; `'\u0007'` no suma nada.
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4: Test de QML** (`tst_lock.qml`). Un `LockView` de 1200 × 800 con su `LockState`, y `pam` = el hijo `"pam"`.
  - `test_typing_draws_shapes`: `abc` deja `pw === 'abc'` y 3 `Blob`. Backspace deja 2. Esc deja 0.
  - `test_empty_enter_does_nothing`: `pam.arranques === 0`.
  - `test_only_success_unlocks`:
    - `abc` y Enter: `arranques` vale 1;
    - con `responseRequired = true` y `pamMessage()`, `respuestas` es `['abc']`;
    - `completed(PamResult.Success)` emite `unlocked` (con `SignalSpy`).
  - `test_wrong_password_shakes_and_stays_locked`: `completed(PamResult.Failed)` no emite `unlocked`, deja `pw === ''` y suma 1 a `bad`. Las formas siguen a los 100 ms y no están a los 500 ms. La animación de temblor estaba corriendo.
  - `test_pam_error_shows_message`: con `messageIsError`, el mensaje "Cuenta bloqueada" y `completed(PamResult.MaxTries)`, se ve el texto y no hay `unlocked`.
  - `test_typing_while_checking_is_ignored`: con `busy`, `x` no cambia `pw`.
  - `test_no_demo_text`: no hay ningún texto que contenga "Demo", y hay un `Btn` "Desbloquear".
  - `test_lock_follows_ctl`: un `Lock {}` con `Ctl.lock()` deja el `WlSessionLock` del stub con `locked` en true.
- [ ] **Step 5:** `qmltestrunner … -input shell/tests/tst_lock.qml`, `node --test …` y `lint.sh`. Esperado: todo pasa y la salida queda limpia. Si `MultiEffect` no carga en Qt 6.4, no avisa nada.
- [ ] **Step 6: Commit:** `git commit -m "Pantalla de bloqueo con PAM" -- shell/overlays shell/tests`

---

### Task 9: README y verificación (ola C)

**Files:** `README.md`

- [ ] **Step 1: README.md.** Agregar:
  - **Atajos de ejemplo** para los 4 compositores, con `qs -c smooty ipc call …`. Desde la etapa 4 los escribe Smooty.

    | Atajo | Llamada |
    |---|---|
    | Super+Espacio | `panel toggle run` |
    | Super+V | `panel toggle clip` |
    | Super+Mayús+S | `shot area` |
    | Mayús+Impr | `shot screen` |
    | Super+Impr | `rec toggle` |
    | Super+L | `lock lock` |

  - **Dependencias:**
    - `grim`, `wl-clipboard` y `cliphist`;
    - `gpu-screen-recorder` o `wf-recorder`;
    - PAM con `/etc/pam.d/login`.

    Si falta alguno, qué pasa.
  - **Portapapeles:**
    - Smooty arranca su propio `wl-paste --watch cliphist store`; uno de la persona no molesta;
    - los fijados están en `~/.config/smooty/pinned/`.
  - **Carpetas** de capturas y grabaciones: salen de `user-dirs.dirs`.
  - **Qué mirar en la PC**, en cada compositor:
    - que el lanzador y el portapapeles reciban el teclado enseguida (`Exclusive`);
    - que la capa de captura no salga en la imagen (150 ms) y que las coordenadas den bien con escala distinta de 1 y con varios monitores;
    - el bloqueo en Mango;
    - que el mp4 se reproduzca después de parar y después de cerrar la shell grabando;
    - los formatos de `cliphist list` y de la vista previa;
    - las opciones de `wf-recorder` y de `gpu-screen-recorder`.
  - **Qué falta:** la etapa 4, con el bloqueo por inactividad (`IdleMonitor`), el `Lock` de logind (`loginctl lock-session` y bloquear al suspender), la terminal de Apps para las apps de terminal y el audio al grabar.
- [ ] **Step 2: Verificación completa.** Corré:
  - `cd core && cargo test && cargo clippy --all-targets -- -D warnings`, 3 veces seguidas, por los tests con tiempos;
  - `node --test shell/tests/*.test.mjs`;
  - `bash shell/tests/lint.sh`;
  - `qmltestrunner` sobre cada `shell/tests/tst_*.qml`.

  Esperado: todo en verde y sin `QWARN` ni warnings. Si algo falla, se corrige en el archivo de la tarea que lo dueña y se dice en el reporte.
- [ ] **Step 3: Commit:** `git commit -m "README de la etapa 3" -- README.md`. El push lo hace el controlador.
