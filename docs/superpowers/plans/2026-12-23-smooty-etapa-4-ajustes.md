# Etapa 4: ajustes del control previo (vinculantes)

Antes de empezar la etapa 4 se revisó el plan entero buscando choques entre tareas
(`.superpowers/sdd/2026-12-23-smooty-etapa-4/preflight.md`, 33 conflictos y 14 notas).
Estas son las decisiones. **Valen por encima del texto del plan**: cada tarea lee su
parte además de su brief. Los números entre corchetes son los del informe.

## Reglas que valen para todas

- **Nunca se pierde nada, también en plantillas propias y en Zen** [25, 43]: antes del
  primer reemplazo de un archivo que Smooty no creó, copia fechada (`files::backup`).
- `$XDG_RUNTIME_DIR/smooty/` también guarda `zen/` y los temporales de `config.toml` [26].
- Los tests dicen siempre qué esperan: ninguno pasa sin afirmar un valor [40].
- La pantalla de inicio **no importa `../core`** ni lanza el núcleo [11].
- Nombres de sesión: siempre el `Name` del `.desktop` ("Hyprland", "Niri", "MangoWC",
  "Sway"). Se comparan sin importar mayúsculas y aceptando también el id del compositor
  (`hyprland`, `niri`, `mango`, `sway`) [9].

## Por tarea

**Tarea 1 (núcleo, andamiaje)** — además del plan:
- Files suma `core/src/main.rs`, `core/src/greeter/{mod,host,sync,auto}.rs`,
  `core/src/setup.rs`, `core/tests/common/mod.rs`, `core/tests/serve.rs`, `core/tests/watch.rs`
  y los tests viejos que haya que ajustar; `lib.rs` suma `pub mod greeter; pub mod setup;` [1].
- Stubs con las firmas de las Tareas 8, 10 y 11: `themes::template::render`,
  `themes::roles::*`, `themes::nvim::{install, FILES}`, `themes::zen::{Install,
  find_profile, install, status}` [2].
- `tests/common`: un `next`/`until` que saltea los eventos de arranque (`caps`, `greeter`,
  `binds`, `display`, `zen`, `ruido` y los `error` con `source` de arranque). Ajustá ya los
  tests de las etapas 1–3 que se rompan (`serve_unknown_compositor`,
  `invalid_command_is_reported_and_ignored`, `watch_unknown_source_reports_error`,
  `palette_command`, los de `rec`) [6]. `common::fake_sway(replies) -> (dir, env, log)` [41].
- `Kind::parse(&str) -> Option<Kind>` [42]. `config::keyboard(kind, layout) -> String`
  **completo** (bloque XKB y la regla de la coma), que usan las Tareas 4, 5 y 29 [19].
- Derives: `OutputCfg`, `Apps`, `Borders`, `BindAction`, `ThemeApp`, `Custom` y `Look` con
  `Clone, Debug, PartialEq` (y lo que ya pedía el plan) [20].
- `setup::run(env: &Env, home, yes, input, out)`; `main` le pasa `process_env()` [21].
- Evento `Greeter` suma `sessions: Vec<String>` (los `Name` de `/usr/share/wayland-sessions`,
  los 4 compositores primero) [10].
- `greetd::default_session(old: &str, command: &str, user: &str) -> String` completo
  en `greeter/auto.rs` (cambia solo `[default_session]`, conserva lo demás) y subcomando
  `smooty-core greetd-config --command <c> --user <u>` (lee el archivo por stdin, imprime
  el nuevo) [24]. `greeter-sync` suma `--session <nombre>` [45].
- Cierre de `serve`: primero se cierra el hilo de paletas y se espera; después se sueltan y
  esperan `themes` y `greeter` [44].
- El trabajador de pantalla, al arrancar, emite `Display{outputs:[],pending:""}` sin
  consultar al compositor [33].

