# Smooty, etapa 1 (base): plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** La base de Smooty: el núcleo en Rust que detecta Hyprland, Niri, Sway o Mango y entrega espacios, ventana activa y colores del fondo; y la shell QML con la barra de islas en cada monitor, el resorte del prototipo, el fondo y `config.json`.

**Architecture:** `core/` es un binario Rust (`smooty-core`) con un adaptador por compositor que traduce todo a un modelo común. La shell (`shell/`, Quickshell) lo arranca como proceso hijo y hablan con una línea JSON por mensaje. La lógica pura de la shell (resorte, formas, configuración) vive en archivos `.js` que se prueban con Node; los componentes QML se revisan con `qmllint` y, si no importan Quickshell, con `qmltestrunner`.

**Tech Stack:** Rust (edition 2024; `serde`, `serde_json`, `image`; `tempfile` para tests), Quickshell + QML (Qt 6), Node 22 (`node:test`) para la lógica JS, Playwright/Chromium (ya instalado) para generar los fondos.

**Spec:** `docs/superpowers/specs/2026-12-23-smooty-design.md`. Referencia visual y de valores: `docs/prototipo/smooty.html` (Tarea 1 lo copia del artefacto).

## Global Constraints

- La interfaz está en español rioplatense, con los textos **copiados del prototipo**.
- Valores, tiempos, radios, fórmulas y claves salen del prototipo, sin reinventarlos.
- No se copia ni se adapta código de Serpantinum ni de `serpantinum-core`. Los formatos de los protocolos son públicos: se pueden usar, pero el código se escribe desde cero.
- Licencia MIT.
- En la etapa 1, Smooty escribe solo dentro de `~/.config/smooty/` (desde la etapa 4 también genera la configuración del compositor, con copia de respaldo).
- Con "Movimiento reducido" (`calma: 'si'`) todo salta al valor final.
- La onda, el ecualizador y las lecturas del sistema solo corren mientras se ven.
- Rust estable ≥ 1.88, sin `unsafe` y sin dependencias más allá de las listadas.
- Este contenedor no tiene Wayland: la shell no se ejecuta acá. La verificación visual la hace la persona en su PC.

## Review Focus

1. **El compositor se reinicia o su socket desaparece:** el núcleo emite `error`, reintenta cada 1 s y vuelve a emitir el estado. La shell conserva el último estado mientras tanto. → Tarea 9, `serve_reconnects_when_socket_closes`.
2. **Se corre fuera de los 4 compositores** (KDE, una sesión anidada): el núcleo emite `{"ev":"compositor","name":"unknown"}` y no muere. La isla de espacios se oculta. → Tarea 1, `detect_none`; Tarea 9, `serve_unknown_compositor`.
3. **`config.json` roto o editado a mano** (JSON inválido, módulos desconocidos o repetidos, zonas vacías): cada clave inválida vuelve a su valor por defecto. → Tarea 7, `sanitize_*`.
4. **Fondo gris, muy chico o ilegible:** `extract` devuelve `[(270, 0.006)]` y la paleta sale gris. Una imagen ilegible da un `error` y no tira el núcleo. → Tarea 6, `extract_gray_falls_back`; Tarea 9, `palette_unreadable_image`.
5. **Dos monitores con espacios en ambos:** cada barra muestra lo de su monitor (Niri, Mango), o la lista global con el activo de ese monitor (Hyprland, Sway). → fixtures de 2 monitores en las Tareas 2 a 5.

---

## Orden y paralelismo

| Ola | Tareas | Se pueden hacer en paralelo |
|---|---|---|
| A | 1 | no (define los tipos que usan todas) |
| B | 2, 3, 4, 5, 6, 7, 8 | **sí, las 7** (solo dependen de la Tarea 1) |
| C | 9, 10 | sí, las 2 |
| D | 11, 12 | sí, las 2 (dependen de la 10) |
| E | 13 | no |

## Estructura de archivos

```
LICENSE  README.md  .gitignore
docs/prototipo/smooty.html            copia del artefacto (referencia)
core/Cargo.toml
core/src/main.rs                      CLI: serve | detect | palette
core/src/proto.rs                     Event / Command (JSON por línea)
core/src/serve.rs                     bucle: adaptador + comandos
core/src/compositor/mod.rs            Kind, detect, Workspace, Output, Window, State, fill_numbered
core/src/compositor/{hyprland,sway,niri,mango}.rs
core/src/color.rs                     oklch, extract, palette
core/tests/fixtures/<compositor>/*.json
core/tests/serve.rs
shell/shell.qml
shell/core/{qmldir,Motion.qml,Spring.qml,Config.qml,Core.qml,Theme.qml,spring.js,shapes.js,config.js}
shell/bar/{Bar.qml,Island.qml,Tags.qml,Title.qml,Clock.qml,Music.qml,Status.qml,Bell.qml,Icon.qml,TagShape.qml}
shell/background/Wallpaper.qml
shell/assets/fondos/{cordillera,salar,quebrada,noche}.jpg
shell/tests/{run.mjs,spring.test.mjs,shapes.test.mjs,config.test.mjs,tst_spring.qml,lint.sh}
tools/fondos.mjs
```

---

### Task 1: Base del repo, prototipo y modelo común

**Files:**
- Create: `LICENSE` (MIT, titular "craozy"), `README.md` (qué es, estado y cómo correr los tests), `.gitignore` (`core/target/`)
- Create: `docs/prototipo/smooty.html`
- Create: `core/Cargo.toml`, `core/src/main.rs`, `core/src/proto.rs`, `core/src/compositor/mod.rs`

**Interfaces:**
- Produces (`core/src/compositor/mod.rs`):
  - `pub type Env = std::collections::BTreeMap<String, String>;`
  - `pub enum Kind { Hyprland, Niri, Sway, Mango }`, con `fn name(&self) -> &'static str` (`"hyprland"`, `"niri"`, `"sway"`, `"mango"`).
  - `pub fn detect(env: &Env) -> Option<Kind>`
  - `#[derive(Serialize, Clone, Debug, PartialEq, Default)] pub struct Workspace { pub id: String, pub index: u32, pub name: String, pub active: bool, pub occupied: bool }`
  - `pub struct Output { pub output: String, pub focused: bool, pub workspaces: Vec<Workspace> }` (mismos derives)
  - `pub struct Window { pub app_id: String, pub title: String }` (mismos derives)
  - `pub struct State { pub outputs: Vec<Output>, pub window: Option<Window> }` (mismos derives)
  - `pub fn fill_numbered(existing: &[Workspace], count: u32) -> Vec<Workspace>`
- Produces (`core/src/proto.rs`), serializados con `#[serde(tag = "ev", rename_all = "snake_case")]` y `#[serde(tag = "cmd", rename_all = "snake_case")]`:
  - `pub enum Event { Compositor { name: String }, Workspaces { outputs: Vec<Output> }, Window { app_id: String, title: String }, Palette { seeds: Vec<(f64, f64)>, colors: BTreeMap<String, String> }, Error { msg: String } }`
  - `pub enum Command { FocusWorkspace { id: String }, WorkspaceCount { n: u32 }, Palette { path: Option<String>, hue: f64, chroma: f64, seed: usize, style: String, dark: bool } }`

- [ ] **Step 1: Copiar el prototipo.** Leé el artefacto `https://claude.ai/artifact/XTbUcZfc4jyGKuU2F8vWvF` con `read_artifact` y guardá el HTML entero, sin cambios, en `docs/prototipo/smooty.html`. Verificá que tenga 533 líneas y que contenga `function adv(s,dt)` y `const DEF=`.
- [ ] **Step 2: Instalar las herramientas de QML.** Corré `apt-get install -y qt6-declarative-dev-tools qml6-module-qttest qml6-module-qtquick qml6-module-qtquick-shapes`. Esperado: `/usr/lib/qt6/bin/qmllint` y `/usr/lib/qt6/bin/qmltestrunner` existen.
- [ ] **Step 3: Escribir los tests que fallan** en `core/src/compositor/mod.rs` (`#[cfg(test)]`):

```rust
fn env(p: &[(&str, &str)]) -> Env { p.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() }
#[test] fn detect_by_socket_vars() {
    assert_eq!(detect(&env(&[("NIRI_SOCKET", "/r/niri.sock"), ("HYPRLAND_INSTANCE_SIGNATURE", "x")])), Some(Kind::Niri));
    assert_eq!(detect(&env(&[("MANGO_INSTANCE_SIGNATURE", "/r/mango.sock")])), Some(Kind::Mango));
    assert_eq!(detect(&env(&[("SWAYSOCK", "/r/sway.sock")])), Some(Kind::Sway));
    assert_eq!(detect(&env(&[("HYPRLAND_INSTANCE_SIGNATURE", "abc")])), Some(Kind::Hyprland));
}
#[test] fn detect_by_desktop_name() {
    assert_eq!(detect(&env(&[("XDG_CURRENT_DESKTOP", "Hyprland")])), Some(Kind::Hyprland));
    assert_eq!(detect(&env(&[("XDG_CURRENT_DESKTOP", "sway:wlroots")])), Some(Kind::Sway));
}
#[test] fn detect_none() { assert_eq!(detect(&env(&[("XDG_CURRENT_DESKTOP", "KDE")])), None); }
#[test] fn fill_numbered_adds_missing_and_keeps_high_occupied() {
    let ws = |i: u32, a, o| Workspace { id: i.to_string(), index: i, name: i.to_string(), active: a, occupied: o };
    let got = fill_numbered(&[ws(2, true, true), ws(7, false, true), ws(9, false, false)], 5);
    assert_eq!(got.iter().map(|w| w.index).collect::<Vec<_>>(), vec![1, 2, 3, 4, 5, 7]);
    assert!(got[1].active && got[1].occupied && !got[0].occupied);
}
```

- [ ] **Step 4: Verificar que fallan:** `cd core && cargo test`. Esperado: error de compilación (faltan `detect` y `fill_numbered`).
- [ ] **Step 5: Implementar** `detect` y `fill_numbered`, más `Cargo.toml` (paquete `smooty-core`, edition 2024, licencia MIT; deps `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`, `image = { version = "0.25", default-features = false, features = ["jpeg","png","webp"] }`; dev-dep `tempfile = "3"`). También `proto.rs` y un `main.rs` que por ahora solo implemente `detect`: imprime `{"name":"<kind>"}` o `{"name":"unknown"}`.
  - **Orden de `detect`:** `NIRI_SOCKET`, `MANGO_INSTANCE_SIGNATURE`, `SWAYSOCK`, `HYPRLAND_INSTANCE_SIGNATURE`. Si no hay ninguno, `XDG_CURRENT_DESKTOP` en minúsculas (y si falta, `DESKTOP_SESSION`), buscando `niri`, `mango`, `sway` o `hyprland` en ese orden. Una variable vacía cuenta como ausente.
  - **`fill_numbered`:** los índices 1..=count (los que no existen salen `active: false, occupied: false`, con id y nombre igual al número), más los existentes con índice > count que estén ocupados o activos, ordenados por índice.
- [ ] **Step 6: Verificar:** `cd core && cargo test`. Esperado: 4 passed.
- [ ] **Step 7: Commit:** `git add LICENSE README.md .gitignore docs/prototipo core && git commit -m "Base del repo, prototipo de referencia y modelo común del núcleo"`.

---

### Task 2: Adaptador de Hyprland (ola B)

**Files:**
- Create: `core/src/compositor/hyprland.rs`, `core/tests/fixtures/hyprland/{monitors.json,workspaces.json,activewindow.json}`
- Modify: `core/src/compositor/mod.rs` (`pub mod hyprland;`)

**Interfaces:**
- Consumes: `Env`, `State`, `Output`, `Workspace`, `Window` y `fill_numbered` (Tarea 1).
- Produces:
  - `pub fn build(monitors: &Value, workspaces: &Value, active: &Value, count: u32) -> State`
  - `pub fn relevant(line: &str) -> bool`
  - `pub fn watch(env: &Env, count: &AtomicU32, emit: &mut dyn FnMut(State) -> bool) -> io::Result<()>`: bloquea; vuelve con error si se corta, o con Ok si `emit` devuelve false.
  - `pub fn focus(env: &Env, id: &str) -> io::Result<()>`

Sockets: `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket.sock` para pedidos (`j/monitors`, `j/workspaces`, `j/activewindow`, `dispatch …`; una conexión por pedido, se lee hasta EOF) y `.socket2.sock` para eventos (líneas `evento>>datos`).