**Tarea 2 (shell, andamiaje)** — además del plan:
- Files suma `shell/core/Login.qml` y `shell/tests/stubs/Quickshell/Services/Greetd/{qmldir,Greetd.qml}` [7].
- Crea como stubs los widgets de la Tarea 16 (`Group`, `SetRow`, `Switch`, `RangeOpt`,
  `Select`, `TextBox`) con las propiedades y señales que declara la Tarea 16, para que las
  Tareas 18 y 30 compilen en paralelo [5].
- `ENUMS` suma `dmw [0,1]`, `dmu [0,1]`; `STRINGS` suma `ses`; `stage_four_defaults` las
  cubre [8]. `core.js` suma `sessionName(compositor)` y `greeterLook` la usa [9].
- `startCommands` suma `greeter_sync` y `wallpaper_dir` [13, 34]. `Core` suma una señal
  `started()` cada vez que arranca el proceso del núcleo; `Gen` la usa en vez de
  `compositorChanged` [13].
- Foco de la barra: `Exclusive` si `host.opened || (Settings.capturing && ajustes.visibleHere)`;
  si no, lo del plan [18]. `Settings.open` sin monitor usa `Panels.primaryScreen()` como
  respaldo [32].

**Tarea 3**: `empty_app_is_reported` afirma el mensaje exacto [40]. La tabla de filas
`mods_only` va también a `core/tests/fixtures/binds-expand.json`, que lee la Tarea 26 [47].
**Tareas 4 y 5**: usan `config::keyboard`. Sin atajo de Escape en el submapa/modo
`smooty-captura`: se sale por plazo, al cerrarse la entrada o con `capture_binds` en falso,
que la shell manda con Esc [16]. Tarea 5: valores esperados en
`niri_binds_block_wraps_lines`, `niri_include_or_inline`, `mango_blur_lines_only_with_blur`,
`mango_vrr_global` [40].
**Tarea 6**: `binds_event_at_start` afirma `actions.len() == binds::ACTIONS.len()` [3];
`capture_resets_after_timeout` es test unitario en `write.rs` [15]; `context` usa
`Hyprland --version` y `sway --version` si el compositor no responde [23].
**Tarea 7**: guarda un "antes" por monitor y revierte todos los pendientes (test con dos
monitores) [28]; `revert` sin pendiente no hace nada (test) [29]; valores esperados en
`confirm_keeps`, `juego_is_kept_when_on`, `set_then_confirm_through_serve` [40].
**Tarea 9**: los tests usan plantillas sin roles; la de las plantillas incluidas pasa a la
verificación de la Tarea 28 [4]. Plantilla propia: copia fechada antes del primer
reemplazo [25].
**Tarea 11**: copia fechada de lo que pisa en Zen [43].
**Tarea 12**: test del caso "suelta con `sleep_ready`" [40].
**Tarea 13**: `reap` de `ruido` mira también que `/proc/<pid>/cmdline` tenga `smooty/ruido.conf` [27].
**Tarea 17**: `test_still_has_no_animation` afirma la duración 0 [40].
**Tarea 20**: `KeepBar` no manda nada al llegar a 0 (la cuenta del núcleo es la que vale) [29].
**Tarea 26**: la captura mapea letras y dígitos por `nativeScanCode` (evdev + 8), con tests
de scan codes [17]; lee el fixture de la Tarea 3 [47]; Esc manda `capture_binds` en falso [16].
**Tarea 28**: si la verificación falla, el arreglo entra en su commit con los archivos
tocados [36]. Suma la verificación de las plantillas incluidas [4]. El README dice que el
atajo de la terminal ya no mira `$TERMINAL` [46].

**Tarea 29**: `host::config` usa `config::keyboard`; Niri suma
`hotkey-overlay { skip-at-startup }` y se revisa lo mismo en Mango [37]. `auto::set` recibe
las rutas (`config: &Path, sessions: &Path`) y hay un envoltorio con las reales; el `sudo`
de mentira de los tests ejecuta de verdad `cp`/`install` en `tempdir` [14]. El trabajador
no escribe nada hasta tener un `Look` [13], recuerda (ruta, fecha) del fondo y solo pasa
`wall` cuando cambió [31], y tiene `run_with(dir, espera)` para los tests [14].
`greeter.json` suma `layout` (el `teclado` de Ajustes, o vacío) [39].