- [ ] **Step 1: Fixtures** con el formato real de `hyprctl -j`:
  - `monitors.json`: `[{"id":0,"name":"DP-1","focused":true,"activeWorkspace":{"id":3,"name":"3"}},{"id":1,"name":"HDMI-A-1","focused":false,"activeWorkspace":{"id":6,"name":"6"}}]`
  - `workspaces.json`: `[{"id":1,"name":"1","monitor":"DP-1","windows":2},{"id":3,"name":"3","monitor":"DP-1","windows":0},{"id":6,"name":"6","monitor":"HDMI-A-1","windows":1},{"id":7,"name":"7","monitor":"DP-1","windows":1}]`
  - `activewindow.json`: `{"class":"kitty","title":"~/smooty"}`
- [ ] **Step 2: Tests que fallan** (`#[cfg(test)]` en `hyprland.rs`, leyendo los fixtures con `include_str!`):
  - `build_two_monitors`: con count 5, las dos salidas listan los índices `[1,2,3,4,5,6,7]` (6 y 7 están ocupados y pasan de 5). En DP-1 solo el 3 está `active`; en HDMI-A-1 solo el 6. `occupied` vale true en 1, 6 y 7. `focused` vale true solo en DP-1. `window == Some(Window{app_id:"kitty", title:"~/smooty"})`.
  - `build_no_window`: con `active = {}`, `window == None`.
  - `relevant_events`: `relevant("workspacev2>>3,3")` y `relevant("activewindow>>kitty,~")` dan true; `relevant("submap>>resize")` da false.
- [ ] **Step 3:** `cargo test hyprland`. Esperado: FAIL (no compila).
- [ ] **Step 4: Implementar.**
  - **Hyprland numera los espacios de forma global:** cada salida recibe `fill_numbered` de **todos** los espacios, con `active` solo en el `activeWorkspace` de esa salida. Se ignoran los espacios con id ≤ 0 (los especiales).
  - **Eventos que cuentan:** `workspace`, `workspacev2`, `focusedmon`, `createworkspace`, `createworkspacev2`, `destroyworkspace`, `destroyworkspacev2`, `openwindow`, `closewindow`, `movewindow`, `movewindowv2`, `activewindow`, `activewindowv2`, `windowtitle`, `windowtitlev2`, `monitoradded`, `monitoraddedv2`, `monitorremoved`.
  - **`watch`:** consulta y emite una vez al conectarse. Después, en cada evento que cuenta, vuelve a consultar y emite solo si el estado cambió.
  - **`focus`:** manda `dispatch workspace <id>`. Si la respuesta no es `ok`, prueba con `dispatch hl.dsp.focus({ workspace = <id> })`, que es la forma de la configuración en Lua (a verificar en la PC de la persona).
- [ ] **Step 5:** `cargo test hyprland`. Esperado: 3 passed.
- [ ] **Step 6: Commit:** `git commit -m "Adaptador de Hyprland" -- core/src/compositor/hyprland.rs core/src/compositor/mod.rs core/tests/fixtures/hyprland`

### Task 3: Adaptador de Sway (ola B)

**Files:** `core/src/compositor/sway.rs`, `core/tests/fixtures/sway/{workspaces.json,tree.json}`; Modify `mod.rs`.

**Interfaces:**
- Consumes: lo mismo que la Tarea 2.
- Produces:
  - `pub fn encode(kind: u32, payload: &str) -> Vec<u8>`
  - `pub fn decode(buf: &[u8]) -> Option<(u32, String, usize)>`: devuelve el tipo, el payload y los bytes consumidos.
  - `pub fn build(workspaces: &Value, tree: &Value, count: u32) -> State`
  - `watch` y `focus` con la misma firma que en Hyprland.

**Protocolo i3-ipc:** `b"i3-ipc"` + largo `u32` LE + tipo `u32` LE + payload. Tipos: 0 `RUN_COMMAND`, 1 `GET_WORKSPACES`, 2 `SUBSCRIBE`, 4 `GET_TREE`. Los eventos llevan el bit alto encendido. El socket está en `SWAYSOCK`.

- [ ] **Step 1: Fixtures.**
  - `workspaces.json`: `[{"num":1,"name":"1","visible":true,"focused":true,"output":"DP-1"},{"num":2,"name":"2","visible":false,"focused":false,"output":"DP-1"},{"num":6,"name":"6","visible":true,"focused":false,"output":"HDMI-A-1"}]`
  - `tree.json`: un árbol mínimo `root → output DP-1 → workspace 1 (nodes: [con kitty focused:true name:"~" app_id:"kitty"]) y workspace 2 (nodes: [], floating_nodes: [])`, y `output HDMI-A-1 → workspace 6 (floating_nodes: [con firefox])`. Incluí `"type"` en cada nodo (`"output"`, `"workspace"`, `"con"`, `"floating_con"`).
- [ ] **Step 2: Tests que fallan.**
  - `frame_roundtrip`: `decode(&encode(2, "[\"workspace\"]"))` da `(2, "[\"workspace\"]", 14+13)`. `decode` sobre un buffer incompleto da `None`.
  - `build_two_monitors`: con count 5, DP-1 lista `[1,2,3,4,5,6]` con `active` solo en el 1, y HDMI-A-1 la misma lista con `active` solo en el 6. `occupied` vale true en 1 y 6 (el 2 existe pero está vacío). `window` es kitty, `"~"`.
  - `build_window_from_xwayland`: un `con` sin `app_id` pero con `window_properties.class: "Steam"` da `app_id "Steam"`.
- [ ] **Step 3:** `cargo test sway`. Esperado: FAIL.
- [ ] **Step 4: Implementar.**
  - Numeración global, como en Hyprland. **Activo** = `visible` en esa salida. **Ocupado** = el workspace del árbol tiene algún `nodes` o `floating_nodes` no vacío (recursivo). **Ventana** = el nodo `focused: true` de tipo `con`/`floating_con`.
  - **`watch`:** suscribe a `["workspace","window","output"]` en una conexión. En cada evento consulta `GET_WORKSPACES` y `GET_TREE` en otra conexión y emite si el estado cambió.
  - **`focus`:** `RUN_COMMAND` con `workspace number <id>`.
- [ ] **Step 5:** `cargo test sway`. Esperado: 3 passed.
- [ ] **Step 6: Commit:** `git commit -m "Adaptador de Sway" -- core/src/compositor/sway.rs core/src/compositor/mod.rs core/tests/fixtures/sway`

### Task 4: Adaptador de Niri (ola B)

**Files:** `core/src/compositor/niri.rs`, `core/tests/fixtures/niri/events.jsonl`; Modify `mod.rs`.