**Tarea 30**: tiene sus propias piezas (botón, campo, selector, resorte) en
`shell/greeter/`, con `Look.qml` como único proveedor de colores y medidas; test que falla
si algún archivo de `shell/greeter/` importa `../core` [11]. Pasa a la **ola C** solo si
la Tarea 2 no dejó los stubs de widgets [5]. `greeter.js argv(exec)` saca `%f`, `%u`… y
arma la lista para `Greetd.launch` (test) [30]. Antes de `Qt.quit()`, escribe
`/var/cache/smooty-greeter/launched` [12].

**Tarea 31**:
- `smooty-greeter` borra `launched` al empezar; si el compositor sale antes de 10 s y no
  existe `launched`, abre `tuigreet` (cualquier código de salida). Test
  `greeter_falls_back_when_qs_fails` [12].
- `smooty-greeter` genera la configuración mínima en `$XDG_RUNTIME_DIR` en cada arranque
  (`smooty-core greeter-config <c> --layout <layout de greeter.json o del sistema>`); el
  instalador ya no escribe `/usr/local/share/smooty/greeter/*.conf` [39].
- `config.toml` se cambia con `smooty-core greetd-config` (no en bash), así no se pierde un
  `[initial_session]` [24]. `greeter-sync --session <primer compositor instalado>` [45].
- `setup.rs` tiene su tabla mínima de apps con `cmd::which` (`kitty|foot`,
  `zen-browser|firefox`, `folio`) [22].
- Paquetes: suma `wlsunset`, `xdg-utils`, `networkmanager`, `pipewire`, `wireplumber` y,
  si Mango está instalado, `wlr-randr` y `wlopm`; las opcionales (`matugen`,
  `noise-suppression-for-voice`, `cava`, `ddcutil`) se ofrecen y el README dice cuáles son [38].
- La copia a `/usr/local/share/smooty/shell/` excluye `tests/` [46].

**"Orden y paralelismo"**: en la ola B también tocan archivos de etapas anteriores la
Tarea 6 (`core/src/main.rs`) y la 17 (`shell/bar/Title.qml`) [35].

## Agregado durante la ola B

**Ruling S4-R5 (Mango):** Smooty apunta a la versión actual de Mango (0.19.x). Toda la sintaxis de Mango sale del código de `mangowm/mango` en su última versión.

**Ruling S4-R6 (Hyprland 0.57):** Hyprland 0.57 ya no lee `hyprland.conf`: solo `hyprland.lua` (confirmado en el tag `v0.57.2`: `src/config/` tiene solo el gestor Lua). Se reemplaza la decisión "Hyprland en Lua: no se genera". Nueva **Tarea 32 (ola C)**: generar `hyprland.lua` (y su `personal.lua`) para Hyprland ≥ 0.57, y `hyprland.conf` para las anteriores; también el compositor mínimo de la pantalla de inicio. Brief: `.superpowers/sdd/2026-12-23-smooty-etapa-4/task-32-brief.md`.

**Ruling S4-R8 (logind):** se escucha con `gdbus monitor --system --dest org.freedesktop.login1` (de glib2, que ya trae Qt), no con `busctl --system monitor`: este último necesita permiso de monitor que un usuario común no tiene.

**Ruling S4-R9 (Zen):** el script de recarga es `smooty_recarga.sys.mjs` (módulo de fondo de fx-autoconfig) y registra una hoja de agente con URL `data:` (una hoja de usuario perdería contra la copia que importa `userChrome.css`). En flatpak, que no ve `~/.config`, el CSS de Zen se escribe dentro de `chrome/smooty/` del perfil flatpak y se importa relativo; no se agranda el sandbox. Todo archivo que `sudo` copia sale de una carpeta temporal validada (`sys::files::private_runtime_dir`: carpeta propia, no enlace, modo 0700).