**Interfaces:**
- Produces:
  - `pub struct Niri` con `pub fn apply(&mut self, event: &Value) -> bool` (true si cambió algo) y `pub fn state(&self) -> State`
  - `watch` y `focus` como en las tareas anteriores. Niri no usa `count`: sus espacios son dinámicos.

**Protocolo:** el socket está en `NIRI_SOCKET`. Para eventos se manda `"EventStream"\n`, la respuesta es `{"Ok":"Handled"}` y después llega un evento JSON por línea. Para enfocar, en otra conexión: `{"Action":{"FocusWorkspace":{"reference":{"Id":<id>}}}}\n`.

- [ ] **Step 1: Fixture `events.jsonl`, una línea por evento:**

```
{"WorkspacesChanged":{"workspaces":[{"id":5,"idx":1,"name":null,"output":"DP-1","is_active":true,"is_focused":true,"active_window_id":11},{"id":6,"idx":2,"name":"web","output":"DP-1","is_active":false,"is_focused":false,"active_window_id":null},{"id":8,"idx":1,"name":null,"output":"HDMI-A-1","is_active":true,"is_focused":false,"active_window_id":null}]}}
{"WindowsChanged":{"windows":[{"id":11,"title":"~","app_id":"kitty","workspace_id":5,"is_focused":true}]}}
{"WorkspaceActivated":{"id":6,"focused":true}}
{"WindowOpenedOrChanged":{"window":{"id":12,"title":"Smooty","app_id":"firefox","workspace_id":6,"is_focused":true}}}
{"WindowFocusChanged":{"id":12}}
{"WindowClosed":{"id":11}}
```

- [ ] **Step 2: Tests que fallan.**
  - `after_first_two`: DP-1 lista los índices `[1,2]` con nombres `"1"` y `"web"`, activo el 1 y ocupado el 1. HDMI-A-1 lista `[1]`. `focused` vale true solo en DP-1. La ventana es kitty.
  - `after_all`: en DP-1 el activo pasa al 2. El 2 queda ocupado y el 1 no (la 11 se cerró). La ventana es firefox `"Smooty"`.
  - `unknown_event_ignored`: `apply(&json!({"KeyboardLayoutsChanged":{}}))` devuelve false.
- [ ] **Step 3:** `cargo test niri`. Esperado: FAIL.
- [ ] **Step 4: Implementar.**
  - Por salida, ordená por `idx`. `index = idx`. `name` = el nombre, o si no hay, el idx. `id` = id de niri. `occupied` = alguna ventana con ese `workspace_id`.
  - `WorkspaceActivated` pone activo ese id y desactiva los demás **de la misma salida**. Si `focused` es true, esa salida pasa a ser la enfocada.
  - La ventana activa es la que tiene `is_focused`. `WindowFocusChanged` con `id: null` deja `window = None`.
- [ ] **Step 5:** `cargo test niri`. Esperado: 3 passed.
- [ ] **Step 6: Commit:** `git commit -m "Adaptador de Niri" -- core/src/compositor/niri.rs core/src/compositor/mod.rs core/tests/fixtures/niri`

### Task 5: Adaptador de Mango (ola B)

**Files:** `core/src/compositor/mango.rs`, `core/tests/fixtures/mango/{tags.json,clients.json,monitors.json}`; Modify `mod.rs`.

**Interfaces:**
- Produces:
  - `pub struct Mango` con `apply_tags(&mut self, &Value)`, `apply_clients(&mut self, &Value)`, `apply_monitors(&mut self, &Value)` y `state(&self, count: u32) -> State`
  - `watch` y `focus` como antes.

**Protocolo:** `MANGO_INSTANCE_SIGNATURE` **es la ruta del socket**. Por cada flujo se abre una conexión y se manda una línea: `watch all-tags`, `watch all-clients` o `watch all-monitors`. Cada flujo empieza con el estado actual y después manda un JSON por línea en cada cambio. Para enfocar, en otra conexión: `dispatch view,<n>`. Si el socket no acepta `dispatch`, se cae a correr `mmsg dispatch view,<n>` (a verificar en la PC de la persona).

- [ ] **Step 1: Fixtures.**
  - `tags.json`: `{"all_tags":[{"monitor":"DP-1","tags":[{"index":1,"is_active":false,"client_count":2},{"index":2,"is_active":true,"client_count":0},{"index":8,"is_active":false,"client_count":1}]},{"monitor":"HDMI-A-1","tags":[{"index":1,"is_active":true,"client_count":1}]}]}`
  - `clients.json`: `{"clients":[{"id":3,"title":"~","appid":"kitty","is_focused":true},{"id":4,"title":"x","appid":"mpv","is_focused":false}]}`
  - `monitors.json`: `{"monitors":[{"name":"DP-1","active":true},{"name":"HDMI-A-1","active":false}]}`
- [ ] **Step 2: Tests que fallan.**
  - `state_two_monitors`: con count 5, DP-1 lista `[1,2,3,4,5,8]` con activo el 2 y ocupados el 1 y el 8; HDMI-A-1 lista `[1,2,3,4,5]` con activo y ocupado el 1. `focused` vale true en DP-1. La ventana es kitty `"~"`.
  - `state_before_monitors`: sin `apply_monitors`, ninguna salida está enfocada y no hay pánico.
- [ ] **Step 3:** `cargo test mango`. Esperado: FAIL.
- [ ] **Step 4: Implementar.** Los tags son **por monitor**: `fill_numbered` se aplica a cada salida con sus propios tags. **`watch`** abre los 3 flujos (un hilo por flujo, mandando a un canal) y emite si el estado cambió.
- [ ] **Step 5:** `cargo test mango`. Esperado: 2 passed.
- [ ] **Step 6: Commit:** `git commit -m "Adaptador de Mango" -- core/src/compositor/mango.rs core/src/compositor/mod.rs core/tests/fixtures/mango`

### Task 6: Colores del fondo (ola B)

**Files:** `core/src/color.rs`; Modify `core/src/main.rs` (`mod color;`).

**Interfaces:**
- Produces:
  - `pub fn oklch(r: u8, g: u8, b: u8) -> (f64, f64, f64)`: devuelve `(L, C, H°)`, igual que `lch()` del prototipo.
  - `pub fn hex(l: f64, c: f64, h: f64) -> String`: OKLCH a `#rrggbb`, recortando cada canal a [0,1].
  - `pub fn extract(img: &image::RgbImage) -> Vec<(f64, f64)>`: devuelve `(tono, croma)`, como mucho 4.
  - `pub enum Style { Sobrio, Vibrante, Intenso }` con `fn parse(&str) -> Style` (cualquier otro texto da `Vibrante`).
  - `pub fn palette(hue: f64, chroma: f64, style: Style, dark: bool) -> BTreeMap<String, (f64, f64, f64)>`, con las 12 claves `surface s1 s2 s3 on dim pri onpri pric onpric ter onter`.
  - `pub fn palette_hex(...) -> BTreeMap<String, String>`, con los mismos argumentos.

- [ ] **Step 1: Tests que fallan.**
  - `hex_known`: `hex(0.627955, 0.257683, 29.2339) == "#ff0000"`, `hex(1.0, 0.0, 0.0) == "#ffffff"` y `hex(0.0, 0.0, 0.0) == "#000000"`.
  - `oklch_red`: `oklch(255,0,0)` ≈ `(0.62796, 0.25768, 29.23)`, con tolerancia 1e-3.
  - `palette_dark_vibrante`: `palette(302.0, 0.14, Style::Vibrante, true)["pri"] == (0.83, 0.125, 302.0)`, `["surface"] == (0.165, 0.02, 302.0)` y `["ter"] == (0.84, 0.125, 2.0)` (el tono +60 vuelve a empezar en 360).
  - `palette_light_intenso`: `palette(22.0, 0.15, Style::Intenso, false)["pri"] == (0.48, 0.18*1.15, 22.0)` y `["ter"].2 == 132.0`.
  - `palette_gray_seed`: `palette(270.0, 0.006, Style::Vibrante, true)["pri"].1 == 0.006` y `["surface"].1 == 0.003`.
  - `extract_two_colors`: una imagen de 192×108 con la mitad izquierda `#c85a8e` y la derecha `#2a7d8a` devuelve 2 semillas, cuyos tonos caen en los grupos de 10° de cada color.
  - `extract_gray_falls_back`: una imagen gris `#808080` devuelve `vec![(270.0, 0.006)]`.
- [ ] **Step 2:** `cargo test color`. Esperado: FAIL.
- [ ] **Step 3: Implementar portando del prototipo**, en `docs/prototipo/smooty.html`:
  - `lch()` con las mismas constantes.
  - `extract()`: redimensioná a 96×54 con `image::imageops::resize(.., FilterType::Triangle)`. Armá 36 grupos de 10°. Saltá los píxeles con C < 0.03 o L < 0.12. Peso `w = C·(1 − |L − 0.62|)`. El croma del grupo es el promedio ponderado. Ordená por peso. Entran los que superan el 4 % del mayor, hasta 4, y con al menos 30° de distancia circular entre sí. El tono es `i·10 + 5`.
  - `colors()`: las tablas de oscuro y claro, y las reglas de `k` y `n` cuando c < 0.02.
- [ ] **Step 4:** `cargo test color`. Esperado: 7 passed.
- [ ] **Step 5: Commit:** `git commit -m "Colores del fondo en OKLCH" -- core/src/color.rs core/src/main.rs`

### Task 7: Resorte, formas y configuración en JS + `Spring.qml` (ola B)

**Files:**
- Create: `shell/core/spring.js`, `shell/core/shapes.js`, `shell/core/config.js`, `shell/core/Motion.qml`, `shell/core/Spring.qml`, `shell/core/qmldir`
- Test: `shell/tests/run.mjs`, `shell/tests/spring.test.mjs`, `shell/tests/shapes.test.mjs`, `shell/tests/config.test.mjs`, `shell/tests/tst_spring.qml`

**Interfaces:**
- Produces (los `.js` empiezan con `.pragma library` y no usan `import` ni `export`):
  - `spring.js`:
    - `kin(kind, rebote, velocidad) -> [z, k]`
    - `adv(s, dt, rebote, velocidad, still) -> bool`: `s = {x, v, t, k}` se modifica en el lugar.
    - `easeCurve(kind, rebote, velocidad, still) -> {points: number[37], duration: number}`: la duración va en ms.
  - `shapes.js`: `N` (96), `SH` (8 arreglos de radios), `lerp(a, b, t) -> number[]`, `path(r, s) -> string` (path SVG).
  - `config.js`: `DEF`, `MO_KEYS` (las 13 claves de `MO`), `ZONES` (`['izq','cen','der']`), `sanitize(raw) -> object`.
  - `Motion.qml` (singleton, solo QtQuick): `property real rebote: 50`, `property real velocidad: 100`, `property bool still: false`.
  - `Spring.qml` (`QtObject` + `FrameAnimation`): `property string kind: "sp"`, `property real target`, `readonly property real value`, `readonly property real velocity`, `readonly property bool moving`, `function jump(v)`.
- Helper de tests: `shell/tests/run.mjs` exporta `load(path)`, que lee el archivo, saca la línea `.pragma library`, lo evalúa con `vm.runInNewContext` y devuelve el contexto.

- [ ] **Step 1: Tests de Node que fallan.**
  - `spring.test.mjs`:
    - `kin('sp',50,100)` ≈ `[0.7, 380]`, `kin('fast',50,100)` ≈ `[0.56, 800]`, `kin('fx',0,200)` ≈ `[1, 6400]` y `kin('fast',90,100)[0] == 0.368`. El último sale de `max(0.3, z·0.8)` con z = 0.46.
    - **Llega al destino:** con `s = {x:0,v:0,t:1,k:'sp'}`, después de 300 pasos de 1/60 s, `s.x === 1` y `s.v === 0`, y `adv` devuelve false.
    - **Conserva la velocidad:** a mitad de camino (20 pasos) se guarda `v`, se cambia `t` a −1 y se da un paso de 1e-4 s. La velocidad nueva difiere de la vieja en menos del 1 %.
    - **Movimiento reducido:** con `still = true`, un solo paso deja `x === t`.
    - `easeCurve('sp',50,100,false).points` tiene 37 elementos, empieza en 0 y termina en 1, y `duration` ≈ `5.5/(0.7·√380)·1000`.
  - `shapes.test.mjs`: `SH.length === 8`, cada `SH[i].length === 96`, `path(SH[7], 50)` empieza con `"M50.00 2.50L"` (círculo de radio 0.95) y `lerp(SH[0], SH[1], 0.5)[0]` es el promedio.
  - `config.test.mjs`:
    - `sanitize_defaults_on_garbage`: `sanitize(null)` y `sanitize("{")` devuelven un objeto profundamente igual a `DEF`.
    - `sanitize_drops_unknown_and_duplicate_mods`: `sanitize({mods:{izq:['run','foo','run'],cen:['run'],der:[]}}).mods` es `{izq:['run'],cen:[],der:[]}`.
    - `sanitize_empty_mods_restores_default`: `sanitize({mods:{izq:[],cen:[],der:[]}}).mods` es igual a `DEF.mods`.
    - `sanitize_bad_types`: `sanitize({rebote:'x', alto:900, barra:'otra'})` devuelve `rebote 50`, `alto 56` (recortado a [30, 56]) y `barra 'islas'`.
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL (no existen los archivos).
- [ ] **Step 3: Implementar portando del prototipo.**
  - **`spring.js`:**
    - `kin` y `adv` del prototipo, sin cambios en la matemática. Reciben `rebote`, `velocidad` y `still` por parámetro.
    - `easeCurve` es el `ease()` del prototipo. Devuelve los puntos para armar un `Easing.BezierSpline` aproximado en QML.
  - **`shapes.js`:** `pol`, `ck`, `se`, `SH` y `pth` del prototipo. `path(r, s=50)` es `pth`.
  - **`config.js`:**
    - `DEF` es el del prototipo más `espacios: 5`.
    - `sanitize` aplica el merge del prototipo y la limpieza de `mods`.
    - **Rangos numéricos** (los de los controles de Ajustes): `rebote` 0–90, `velocidad` 40–200, `redondez` 0–150, `alto` 30–56, `separacion` 2–20, `opacidad` 35–100, `escala` 80–130, `espacios` 1–10.
    - **Los enums** aceptan solo los valores que ofrece el prototipo. Si no, se usa el valor por defecto.
- [ ] **Step 4:** `node --test shell/tests/*.test.mjs`. Esperado: todo pasa.
- [ ] **Step 5: `Spring.qml` y `Motion.qml`.**
  - `Spring` importa `"spring.js" as S` y corre `S.adv` en cada `FrameAnimation.triggered` con `frameTime` limitado a [0.001, 0.034], igual que `loop()`.
  - La animación solo está `running` mientras `adv` devuelva true, y se reactiva al cambiar `target`.
  - `qmldir`: `module Smooty.Core`, `singleton Motion 1.0 Motion.qml`, `Spring 1.0 Spring.qml`.
- [ ] **Step 6: Test de QML** `tst_spring.qml` (`TestCase`):
  - `test_reaches_target`: `target = 100` y después `tryCompare(spring, "value", 100, 3000)`.
  - `test_still`: con `Motion.still = true`, `target = 50` salta enseguida a `value == 50`.
- [ ] **Step 7: Verificar.** Corré `QT_QPA_PLATFORM=offscreen /usr/lib/qt6/bin/qmltestrunner -import shell -import shell/tests/stubs -input shell/tests/tst_spring.qml`. Esperado: `Totals: 4 passed` (2 tests más init y cleanup).
- [ ] **Step 8: Commit:** `git commit -m "Resorte, formas y configuración portados del prototipo" -- shell/core shell/tests`

### Task 8: Fondos incluidos (ola B)

**Files:** `tools/fondos.mjs`, `shell/assets/fondos/{cordillera,salar,quebrada,noche}.jpg`

- [ ] **Step 1: Escribir `tools/fondos.mjs`.**
  1. Lee `docs/prototipo/smooty.html` y extrae el texto desde `const WL=` hasta justo antes de `let own=null`.
  2. Abre Chromium con Playwright (`require('playwright')`, sin `install`) en una página en blanco.
  3. Evalúa ese texto y, por cada `i` de 0 a 3, corre `paint(i,3840,2160).toDataURL('image/jpeg',0.92)`.
  4. Guarda las imágenes con los nombres de arriba, en el orden de `WL`.
- [ ] **Step 2: Generar.** Corré `node tools/fondos.mjs`. Esperado: 4 archivos JPEG de 3840×2160 (verificalo con `file shell/assets/fondos/*.jpg`).
- [ ] **Step 3: Mirar uno.** Abrí `salar.jpg` con la herramienta Read y comprobá que se ve el degradado turquesa con montañas.
- [ ] **Step 4: Commit:** `git commit -m "Fondos incluidos generados desde el prototipo" -- tools/fondos.mjs shell/assets/fondos`

---

### Task 9: `smooty-core serve` (ola C, necesita 2 a 6)

**Files:** `core/src/serve.rs`, Modify `core/src/main.rs`, Test `core/tests/serve.rs`

**Interfaces:**
- Consumes: el `watch`/`focus` de cada adaptador, `detect`, `color::*` y `proto::*`.
- Produces:
  - `pub fn serve(env: Env, input: impl BufRead + Send + 'static, out: impl Write + Send + 'static)`: termina cuando se cierra `input`.
  - CLI: `smooty-core serve` (usa stdin y stdout), `smooty-core detect` y `smooty-core palette <imagen> [--style vibrante] [--light] [--seed 0]`, que imprime un `Event::Palette`.

- [ ] **Step 1: Tests que fallan** (`core/tests/serve.rs`). Usan un **Niri de mentira**: un `UnixListener` en un `tempdir` que lee `"EventStream"`, contesta `{"Ok":"Handled"}` y manda las líneas de `fixtures/niri/events.jsonl`.
  - `serve_emits_compositor_and_workspaces`: la primera línea de salida es `{"ev":"compositor","name":"niri"}` y después llega un `{"ev":"workspaces",...}` con DP-1.
  - `serve_reconnects_when_socket_closes`: el Niri de mentira corta la conexión. Llega `{"ev":"error",...}` y, en menos de 3 s, una nueva conexión aceptada y otro `workspaces`.
  - `serve_unknown_compositor`: con un env vacío, la salida es `{"ev":"compositor","name":"unknown"}`. Al cerrar `input`, `serve` termina.
  - `palette_command`: al mandar `{"cmd":"palette","path":"<ruta a shell/assets/fondos/salar.jpg>","hue":0,"chroma":0,"seed":0,"style":"vibrante","dark":true}` llega `{"ev":"palette"}` con entre 1 y 4 semillas y 12 colores `#rrggbb`.
  - `palette_unreadable_image`: con `path` apuntando a un archivo inexistente llega `{"ev":"error"}` y el proceso sigue: un segundo pedido con `path: null, hue: 302, chroma: 0.14` responde `palette`.
- [ ] **Step 2:** `cargo test --test serve`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
  - **Hilos:** uno para el adaptador (`watch` en un bucle; si devuelve un error, emite `Error` y reintenta después de 1 s) y uno para leer `input`. La salida está protegida con `Mutex`, y cada evento se escribe en una línea con `flush`.
  - **Eventos:** `Workspaces` y `Window` se emiten solo si cambiaron con respecto al último enviado.
  - **`WorkspaceCount`:** guarda el número en un `AtomicU32` que leen los adaptadores (empieza en 5).
  - **`Palette`:** con `path`, extrae las semillas (se guardan por ruta) y usa la de `seed` (si no existe, la 0). Sin `path`, usa `hue` y `chroma`. Si la imagen no se puede leer, emite `Error` con un mensaje en español que nombra el archivo.
  - **Un comando con JSON inválido** emite `Error` y se ignora.
- [ ] **Step 4:** `cargo test`. Esperado: todo pasa (las Tareas 1 a 6 más estas 5).
- [ ] **Step 5: Commit:** `git commit -m "Bucle serve del núcleo" -- core`

### Task 10: Singletons de la shell: Config, Core y Theme (ola C, necesita 7)

**Files:** `shell/core/Config.qml`, `shell/core/Core.qml`, `shell/core/Theme.qml`; Modify `shell/core/qmldir`; Create `shell/tests/lint.sh`

**Interfaces:**
- Consumes: `config.js` (`DEF`, `sanitize`), `Motion` y el protocolo de la Tarea 1.
- Produces:
  - **`Config`** (singleton):
    - `property var c`, que es el objeto saneado;
    - `function set(key, value)`, que guarda con una demora de 300 ms en `~/.config/smooty/config.json` (crea la carpeta);
    - mantiene sincronizados `Motion.rebote`, `Motion.velocidad` y `Motion.still` (`c.calma === 'si'`);
    - escala de letra `property real em: 16 * c.escala / 100`.
  - **`Core`** (singleton):
    - `readonly property string compositor`, `property var outputs` (arreglo de `Output`), `property string windowTitle` y `property var seeds`;
    - `function focusWorkspace(id)`, `function send(obj)` y `function outputFor(screenName) -> Output | null`.
  - **`Theme`** (singleton): 12 propiedades `color` (`surface` … `onter`), cada una con `Behavior on … { ColorAnimation { duration: 500 } }`. También `property color err: "#ff8a7a"` y `property color glass`, que es `surface` con alfa `c.opacidad/100`.
- `shell/tests/lint.sh` corre `qmllint --import disable --unresolved-type disable --unqualified disable --missing-property disable` sobre cada `.qml` de `shell/` y sale con error si alguno falla.

- [ ] **Step 1: Implementar `Config.qml`.** Usa `FileView` de Quickshell.Io con `watchChanges: true`. En `onLoaded` y en `onFileChanged`: `c = sanitize(JSON.parse(text()))`. Si el archivo no existe, `c = DEF` y se escribe. Para escribir, `setText(JSON.stringify(c, null, 1))`.
- [ ] **Step 2: Implementar `Core.qml`.**
  - Usa `Process` con `command: ["smooty-core", "serve"]` (o `SMOOTY_CORE` del entorno si está), `stdinEnabled: true` y `stdout: SplitParser { onRead: line => handle(JSON.parse(line)) }`. Si se cierra, lo reinicia con un `Timer` de 1 s.
  - **Al arrancar** manda `workspace_count` con `Config.c.espacios` y el pedido de `palette`.
  - **El pedido de paleta** se vuelve a mandar cuando cambian `fondo`, `fuente`, `tema`, `semilla`, `estilo` o `modo`.
    - `path` es la ruta del fondo incluido según `Config.c.fondo` (0 = cordillera … 3 = noche) o `c.fondoPropio`, una clave nueva con la ruta de una imagen propia (string, vacía por defecto; agregala a `DEF` y a `sanitize`).
    - Si `fuente === 'tema'`, va `path: null` y `hue`/`chroma` salen de `TH[c.tema]` del prototipo (agregá `TH` a `config.js`).
  - **Eventos `error`:** se escriben con `console.warn` y no cambian el estado.
- [ ] **Step 3: Implementar `Theme.qml`.** Toma los colores del último evento `palette`. Antes del primero, usa los valores iniciales de `@property` del prototipo (`#15121a`, `#1e1a24`…).
- [ ] **Step 4: Verificar.** Corré `bash shell/tests/lint.sh`. Esperado: sale con 0 y no imprime nada.
- [ ] **Step 5: Commit:** `git commit -m "Config, Core y Theme de la shell" -- shell`

### Task 11: Fondo de pantalla (ola D, necesita 8 y 10)

**Files:** `shell/background/Wallpaper.qml`

**Interfaces:**
- Consumes: `Config.c.fondo`, `Config.c.fondoPropio` y `Motion.still`.
- Produces: `Wallpaper { screen: modelData }`, que es una `PanelWindow` en la capa `WlrLayer.Background`, anclada a los 4 bordes, con `exclusionMode: ExclusionMode.Ignore` y `namespace: "smooty-fondo"`.

- [ ] **Step 1: Implementar.**
  - Hay dos `Image` (actual y nueva) con `fillMode: Image.PreserveAspectCrop`.
  - **Al cambiar el fondo:** la nueva aparece recortada a un círculo que crece de 0 a `150vmax` en 750 ms, con `Easing.BezierSpline [0.3,0,0.1,1,1,1]`. El centro es el punto de origen, una propiedad `origin` que por ahora vale `(width/2, 0)` como el `reset` del prototipo. Para el recorte, usá `MultiEffect` con `maskEnabled` y una `Rectangle` redonda como `maskSource`.
  - **Al terminar:** la nueva pasa a ser la actual.
  - Con `Motion.still`, el cambio es inmediato.
- [ ] **Step 2:** `bash shell/tests/lint.sh`. Esperado: sale con 0.
- [ ] **Step 3: Commit:** `git commit -m "Fondo con transición de círculo" -- shell/background`

### Task 12: La barra de islas (ola D, necesita 10)

**Files:** `shell/bar/{Bar.qml,Island.qml,Icon.qml,TagShape.qml,Tags.qml,Title.qml,Clock.qml,Music.qml,Status.qml,Bell.qml,Run.qml,Tray.qml,SettingsBtn.qml}`

**Interfaces:**
- Consumes: `Config.c` (claves `barra`, `lugar`, `alto`, `separacion`, `opacidad`, `redondez`, `blur`, `letra`, `mods`, `fecha`, `segundos`, `formato`, `tags`, `cancion`, `volnum`), `Core.outputFor`, `Core.focusWorkspace`, `Theme.*`, `Spring` y `shapes.js`.
- Produces:
  - `Bar { screen: modelData }`: una `PanelWindow` anclada arriba o abajo (`c.lugar`), con `exclusiveZone = alto + 2·separacion`, `namespace: "smooty-barra"` y fondo transparente.
  - `Island`: una píldora con `radius = height/2 · min(1, redondez/100)` y color `Theme.glass`. Al pasar el puntero, `scale` 1.04; al apretar, 0.95, con la curva `fast` de `easeCurve`. Ofrece `signal activated()`.
  - `TagShape`: dibuja `path(lerp(a, b, t))` con `Shape` + `PathSvg`.

- [ ] **Step 1: Implementar `Bar.qml`.**
  - Usa un `RowLayout` de 3 zonas (`izq`, `cen`, `der`), igual que la grilla `1fr auto 1fr` del prototipo. Cada zona instancia los módulos de `c.mods[zona]` con un `Loader` por clave. El mapa de clave a archivo sale de `MO` del prototipo.
  - **Islas sin datos en esta etapa** (`sys`, `wea`, `lang`, `pow`): no se muestran. Se completan en la etapa 2.
  - **Modo `continua`:** una sola píldora de fondo detrás de toda la barra, y las islas sin fondo.
  - **Medidas:** `alto/16·em` y `separacion/16·em`. La letra es `c.letra` (con respaldo `Nunito`).
  - **`fit()`:** si los módulos no entran, oculta en el orden `FIT` del prototipo (`#title`, `#song`, `#p-wea`…), con la misma condición de superposición.
- [ ] **Step 2: Implementar las islas.**
  - **`Tags`:** un punto por espacio de `Core.outputFor(screen.name)`, con la opacidad del prototipo (0.45 vacío, 1 ocupado, 0 el activo). El indicador del activo es un `TagShape` que pasa de la forma anterior a `SH[index % 8]` con un `Spring` `tm`. Se desplaza con otro `Spring` `tagX` y gira `tagX·60°`. Con `c.tags === 'numeros'`, muestra números. Al hacer clic, `Core.focusWorkspace(id)`. Si `Core.compositor === 'unknown'`, la isla no se muestra.
  - **`Title`:** `Core.windowTitle`, o `"Escritorio vacío"` si no hay. Se recorta con `…`, con un ancho máximo de `16·em`.
  - **`Clock`:** fecha y hora con `es-AR`, con `fecha`, `segundos` y `formato`, como `clock()` del prototipo. Se actualiza con un `Timer` de 1 s solo cuando se ven los segundos; si no, cada minuto.
  - **`Music`:** el primer reproductor de `Mpris.players`. Ecualizador de 5 barras con la fórmula `lvl()` del prototipo, animado con `FrameAnimation` **solo** mientras `isPlaying` y la isla esté visible. Muestra el título si `c.cancion === 'si'`. Sin reproductor, no se muestra.
  - **`Status`:** el ícono de wifi fijo `wifi` (se completa en la etapa 2) y el de volumen según `Pipewire.defaultAudioSink.audio.volume` (`volume_off` en 0, `volume_down` por debajo de 40 %, `volume_up` en el resto). Muestra el porcentaje si `c.volnum === 'si'`. Usa `PwObjectTracker` sobre el sink.
  - **`Bell`:** solo el ícono `notifications` (la insignia llega en la etapa 2).
  - **`Run` y `SettingsBtn`:** solo el ícono. Los paneles llegan en las etapas 2 y 4.
  - **`Tray`:** los íconos de `SystemTray.items`. Clic izquierdo, `activate()`; clic derecho, `display()` del menú.
  - **`Icon`:** `Text` con la fuente `Material Symbols Rounded`, tamaño `1.2·em` y `font.variableAxes: {"FILL": 1}`.
- [ ] **Step 3:** `bash shell/tests/lint.sh`. Esperado: sale con 0.
- [ ] **Step 4: Commit:** `git commit -m "Barra de islas" -- shell/bar`

### Task 13: Arranque, README y verificación final (ola E)

**Files:** `shell/shell.qml`, `README.md`

- [ ] **Step 1: Implementar `shell/shell.qml`.** Es un `ShellRoot` con `Variants { model: Quickshell.screens }` que crea un `Wallpaper` y una `Bar` por pantalla. Importa `Smooty.Core` agregando `shell/` a la ruta de imports (`//@ pragma` o `qmldir` en la raíz, según la versión de Quickshell; documentá cuál usaste).
- [ ] **Step 2: README.md.** Explicá:
  - **Cómo compilar el núcleo:** `cargo build --release` y copiar `core/target/release/smooty-core` a `~/.local/bin`.
  - **Cómo instalar la shell:** `ln -s "$PWD/shell" ~/.config/quickshell/smooty`.
  - **Cómo correrla:** `qs -c smooty`.
  - **Las dependencias** del diseño, con las letras.
  - **La línea para arrancarla en cada compositor**, como en `autostartScript` del os-installer: Hyprland `exec-once = qs -c smooty`, Niri `spawn-at-startup "qs" "-c" "smooty"`, Sway `exec qs -c smooty`, Mango `exec_once=qs -c smooty`.
  - **La regla de desenfoque de Hyprland** para `smooty-barra`.
  - **Qué falta**, que son las etapas 2 a 4.
- [ ] **Step 3: Verificación completa.** Corré `cd core && cargo test && cargo clippy --all-targets -- -D warnings`, `node --test shell/tests/*.test.mjs`, `bash shell/tests/lint.sh` y `QT_QPA_PLATFORM=offscreen /usr/lib/qt6/bin/qmltestrunner -import shell -import shell/tests/stubs -input shell/tests/`. Esperado: todo en verde.
- [ ] **Step 4: Commit:** `git commit -m "Arranque de la shell y README" -- shell/shell.qml README.md`
- [ ] **Step 5: Push** a `feature/fervent-feynman-wjla8i` y abrir el PR como borrador.
