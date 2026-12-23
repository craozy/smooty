# Smooty, etapa 4 (Ajustes): plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** La ventana de Ajustes con sus 12 secciones y efectos reales: el editor de la barra con arrastre, la configuración del compositor generada por Smooty (atajos, pantalla, bordes, desenfoque y teclado) en los 4 compositores, la pantalla con los 15 s para volver atrás, la energía y el bloqueo por inactividad, las apps predeterminadas, los temas para otras apps (con Neovim y Zen en vivo), el motor matugen, la carpeta de fondos vigilada, la isla del idioma del teclado, el botón `tune` del Centro de control, **la pantalla de inicio de sesión** (greetd + Quickshell) y **el instalador** (`install.sh`), que deja el equipo arrancando en esa pantalla.

**Architecture:**
- **La ventana** se dibuja dentro de la superficie de la barra de cada monitor (`SettingsHost` en `Bar.qml`), debajo de las islas, y nace del botón de Ajustes. El estado (abierta, monitor, sección, maximizada, posición) lo guarda el singleton `Settings`. Cada sección es un QML propio que se carga solo mientras se ve.
- **El núcleo** suma trabajadores con el patrón `spawn_worker` de la etapa 3, cada uno dueño de lo suyo:
  - `config`: genera el archivo del compositor, lo escribe con copia y permiso, recarga, y maneja la captura de atajos y el cambio de idioma del teclado;
  - `display`: lee y aplica la pantalla en vivo, con la cuenta de 15 s y la vuelta atrás (también si se cierra la shell);
  - `themes`: llena las plantillas (sintaxis de matugen) con la paleta y las escribe; instala Neovim y prepara Zen;
  - `logind`: escucha `Lock` y `PrepareForSleep` y bloquea antes de suspender;
  - `ruido`: el filtro de reducción de ruido del micrófono;
  - `wallpapers`: lista la carpeta de fondos mientras se mira.
- **La shell** arma lo que el núcleo escribe (`Gen`), resuelve las apps instaladas y hace la inactividad con `IdleMonitor` (`Idle`).
- **La pantalla de inicio** (`shell/greeter/`) es una configuración aparte de Quickshell que corre como el usuario `greeter` dentro de un compositor mínimo, la arranca greetd con `smooty-greeter` y habla con greetd por `Quickshell.Services.Greetd`. No usa el núcleo: lee los colores y el fondo que el trabajador `greeter` del núcleo deja en `/var/lib/smooty/greeter/`.
- **El instalador** (`install.sh`) instala, compila, escribe la configuración de los compositores (`smooty-core setup`), cambia greetd a `smooty-greeter` y, al final, arranca o reinicia en la pantalla de inicio.

**Tech Stack:** Rust (edition 2024; `serde`, `serde_json`, `image`; `tempfile` en tests), Quickshell + QML (Qt 6; `IdleMonitor`, `Pipewire`, `Bluetooth`, `DesktopEntries`, `IpcHandler`, `Process`), Node 22 (`node:test`). Programas en ejecución: `matugen` (opcional), `zenity` o `kdialog` (opcional), `busctl`, `systemd-inhibit`, `wlr-randr` (Mango), `wlopm` (Mango, opcional), `pipewire` + `noise-suppression-for-voice` (opcional), `xdg-mime`, `xdg-settings`, `sudo`, `gsettings`, `greetd`, `greetd-tuigreet` (respaldo), `systemd-run`, `loginctl`.

**Spec:** `docs/superpowers/specs/2026-12-23-smooty-design.md`.
- **Referencia de valores, textos y comportamiento:** `docs/prototipo/smooty.html`. Lo que importa: el CSS de `#cfg` a `.chip.fly`, `.swi`, `select`, `.mon`, `#keep`, `.thumbs`, `.sw`; y en el JS `SEC`, `IDX`, `KY`, `VW`, `rg`, `op`, `grp`, `rw`, `rx`, `sw`, `sc`, `sR`, `se2`, `vr`, `chip`, `zoneOf`, `mopt`, `lst`, `min`, `nav`, `view`, `cfgPos`, `cfg`, `center`, `anim`, `setMods`, `mvMod`, `disp`, `keepEnd`, `ACT.{reset,max,cfgx,keep,undo,copy,demo}`, el arrastre de `.chip` (`md`, `mdEnd`) y la captura de teclas (`capt`).
- **Planes anteriores:** `docs/superpowers/plans/2026-12-23-smooty-etapa-{2,3}.md` y la bitácora `.superpowers/sdd/2026-12-23-smooty-etapa-2/`.

## Global Constraints

- **Base.** Se arranca desde la punta de `feature/fervent-feynman-wjla8i` **después** de unir la etapa 3. De ella se usan: `spawn_worker`/`Worker<M>` y el despacho de `watch` a trabajadores (`serve.rs`), `cmd::{pipe, feed}`, `sys/pidfile.rs`, `tests/common/mod.rs`, `Dirs`, `Shot`, `Ctl.lock()`/`Ctl.locked`, `tools.js` (`nrm`, `step`), `launcher.js terminalCommand`, `Ipc.qml` como `Scope` con un `IpcHandler` por blanco y los stubs `DesktopEntries`, `Quickshell.screens`, `Process` (`Stub.procesos`), `StdioCollector`, `Wayland/`.
- **Worktrees.** Cada tarea corre en su worktree. Si arranca en `main`: `git reset --hard feature/fervent-feynman-wjla8i` (con el worktree limpio) antes de empezar.
- **Idioma.** La interfaz en español rioplatense, con los textos del prototipo. Las carpetas y archivos que crea Smooty van en inglés (diseño, "Nombres de carpetas").
- **Valores.** Salen del prototipo. Equivalencias: `1rem` = `Config.em`; `--rk` = `Config.c.redondez / 100`; `--df/--ef` = `Ease { kind: "fast" }`; `--ds/--es` = `Ease { kind: "sp" }`; `vw`/`vh` = ancho/alto del monitor / 100; `g` = `Config.c.separacion / 16 * em`; `bar` = `Config.c.alto / 16 * em`.
- **Qué escribe Smooty.** Solo esto:
  - `~/.config/smooty/`: `config.json`, `avisos.json`, `cava.conf`, `pinned/`, `themes/` y, si el compositor no admite incluir, `personal/<compositor>` (lo crea vacío; después es de la persona);
  - `$XDG_RUNTIME_DIR/smooty/`: pids, `clip/` y `ruido.conf`;
  - `<XDG_PICTURES_DIR>/Screenshots/`, `<XDG_VIDEOS_DIR>/Recordings/` y la carpeta de fondos (por defecto `<XDG_PICTURES_DIR>/Wallpapers`, o `~/Pictures/Wallpapers`), donde solo **copia** imágenes elegidas;
  - el archivo principal del compositor (con copia fechada la primera vez y permiso si no es el de fábrica) y su archivo personal **solo si no existe**;
  - `~/.config/nvim` (con copia y permiso), y la línea de importación en `kitty.conf`, `gtk-3.0/gtk.css`, `gtk-4.0/gtk.css` o `qt6ct.conf` **solo si la persona dice que sí** (con copia fechada antes del primer cambio);
  - en Zen: `user.js`, `chrome/userChrome.css`, `chrome/userContent.css`, `chrome/utils/`, `chrome/JS/` del perfil y, con `sudo`, `config.js` y `defaults/pref/config-prefs.js` en su carpeta de instalación;
  - `gsettings` `color-scheme` y `xdg-mime`/`xdg-settings` para las apps predeterminadas;
  - `/var/lib/smooty/greeter/` (`greeter.json`, `wallpaper.jpg`, `host`), solo si la carpeta existe y se puede escribir;
  - con `sudo` y la contraseña de la persona, `/etc/greetd/config.toml` (copia fechada antes del primer cambio) para "Entrar sin contraseña";
  - **solo el instalador**, con `sudo`: `/usr/local/bin/{smooty-core,smooty-greeter}`, `/usr/local/share/smooty/`, `/etc/greetd/config.toml` (copia fechada), `/var/lib/smooty/greeter/` (de la persona, 0755), `/var/cache/smooty-greeter/` (de `greeter`, 0700), activar greetd y desactivar otro gestor de inicio; sin `sudo`, `~/.config/quickshell/smooty` (enlace; lo que hubiera se copia antes) y la configuración de cada compositor con las reglas de la Tarea 6.
- **Nunca se pierde nada.** Todo lo que se reemplaza se copia antes con `<nombre>.bak-<AAAA-MM-DD>` (si existe, `-2`, `-3`…). Se escribe con archivo temporal + `rename`. El archivo personal nunca se toca después de crearlo.
- **Contraseña de Zen y de "Entrar sin contraseña".** Va de la shell al núcleo y a `sudo -S -k` por stdin. No se guarda, no sale en logs ni en errores, y `Debug` la muestra como `***`.
- **Pantalla de inicio.** Solo arranca una sesión si greetd dice que la contraseña es correcta. La contraseña no se guarda, no sale en logs y se borra después de cada intento. Si la pantalla de Smooty no puede arrancar, `smooty-greeter` abre `tuigreet`: **nunca** queda el equipo sin forma de entrar.
- **Pantalla.** Todo cambio aplicado en vivo vuelve atrás solo a los 15 s sin confirmación, también si se cierra la shell (el núcleo revierte al cerrarse su entrada).
- **Solo mientras se ven.** Las secciones se cargan solo mientras se ven. `net` y `wallpapers` se miran solo con su sección abierta. `display_query` se pide al abrir Pantalla.
- **Programas que faltan.** Nada se cae: la opción se muestra desactivada con una nota (matugen, ruido, zenity/kdialog, nvim, Zen) o el núcleo emite un `error` en español.
- **Rust.** Estable ≥ 1.88, sin `unsafe`, **sin dependencias nuevas**: programas externos como subprocesos. Cada trabajador atrapa el pánico por mensaje (`shielded` o `catch_unwind`) y sigue.
- **Rulings vigentes:** lib+bin con módulos en `src/lib.rs`; `qmldir` sin `module` e imports relativos; singletons en `shell/core/`; un singleton no importa un módulo de Quickshell sin stub; Qt 6.4 en el contenedor (sin `QtQuick.Controls`, sin `Qt.labs.folderlistmodel`, `Icon.qml` y `QtQuick.Effects` con `Loader`); `ClippingRectangle` para recortes redondeados; los paneles y la ventana se quedan con su mouse.
- **Commits.** En español, sin líneas de atribución y sin menciones a herramientas de IA. Sin push: lo hace el controlador.
- **Comandos de verificación:**
  - `cd core && cargo test && cargo clippy --all-targets -- -D warnings`
  - `node --test shell/tests/*.test.mjs`
  - `bash shell/tests/lint.sh`
  - `QT_QPA_PLATFORM=offscreen /usr/lib/qt6/bin/qmltestrunner -import shell -import shell/tests/stubs -input shell/tests/<archivo>.qml`

  La salida queda limpia: sin `QWARN` nuevos y sin warnings.

## Review Focus

1. **La pantalla queda negra o rara y nadie confirma.** Puede pasar porque la shell se cierra, el núcleo muere por la entrada cerrada, se cambian dos cosas seguidas o el compositor rechaza el modo. Siempre vuelve a lo que había antes del **primer** cambio sin confirmar. → Tarea 7: `revert_after_deadline`, `second_set_keeps_first_previous`, `eof_reverts_pending`, `apply_error_reports_and_clears`; Tarea 20: `test_keep_bar_counts_and_reverts`.
2. **Se pierde la configuración del compositor de la persona.** Un archivo modificado no se pisa sin permiso; la copia no pisa otra copia; el personal nunca se toca; Hyprland en Lua no se escribe; un error a mitad de escritura deja el archivo viejo. → Tarea 6: `modified_asks_without_force`, `force_backs_up_once`, `personal_created_once_never_overwritten`, `ours_rewritten_without_backup`, `hyprland_lua_is_not_supported`; Tarea 1: `backup_name_skips_existing`, `write_atomic_keeps_old_on_error`.
3. **Los atajos quedan rotos.** Una combinación inválida, dos acciones con la misma tecla, la captura que queda trabada (submapa sin salir) o `Mayús` con un número. → Tarea 3: `invalid_combo_is_skipped_and_reported`; Tarea 6: `capture_resets_on_eof`, `capture_resets_after_timeout`; Tarea 26: `dupes_expand_mods_rows`, `test_capture_timeout_resets`, `test_mods_row_keeps_only_modifiers`.
4. **Plantillas ajenas.** Una plantilla de la comunidad con roles que Smooty no tiene, filtros desconocidos, `<* if *>` anidados o modo claro: nunca entra en pánico, deja lo desconocido igual y lo cuenta. → Tarea 8: `unknown_role_is_left_and_reported`, `if_else_on_mode`, `nested_if`, `light_variant`, `every_matugen_role_resolves`.
5. **Instalar Zen o Neovim sale mal.** Contraseña equivocada, Zen en flatpak, una actualización de Zen que borró el cargador, una configuración de Neovim existente. La contraseña nunca aparece en un mensaje. → Tarea 11: `wrong_password_message`, `password_never_in_errors`, `flatpak_skips_sudo`, `missing_loader_is_reported`; Tarea 10: `existing_config_asks`, `force_moves_old_aside`; Tarea 1: `secret_debug_hides`.

6. **Nadie puede entrar al equipo.** Falta `qs`, no hay compositor para la pantalla de inicio, el compositor mínimo se cae, greetd tenía otra configuración, otro gestor (SDDM) seguía activo, o el instalador se corta a la mitad. Siempre queda una forma de entrar (`tuigreet`) y la copia de `config.toml`. → Tarea 31: `greeter_falls_back_to_tuigreet`, `greeter_falls_back_when_host_dies_fast`, `greetd_config_backed_up_once`, `other_dm_is_disabled`, `dry_run_changes_nothing`, `stops_before_greetd_if_build_fails`; Tarea 30: `test_only_success_launches`, `test_password_cleared_after_failure`.

---

## Decisiones de este plan

- **Hyprland en Lua.** Si existe `~/.config/hypr/hyprland.lua`, Smooty no genera nada y avisa `no_soportado`: "Tu Hyprland usa configuración en Lua: Smooty todavía no la genera." Se genera `hyprland.conf` (hyprlang). La sintaxis de `layerrule` se elige por versión (`j/version`): desde 0.53 `layerrule = blur on, ignore_alpha 0.2, match:namespace smooty-barra`; antes, las dos líneas viejas del README.
- **Base propia.** La base de cada compositor la escribe Smooty con **los mismos valores** que el archivo de fábrica del paquete (huecos, bordes, animaciones, diseño de ventanas, mouse con Super), pero con texto propio: el de Niri es GPL y Smooty es MIT. Va en `core/src/config/base/`.
- **Qué es "de fábrica".** El archivo existente es igual (sin contar espacios al final de las líneas) a uno de estos: Hyprland `/usr/share/hypr/hyprland.conf`; Sway `/etc/sway/config`; Mango `/etc/mango/config.conf`; Niri `/usr/share/doc/niri/default-config.kdl` (todas a verificar en la PC). Si no se encuentra ninguno, el archivo se toma como modificado y se pregunta. "Es de Smooty" = la primera línea es el comentario marca.
- **Permiso.** Clave `generar`:
  - `''` (de fábrica): se escribe si el archivo no existe, es de fábrica o es de Smooty; si no, `preguntar`;
  - `'si'`: igual, y además Smooty ya escribió alguna vez;
  - `'no'`: nunca se escribe; Pantalla aplica en vivo pero no guarda, y Atajos lo dice.
  - Con `preguntar`, la shell avisa una vez por sesión y Atajos muestra la tarjeta "Reemplazar" / "Ahora no".
- **Incluir el personal.** Hyprland `source = ~/.config/hypr/personal.conf`; Sway `include ~/.config/sway/personal.conf`; Mango `source=~/.config/mango/personal.conf` (a verificar); Niri `include "personal.kdl"` desde la 25.11 (a verificar). Si no se puede incluir, se copia al final el contenido de `~/.config/smooty/personal/<compositor>`.
- **Bordes.** Van dentro del archivo generado (activo = `pri`, inactivo = `s3`, texto = `on`, del momento). Cuando cambia la paleta con "Bordes de ventanas" prendido, la shell vuelve a mandar `write_config` (500 ms de espera) y el núcleo recarga.
- **Desenfoque.** Hyprland y Mango (`blur=1`, `blur_layer=1` y `layerrule=noblur:0,layer_name:smooty-barra`, a verificar). En **Sway y Niri** el ajuste se muestra desactivado con una nota ("Sway no desenfoca." / "Niri todavía no desenfoca las capas.").
- **Teclado.** Clave `teclado` (texto XKB, por ejemplo `latam` o `us,es`). Vacía: el núcleo usa la `X11 Layout` de `localectl status` y, si no hay, `us`. Con más de una distribución se suma `grp:alt_shift_toggle` (Alt + Mayús cambia). Se edita en Atajos → "Teclado".
- **Atajos.** La lista vive en el núcleo (`binds.rs`) y llega con el evento `binds`; la shell guarda solo los cambiados (`atajos: {id: "Super + D"}`). Las filas de espacios, foco y mover la ventana editan solo los modificadores (`Super + 1…9`, `Super + flechas`). Tabla completa en la Tarea 3.
- **Capturar una combinación que el compositor ya usa.** Mientras se captura, el núcleo pasa a un submapa/modo vacío `smooty-captura` (Hyprland `submap`, Sway `mode`), que sale solo con Esc, a los 15 s o al cerrarse la shell. En Niri y Mango no hay: la fila lo dice ("En Niri no se puede capturar una combinación que ya está en uso: cambiá primero la otra.").
- **Pantalla.** Una fila "Monitor" (`Seg` con los nombres) aparece si hay más de uno. Escalas 100/125/150/200 %, rotaciones Normal/90°/180° y VRR Nunca/Pantalla completa/Siempre, como el prototipo. "Pantalla completa" vale en Hyprland (`vrr, 2`) y Niri (`on-demand=true`); en Sway y Mango equivale a "Siempre", con nota. En vivo: Hyprland `keyword monitor`, Niri acción `Output`, Sway `output`, Mango `wlr-randr`.
- **Guardar la pantalla.** Al confirmar, `Core.confirmDisplay()` guarda el monitor en `pantallas` y `Gen` vuelve a escribir el archivo. La cuenta autoritativa es la del núcleo; la de la shell es solo para mostrar.
- **Luz cálida "Del atardecer al amanecer".** El núcleo calcula salida y puesta del sol en UTC con la latitud y longitud de la ciudad del clima (geocodificación de Open-Meteo, con caché) y prende o apaga sola. Sin ciudad, la opción va desactivada con la nota "Escribí tu ciudad en Sistema".
- **Reducción de ruido.** Un `pipewire -c $XDG_RUNTIME_DIR/smooty/ruido.conf` propio con `filter-chain` y `librnnoise_ladspa.so`, que crea la entrada "Micrófono sin ruido" y la pone por defecto con `pactl`. Sin el plugin: desactivado, "Hace falta noise-suppression-for-voice". Clave `ruido`, 0 por defecto.
- **Volumen por app.** Los flujos de reproducción de Pipewire, uno por fila, con el nombre de la app. Con "Permitir más de 100 %" (`mas`), los deslizadores llegan a 150 %.
- **Bluetooth.** Filas: conectado ("Conectado" + batería si la da), vinculado ("Vinculado"), visto ("Disponible"). "Buscar dispositivos" alterna `discovering` ("Buscar"/"Parar").
- **Notificaciones por app.** Clave `mudas` (nombres de app). Apagada, la app no muestra aviso en pantalla, pero el aviso queda en la lista. Las filas son las apps del historial más las de `mudas`.
- **Energía.** Tres `IdleMonitor` (bloquear, apagar pantalla, suspender) con `respectInhibitors`, apagados con "Sin suspender" (`Ctl.awake`). Apagar la pantalla: Hyprland `dpms`, Niri `power-off-monitors`, Sway `output * power`, Mango `wlopm` (si no está, `error`). Siempre se bloquea antes de suspender (inhibidor de espera de logind, hasta 4 s) y con `loginctl lock-session`.
- **Apps predeterminadas.** Se reconocen por el primer programa del `Exec`: terminal `kitty`, `foot`; navegador `zen-browser`/`zen`, `firefox`; archivos `folio`; editor `nvim`. Las del instalador van primero; las demás de la categoría (`TerminalEmulator`, `WebBrowser`, `FileManager`, `TextEditor`) después. La terminal se guarda solo en Smooty (no hay estándar) y la usan el atajo, el lanzador y las apps de terminal.
- **Temas para otras apps.** Clave `temas: {kitty, gtk, qt, bordes, nvim, zen}` (0/1; de fábrica 1, 1, 0, 1, 0, 0, como `k0..k3` del prototipo). `sinLinea` guarda a qué apps se les dijo que no a la línea de importación. Plantilla propia: archivo elegido + ruta de salida (`plantillas`, hasta 20).
- **Origen de las plantillas.** Kitty, GTK, Qt y Zen se copian de lucid (`Sn3akyy1/lucid`, MIT) con su aviso al principio. La configuración de Neovim, de `omarchy-nvim` (`omacom/omarchy-pkgs`, MIT) con su aviso. fx-autoconfig (`MrOtherGuy/fx-autoconfig`, MPL-2.0) se incluye con su licencia. Si no se pueden bajar, se escriben con la misma sintaxis y comportamiento y el reporte lo dice. Van **dentro del binario** (`include_str!`).
- **GTK.** La misma plantilla para 3 y 4 (`themes/gtk-3.0.css` y `themes/gtk-4.0.css`). Además `gsettings set org.gnome.desktop.interface color-scheme prefer-dark|prefer-light`.
- **Matugen.** Con motor matugen se esconde "Color principal" (lo elige matugen). Si matugen falla, `error` "matugen: <motivo>" y después la paleta de Smooty. Los roles de las plantillas salen de matugen tal cual.
- **Carpeta de fondos.** La lista el núcleo (fuente `wallpapers`, cada 1 s mientras se mira; no hay `FolderListModel` en Qt 6.4 del contenedor). El "+" abre `zenity` o `kdialog`; la imagen elegida o soltada se **copia** a la carpeta y queda elegida. Sin selector: el "+" abre la carpeta con el gestor de archivos.
- **Selector de lista (`select`).** Sin `QtQuick.Controls`: la lista se abre en una capa de la ventana (`win.overlay`), debajo del control, hasta 7 filas.
- **Restablecer** vuelve a fábrica solo las claves del `DEF` del prototipo (apariencia, barra y movimiento). Lo demás (ciudad, atajos, energía, apps, pantallas, temas) no cambia.
- **Ventana angosta.** No se porta el `@media(max-width:820px)`: un monitor lógico tan angosto no es real.
- **Audio al grabar** (que la etapa 3 dejó como posible opción): no va. El diseño no lo pide en ninguna sección.
- **Isla `lang`.** Es un botón: el clic pasa a la próxima distribución. Se esconde si el compositor no la informa (Mango, a verificar).
- **Botón `tune`** del Centro de control: después de Bloquear, abre o cierra Ajustes en el monitor del panel.
- **IPC nuevo.** `settings toggle` y `settings open <sección>`, donde `<sección>` es una clave de `SEC` o `fondo` (= Apariencia).
- **Pantalla de inicio: greetd + Quickshell, no SDDM** (diseño, "Pantalla de inicio de sesión"). Rutas: QML en `/usr/local/share/smooty/shell/greeter/shell.qml`; guion `/usr/local/bin/smooty-greeter`; configuraciones mínimas en `/usr/local/share/smooty/greeter/<compositor>.conf`; datos en `/var/lib/smooty/greeter/`; estado del greeter (último usuario y sesión) en `/var/cache/smooty-greeter/state.json`.
  - `smooty-greeter` (sh): lee `host` de la carpeta de datos (`hyprland|niri|sway|mango`); si no está instalado, prueba los otros en ese orden. Sin `qs` o sin compositor → `exec tuigreet --time --remember --remember-session`. Si el compositor sale con error antes de 10 s → `tuigreet` también.
  - Compositor mínimo: el teclado (`--layout`), sin atajos (salvo los de Hyprland/Mango para salir del modo de ventanas, ninguno), y al arrancar `sh -c 'qs -p <qml>; <salir>'` con `<salir>` = `hyprctl dispatch exit` / `niri msg action quit --skip-confirmation` / `swaymsg exit` / `mmsg -d quit` (Mango, a verificar).
  - Usuarios: `/etc/passwd` con UID 1000–59999 y un shell que no sea `nologin` ni `false`. Foto: `/var/lib/AccountsService/icons/<usuario>` si existe; si no, la forma con la inicial.
  - Sesiones: los `.desktop` de `/usr/share/wayland-sessions/`; primero los 4 compositores (con los nombres "Hyprland", "Niri", "MangoWC", "Sway"), después las demás. Se lanza el `Exec`.
  - `greeter.json`: `{version: 1, dark, colors: {surface, s1, s2, s3, on, dim, pri, onpri, pric, onpric, ter, onter} | null, wallpaper: "wallpaper.jpg" | "", font, redondez, rebote, velocidad, calma, session, remember}`. Sin el archivo, o con `colors: null`: tema Jacarandá oscuro y fondo liso.
  - Vista previa (Ajustes): `env SMOOTY_GREETER_PREVIEW=1 qs -p <qml>` como un proceso aparte; en vista previa no habla con greetd, Enter muestra "Vista previa: acá se iniciaría la sesión." y Esc la cierra.
- **Claves de config nuevas** (todas con su saneado): `motor 'smooty'`, `carpeta ''`, `hor 'manual'`, `mas 0`, `ruido 0`, `mudas []`, `lk '10'`, `so '12'`, `su 'nunca'`, `nav ''`, `ter ''`, `arc ''`, `ed ''`, `temas {…}`, `sinLinea []`, `plantillas []`, `atajos {}`, `teclado ''`, `generar ''`, `pantallas {}`, `ses ''` (sesión predeterminada: `''` = la del compositor actual), `dmw 1` (mismo fondo y colores), `dmu 1` (recordar el último usuario).
- **Textos nuevos** que no están en el prototipo:
  - "Smooty quiere manejar la configuración de <Compositor>" / "Abrí Ajustes → Atajos para decidir.";
  - tarjeta: "Tu configuración de <Compositor> tiene cambios tuyos. Smooty guarda una copia y la reemplaza. Lo tuyo podés pasarlo a <personal>." con "Reemplazar" y "Ahora no";
  - con `generar 'no'`: "Smooty no maneja la configuración de <Compositor>." con "Dejar que la maneje";
  - Pantalla sin guardar: "Se aplica, pero no se guarda: Smooty no maneja la configuración de <Compositor>.";
  - "Hay otro programa de fondo corriendo: <nombres>" / "Smooty pinta su propio fondo. Sacalo del arranque en tu archivo personal.";
  - "Carpeta de fondos" con "Abrir" y "Cambiar"; "Motor" con "Smooty"/"Matugen" y "Hace falta instalar matugen";
  - "Teclado" / "Distribución" ("Como en XKB: latam, us, es… Con dos, Alt + Mayús cambia.");
  - Zen: "Para cambiar los colores sin reiniciar, Smooty instala fx-autoconfig en la carpeta de Zen y pide tu contraseña. Ese cargador corre cualquier script de la carpeta chrome/JS de tu perfil con acceso total al navegador." con el campo "Contraseña" y "Instalar"; "Zen está instalado como flatpak: los colores se aplican al reabrirlo."; "La contraseña no es correcta."; "Falta el cargador: una actualización de Zen lo borró." con "Instalar de nuevo";
  - Neovim: "Ya tenés una configuración de Neovim. Smooty guarda una copia y pone la suya." con "Reemplazar" y "Cancelar";
  - línea de importación: "¿Agregar la línea en <archivo>?" con "Sí" y "No";
  - "Sumar una plantilla propia" con "Elegir archivo", "Dónde va el resultado" y "Sumar";
  - "Hace falta noise-suppression-for-voice"; "Escribí tu ciudad en Sistema";
  - Inicio de sesión (además de los del prototipo): "La pantalla de inicio de Smooty no está instalada: corré install.sh." (filas desactivadas); "Para cambiar esto, Smooty edita /etc/greetd/config.toml y pide tu contraseña." con el campo "Contraseña" y "Aplicar"; "Vista previa: acá se iniciaría la sesión."; en la pantalla de inicio, "No se pudo verificar la contraseña." (error de greetd) y "Iniciando <sesión>…".

## Orden y paralelismo

| Ola | Tareas | Paralelo |
|---|---|---|
| A | 1, 2 | **sí**: declaran todo lo compartido |
| B | 3 a 19, 29, 30 | **sí, las 19**: cada una toca solo sus archivos. Si hay que limitar, primero 16 a 19 (destraban la ola C) |
| C | 20 a 27, 31 | **sí, las 9**: una sección cada una, y el instalador |
| D | 28 | no |

En la ola B, las únicas que tocan archivos de otra etapa son: la 15 (los 4 adaptadores de `compositor/`), la 18 (`Bar.qml`), la 19 (`launcher.js` y `Launcher.qml`). `serve.rs` lo toca solo la Tarea 1.

## Estructura de archivos

```
core/src/lib.rs                       + pub mod config; pub mod themes;
core/src/main.rs                      + subcomando `config <compositor>` (Tarea 6)
core/src/proto.rs                     + Mode, Monitor, BindAction, ThemeApp, Custom, Secret; eventos y comandos nuevos
core/src/serve.rs                     + trabajadores config, display, themes, logind, ruido, wallpapers; motor de paleta; luz cálida con horario
core/src/compositor/{mod,hyprland,niri,sway,mango}.rs   + Keyboard en State, switch_layout, ayudas de IPC pub(crate)
core/src/config/{mod,keys,binds,hyprland,niri,sway,mango,write,display}.rs
core/src/config/base/{hyprland.conf,niri.kdl,sway.conf,mango.conf}
core/src/themes/{mod,roles,template,matugen,apps,nvim,zen}.rs
core/templates/{kitty.conf,gtk.css,qt6ct.conf,nvim-theme.lua,zen-chrome.css,zen-content.css}
core/assets/nvim/**                   configuración de omarchy-nvim (+ aviso MIT)
core/assets/zen/**                    fx-autoconfig (+ licencia) y smooty_recarga.uc.js
core/src/sys/{date,files,logind,ruido,sun,caps,wallpapers}.rs
core/tests/{config.rs,display.rs,themes.rs}
shell/core/{config.js,core.js,Core.qml,Ctl.qml,qmldir}
shell/core/{Settings.qml,Gen.qml,gen.js,apps.js,Idle.qml,idle.js}
shell/settings/{settings.js,SettingsHost.qml,SettingsWindow.qml,Nav.qml,KeepBar.qml,Overlay.qml}
shell/settings/{editor.js,BarEditor.qml,Chip.qml,keys.js,BindRow.qml,Consent.qml,ThemeRow.qml,Thumbs.qml,Swatches.qml,chooser.js,Chooser.qml,display.js,sound.js,net.js}
shell/settings/sections/{Pantalla,Sonido,Barra,Apariencia,Movimiento,Red,Bluetooth,Avisos,Atajos,Energia,Apps,Sistema}.qml
shell/widgets/{Switch,Select,SetRow,Group,RangeOpt,TextBox}.qml
shell/bar/{Bar.qml,bar.js,Lang.qml,Title.qml}
shell/panels/{Ipc.qml,Control.qml,notifs.js,launcher.js,Launcher.qml}
shell/background/Wallpaper.qml
shell/shell.qml                       + Idle {}, Gen
shell/tests/stubs/Quickshell/{Services/Pipewire,Bluetooth,Wayland/IdleMonitor.qml}
core/src/greeter/{mod,host,sync,auto}.rs   pantalla de inicio: compositor mínimo, datos compartidos, Entrar sin contraseña
core/src/setup.rs                     `smooty-core setup` (Tarea 31)
shell/core/Login.qml                  manda el aspecto a la pantalla de inicio (Tarea 25)
shell/greeter/{shell.qml,Greeter.qml,GreeterState.qml,Look.qml,greeter.js}
shell/tests/stubs/Quickshell/Services/Greetd/{qmldir,Greetd.qml}
install.sh, tools/smooty-greeter, tests/install/{run.sh,fake/*}
```

---

### Task 1: Andamiaje del núcleo (ola A)

**Files:**
- Modify: `core/src/{lib.rs,proto.rs,serve.rs}`, `core/src/compositor/{mod,hyprland,niri,sway,mango}.rs`, `core/src/sys/mod.rs`
- Create: `core/src/config/{mod,keys,binds,hyprland,niri,sway,mango,write,display}.rs`, `core/src/config/base/*` (vacíos), `core/src/themes/{mod,roles,template,matugen,apps,nvim,zen}.rs`, `core/src/sys/{date,files,logind,ruido,sun,caps,wallpapers}.rs`

**Interfaces:**
- Produces (`proto.rs`):
  - `#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)] pub struct Mode { pub width: u32, pub height: u32, pub hz: f64 }`
  - `#[derive(Serialize, Clone, Debug, PartialEq, Default)] pub struct Monitor { pub name: String, pub desc: String, pub modes: Vec<Mode>, pub mode: Mode, pub scale: f64, pub transform: u16, pub vrr: String, pub x: i32, pub y: i32 }` (`transform` en grados 0/90/180/270; `vrr` `"no"|"si"|"juego"`).
  - `pub struct BindAction { pub id: String, pub label: String, pub group: String, pub keys: String, pub mods_only: bool }` (Serialize).
  - `pub struct ThemeApp { pub id: String, pub on: bool, pub linked: bool, pub file: String, pub msg: String }` (Serialize; `file` es el archivo donde iría la línea, vacío si no hay línea).
  - `pub struct Custom { pub input: String, pub output: String }` (Deserialize, Clone, Debug, PartialEq).
  - `pub struct Secret(pub String)`: `Deserialize` transparente, `Clone`, `PartialEq`; `Debug` escribe `Secret(***)`.
  - Eventos nuevos (snake_case): `Caps { os: String, matugen: bool, rnnoise: bool, nvim: bool, zen: String, others: Vec<String>, chooser: String }` (`zen` `""|"nativo"|"flatpak"`; `chooser` `""|"zenity"|"kdialog"`); `Display { outputs: Vec<Monitor>, pending: String }`; `CompositorConfig { state: String, path: String, backup: String, msg: String }` (`state` `"escrito"|"preguntar"|"no_soportado"|"error"`); `Binds { actions: Vec<BindAction> }`; `Keyboard { layouts: Vec<String>, current: usize, short: String }`; `Themes { apps: Vec<ThemeApp> }`; `Zen { state: String, msg: String }`; `Nvim { state: String, backup: String, msg: String }`; `Logind { event: String }` (`"lock"|"sleep"|"wake"`); `Ruido { available: bool, on: bool }`; `Wallpapers { dir: String, files: Vec<String> }`.
  - Pantalla de inicio: evento `Greeter { installed: bool, writable: bool, auto_user: String, msg: String }`; comandos `GreeterSync { look: greeter::Look }` y `GreeterAuto { on: bool, user: String, session: String, password: Secret }`.
  - Comandos: `Palette` suma `#[serde(default)] engine: String`; `Night` suma `#[serde(default)] city: String`; nuevos `WriteConfig { settings: config::Gen, #[serde(default)] force: bool }`, `CaptureBinds { on: bool }`, `SwitchLayout`, `DisplayQuery`, `SetDisplay { output: String, mode: config::OutputCfg }`, `ConfirmDisplay`, `RevertDisplay`, `ScreenPower { on: bool }`, `Themes { apps: Vec<String>, #[serde(default)] custom: Vec<Custom> }`, `ThemeLink { id: String }`, `ZenInstall { password: Secret }`, `NvimInstall { force: bool }`, `SleepReady`, `Ruido { on: bool }`, `WallpaperDir { path: String }`.
- Produces (`config/mod.rs`, **completo**):
  - `#[derive(Deserialize, Clone, Debug, PartialEq, Default)] pub struct Gen { #[serde(default)] pub binds: BTreeMap<String, String>, #[serde(default)] pub apps: Apps, #[serde(default)] pub outputs: BTreeMap<String, OutputCfg>, #[serde(default)] pub keyboard: String, #[serde(default)] pub blur: bool, #[serde(default)] pub borders: Option<Borders> }`
  - `pub struct Apps { pub terminal: String, pub browser: String, pub files: String }` (comandos ya listos; Default, Deserialize con `serde(default)`).
  - `pub struct OutputCfg { pub width: u32, pub height: u32, pub hz: f64, pub scale: f64, pub transform: u16, pub vrr: String }` (Deserialize, Serialize, Default).
  - `pub struct Borders { pub active: String, pub inactive: String, pub text: String }` (`#rrggbb`).
  - `pub struct Ctx { pub version: String, pub include: bool, pub personal: PathBuf, pub personal_text: String, pub layout: String, pub new_rules: bool }` (lo que se sabe del compositor; `layout` ya resuelto).
  - `pub fn comment(kind: Kind) -> &'static str`: `"//"` en Niri, `"#"` en los demás.
  - `pub fn marker(kind: Kind) -> String`: `"<comment> Generado por Smooty. No lo edites: se pisa al cambiar algo en Ajustes. Lo tuyo va en el archivo personal."`
  - `pub fn generate(kind: Kind, gen: &Gen, ctx: &Ctx, binds: &[String]) -> String`: `marker + "\n" + <módulo>::body(gen, ctx, binds)`.
- Produces (stubs que llenan las Tareas 3 a 15; compilan sin warnings y devuelven algo neutro):
  - `keys::{Mod, Combo, parse, render}`, `binds::{Action, ACTIONS, actions, lines}` (firmas en la Tarea 3);
  - `hyprland::body`, `sway::body`, `niri::body`, `mango::body`: `pub fn body(gen: &Gen, ctx: &Ctx, binds: &[String]) -> String`;
  - `write::{ConfigMsg, worker}`: `pub enum ConfigMsg { Write { gen: Gen, force: bool }, Capture(bool), SwitchLayout }`;
  - `display::{DisplayMsg, worker}`: `pub enum DisplayMsg { Query, Set { output: String, mode: OutputCfg }, Confirm, Revert, Power(bool) }`;
  - `themes::{Pal, ThemeMsg, worker}`: `pub struct Pal { pub dark: bool, pub hue: f64, pub chroma: f64, pub style: Style, pub colors: BTreeMap<String, String>, pub other: BTreeMap<String, String>, pub roles: Option<BTreeMap<String, (String, String)>> }` (`other` = la paleta del otro modo; `roles` = rol de matugen → (oscuro, claro), solo con matugen) y `pub enum ThemeMsg { Palette(Pal), Config { apps: Vec<String>, custom: Vec<Custom> }, Link(String), Zen(Secret), Nvim(bool) }`;
  - `themes::matugen::palette(path: &str, style: Style, dark: bool, which: &dyn Fn(&str) -> Option<PathBuf>) -> Result<Pal, String>` (stub: `Err("todavía no")`);
  - `sys::logind::{LogindMsg, worker}` (`pub enum LogindMsg { SleepReady }`), `sys::ruido::{RuidoMsg, worker}` (`pub enum RuidoMsg { Set(bool) }`), `sys::wallpapers::{WallMsg, worker}` (`pub enum WallMsg { Watch(bool), Dir(String) }`);
  - `sys::caps::caps(env: &Env) -> Event`;
  - `greeter::{Look, GreeterMsg, worker, status, DATA, SHARE}`: `pub struct Look { pub same: bool, pub font: String, pub redondez: u32, pub rebote: u32, pub velocidad: u32, pub calma: bool, pub session: String, pub remember: bool }` (Serialize, Deserialize con `serde(default)`, Default, Clone, Debug, PartialEq); `pub enum GreeterMsg { Sync(Look), Palette { pal: Pal, path: Option<String> }, Auto { on: bool, user: String, session: String, password: Secret } }`; `pub fn status() -> Event` (stub: `Greeter` todo en falso); `DATA = "/var/lib/smooty/greeter"`, `SHARE = "/usr/local/share/smooty"`;
  - `greeter::host::config(kind: Kind, layout: &str, qml: &str) -> String` (stub: `""`); `greeter::sync::write(dir: &Path, look: &Look, pal: Option<&Pal>, wall: Option<&Path>) -> Result<(), String>` (stub: `Ok(())`); `greeter::auto::{render, set}` (firmas en la Tarea 29);
  - `setup::run(home: &Path, yes: bool, input: &mut dyn BufRead, out: &mut dyn Write) -> ExitCode` (stub: escribe "todavía no" y da éxito).
  - `sys::sun::Locator::{new() -> Locator, is_night(&mut self, city: &str, now: SystemTime) -> Option<bool>}` (stub: `None`).
- Produces (`sys/date.rs` y `sys/files.rs`, **completos**):
  - `pub fn civil(days: i64) -> (i32, u32, u32)` (días desde 1970-01-01 → año, mes, día); `pub fn day_of_year(secs: u64) -> u32`; `pub fn today() -> String`: `date +%F` con 1 s de límite y, si falla, la fecha UTC.
  - `pub fn backup_name(path: &Path, date: &str) -> PathBuf`: `<nombre>.bak-<date>`; si existe, `-2`, `-3`…
  - `pub fn backup(path: &Path, date: &str) -> io::Result<Option<PathBuf>>`: copia un archivo (o renombra una carpeta) al `backup_name`; `None` si no existía.
  - `pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()>`: crea las carpetas, escribe `<ruta>.smooty-tmp` y la renombra.
- Produces (`compositor/mod.rs`):
  - `#[derive(Serialize, Clone, Debug, PartialEq, Default)] pub struct Keyboard { pub layouts: Vec<String>, pub current: usize }` y `State` suma `pub keyboard: Option<Keyboard>`;
  - `pub fn switch_layout(kind: Kind, env: &Env) -> io::Result<()>` (stub: `Ok(())`);
  - `pub fn short_layout(name: &str) -> String` (stub: las 2 primeras letras en mayúscula).
  - En los adaptadores, `pub(crate)` para las ayudas de IPC que ya existen: `hyprland::request`, `niri::request`, `sway::{connect, request, RUN_COMMAND, GET_OUTPUTS, GET_INPUTS}` (sumar las constantes 3 y 100 si faltan) y `mango::socket_path`.
- Produces (`serve.rs`):
  - `emit_state` emite `Keyboard { layouts, current, short: short_layout(&layouts[current]) }` cuando cambia `state.keyboard` (con `Some`); `Out` suma `keyboard: Option<Keyboard>` y `restart` lo olvida.
  - Trabajadores con `spawn_worker`: `config`, `display`, `themes`, `logind`, `ruido`, `wallpapers`. Despacho:

    | Pedido | Va a |
    |---|---|
    | `write_config` | `ConfigMsg::Write { gen: settings, force }` |
    | `capture_binds`, `switch_layout` | `ConfigMsg::Capture(on)`, `ConfigMsg::SwitchLayout` |
    | `display_query`, `set_display`, `confirm_display`, `revert_display`, `screen_power` | su `DisplayMsg` |
    | `themes`, `theme_link`, `zen_install`, `nvim_install` | su `ThemeMsg` |
    | `sleep_ready` | `LogindMsg::SleepReady` |
    | `ruido` | `RuidoMsg::Set(on)` |
    | `wallpaper_dir`; `watch`/`unwatch` con `source == "wallpapers"` | `WallMsg::Dir`; `WallMsg::Watch(true/false)` |

  - Al arrancar, después de `compositor`: un hilo emite `caps(&env)` y otro `greeter::status()`.
  - Trabajador `greeter` (con `spawn_worker`): `greeter_sync` → `GreeterMsg::Sync(look)`; `greeter_auto` → `GreeterMsg::Auto`; toda paleta emitida le manda también `GreeterMsg::Palette { pal, path }` (el `path` del pedido). Se hace `join` al cerrarse la entrada, como los demás.
  - **Motor de paleta.** `answer_palette` con `engine == "matugen"` y `path`: llama a `matugen::palette`. Con `Ok(pal)` emite la paleta con `colors = pal.colors` y las semillas de Smooty (caché igual que hoy). Con `Err(m)`, emite `Error { "matugen: <m>" }` y sigue con el cálculo de Smooty. Toda paleta emitida manda su `Pal` al trabajador `themes` (`ThemeMsg::Palette`); con Smooty, `other` es `palette_hex(…, !dark)` y `roles` es `None`.
  - **Luz cálida con horario.** El canal pasa a `(bool, u8, String)`. El hilo espera con `recv_timeout(60 s)` y aplica `want = on && (city.is_empty() || locator.is_night(&city, now).unwrap_or(true))` cada vez que llega un pedido o cambia `want`. Lo demás (último pedido, error y luego `night` off, pid) sigue igual.
  - Al cerrarse la entrada: se sueltan los `Sender` y se hace `join` de `config`, `display`, `themes`, `logind`, `ruido` y `wallpapers` antes de `closed` (revertir la pantalla, salir del submapa, cerrar `pipewire`, soltar el inhibidor).

- Produces (`main.rs`): subcomandos `greeter-config <compositor> --layout <xkb> --qml <ruta>` (imprime `greeter::host::config`), `greeter-sync --wallpaper <imagen> [--dir <carpeta>]` (calcula la paleta de Smooty de fábrica —vibrante, oscuro, semilla 0— y llama a `greeter::sync::write` con un `Look` de fábrica: `same: true`, `font "Google Sans Flex"`, `redondez 100`, `rebote 50`, `velocidad 100`, `remember: true`) y `setup [--yes]` (llama a `setup::run`). El texto de uso los nombra.
- [ ] **Step 1: Tests que fallan.**
  - `proto.rs`:
    - `greeter_commands_parse`: `{"cmd":"greeter_sync","look":{"same":true,"session":"niri"}}` (lo demás de fábrica); `{"cmd":"greeter_auto","on":true,"user":"ana","session":"Hyprland","password":"x"}`; el `Debug` de este último no contiene `"x"` dentro de la contraseña (muestra `***`).
    - `stage_four_commands_parse`: `{"cmd":"write_config","settings":{"binds":{"run":"Super + Espacio"},"blur":true}}` (`force` false, `apps` vacías); `{"cmd":"set_display","output":"DP-1","mode":{"width":2560,"height":1440,"hz":144.0,"scale":1.5,"transform":90,"vrr":"juego"}}`; `{"cmd":"zen_install","password":"x"}`; `{"cmd":"palette","path":null,"hue":1,"chroma":0.1,"seed":0,"style":"vibrante","dark":true}` da `engine == ""`; `{"cmd":"night","on":true,"warm":60}` da `city == ""`; `{"cmd":"themes","apps":["kitty"]}`.
    - `secret_debug_hides`: `format!("{:?}", Command::ZenInstall{password: Secret("clave".into())})` no contiene `clave` y contiene `***`.
    - `display_event_serializes`: `Display { outputs: [Monitor{name:"DP-1", …}], pending:"" }` da `{"ev":"display","outputs":[{"name":"DP-1",…}],"pending":""}`.
  - `sys/date.rs`: `civil(0) == (1970,1,1)`, `civil(20810) == (2026,12,23)`, `day_of_year` del 2026-12-23 00:00 UTC (1797984000) `== 357`.
  - `sys/files.rs`: `backup_name_skips_existing` (con `a.conf.bak-2026-12-23` creado, da `…-2`; con ese también, `…-3`); `backup_copies_and_renames_dirs`; `write_atomic_keeps_old_on_error` (con la carpeta de destino de solo lectura, da `Err` y el archivo viejo sigue igual y no queda el `.smooty-tmp`).
  - `config/mod.rs`: `generate_starts_with_marker` (Niri con `//`, Sway con `#`).
  - `serve.rs`: `keyboard_change_is_emitted_once` (dos estados con el mismo `Keyboard` dan un solo evento `keyboard`, con `short`).
  - `tests/serve.rs`: `stage_four_commands_parse_in_serve` (se mandan todos los comandos nuevos, válidos, y después una línea inválida: hasta el `error` de "pedido inválido" de esa línea no llega ningún otro `error` de pedido inválido); `caps_is_emitted_at_start` (llega un evento `caps`).
- [ ] **Step 2:** `cd core && cargo test`. Esperado: FAIL (no compila).
- [ ] **Step 3: Implementar** según las Interfaces. Módulos en `lib.rs`, `config/mod.rs`, `themes/mod.rs` y `sys/mod.rs`.
- [ ] **Step 4:** `cd core && cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: todo pasa, también los tests de la luz cálida, el portapapeles y la grabación.
- [ ] **Step 5: Commit:** `git commit -m "Andamiaje del núcleo para la etapa 4" -- core`

### Task 2: Andamiaje de la shell (ola A)

**Files:**
- Modify: `shell/core/{config.js,core.js,Core.qml,Ctl.qml,qmldir}`, `shell/bar/{bar.js,Bar.qml}`, `shell/panels/{Ipc.qml,Control.qml}`, `shell/background/Wallpaper.qml`, `shell/shell.qml`, `shell/tests/stubs/Quickshell/Wayland/qmldir`, tests existentes que cambien (`config.test.mjs`, `core.test.mjs`, `bar.test.mjs`)
- Create: `shell/core/{Settings.qml,Gen.qml,Idle.qml}` (estos dos, stubs), `shell/settings/settings.js`, `shell/settings/SettingsHost.qml` (stub), `shell/settings/sections/*.qml` (12 stubs), `shell/bar/Lang.qml` (stub), stubs de tests `shell/tests/stubs/Quickshell/Services/Pipewire/{qmldir,Pipewire.qml,PwObjectTracker.qml}`, `shell/tests/stubs/Quickshell/Bluetooth/{qmldir,Bluetooth.qml}`, `shell/tests/stubs/Quickshell/Wayland/IdleMonitor.qml`, tests `shell/tests/{settings.test.mjs,tst_settings_state.qml}`

**Interfaces:**
- Produces (`config.js`):
  - `DEF` suma las claves de "Decisiones" con esos valores; `temas: {kitty:1, gtk:1, qt:0, bordes:1, nvim:0, zen:0}`.
  - `MIN = [['nunca','Nunca'],['1','1 minuto'],['5','5 minutos'],['10','10 minutos'],['12','12 minutos'],['20','20 minutos'],['30','30 minutos'],['60','1 hora']]` (el `min` del prototipo).
  - `ENUMS` suma `motor ['smooty','matugen']`, `hor ['manual','sol']`, `mas [0,1]`, `ruido [0,1]`, `lk`/`so`/`su` (valores de `MIN`) y `generar ['','si','no']`. `STRINGS` suma `carpeta, nav, ter, arc, ed, teclado`.
  - Saneado de las compuestas (lo inválido se descarta, no tira):
    - `mudas`, `sinLinea`: textos no vacíos, sin repetir;
    - `temas`: solo las 6 claves, 0 o 1; las que falten, de fábrica;
    - `atajos`: claves y valores de texto, valor de hasta 60 caracteres;
    - `pantallas`: nombre → `{w, h, hz, escala, rot, vrr}` con `w`, `h` enteros > 0, `hz > 0`, `escala` entre 50 y 300, `rot` en 0/90/180/270 y `vrr` en `no|juego|si`;
    - `plantillas`: hasta 20 `{entrada, salida}` de texto no vacío.
- Produces (`core.js`):
  - `initial()` suma `greeter: null` (con su `reduce` `withEvent`), `caps: null`, `display: {outputs: [], pending: ''}`, `compositorConfig: null`, `binds: []`, `keyboard: null`, `themes: []`, `zen: {state:'', msg:''}`, `nvim: {state:'', backup:'', msg:''}`, `ruido: {available:false, on:false}`, `wallpapers: {dir:'', files:[]}`.
  - `reduce`: `caps`, `display`, `keyboard`, `zen`, `nvim`, `ruido`, `wallpapers` con `withEvent`; `compositor_config` → `compositorConfig`; `binds` → `event.actions`; `themes` → `event.apps`. `logind` no cambia el estado.
  - `paletteRequest` suma `engine: c.fuente === 'wallpaper' ? c.motor : 'smooty'`. `nightRequest` suma `city: c.hor === 'sol' ? c.city.trim() : ''`.
  - `themesRequest(c) -> {cmd:'themes', apps: [ids con 1 en temas, salvo 'bordes'], custom: plantillas → {input: entrada, output: salida}}`.
  - `startCommands` suma `themesRequest(c)` y, con `ruido === 1`, `{cmd:'ruido', on:true}`.
  - `greeterLook(c, compositor) -> {same: c.dmw === 1, font: c.letra, redondez: c.redondez, rebote: c.rebote, velocidad: c.velocidad, calma: c.calma === 'si', session: c.ses || compositor, remember: c.dmu === 1}`.
  - `savedDisplays(pantallas, m, vrr) -> pantallas`: copia nueva con `pantallas[m.name] = {w: m.mode.width, h: m.mode.height, hz: m.mode.hz, escala: Math.round(m.scale*100), rot: m.transform, vrr: vrr || m.vrr}`.
- Produces (`Core.qml`):
  - Propiedades con los nombres de `initial()` nuevos (en la lista de las que se asignan si cambian) y `signal logind(string event)` (se emite con cada evento `logind`).
  - Funciones (cada una manda su comando):

    | Función | Comando |
    |---|---|
    | `writeConfig(settings, force)` | `write_config` |
    | `captureBinds(on)`, `switchLayout()` | `capture_binds`, `switch_layout` |
    | `queryDisplay()`, `setDisplay(output, mode)`, `revertDisplay()`, `screenPower(on)` | `display_query`, `set_display`, `revert_display`, `screen_power` |
    | `confirmDisplay()` | `confirm_display`; además, si hay `display.pending`, `Config.set('pantallas', K.savedDisplays(…, el monitor pendiente, _vrrPedido))` |
    | `setThemes(apps, custom)`, `themeLink(id)`, `zenInstall(password)`, `nvimInstall(force)` | `themes`, `theme_link`, `zen_install`, `nvim_install` |
    | `sleepReady()`, `setRuido(on)`, `wallpaperDir(path)` | `sleep_ready`, `ruido`, `wallpaper_dir` |
    | `greeterSync(look)`, `greeterAuto(on, user, session, password)` | `greeter_sync`, `greeter_auto` (la contraseña no queda en ninguna propiedad) |

    `setDisplay` guarda `mode.vrr` en `_vrrPedido`. `zenInstall` no guarda la contraseña en ninguna propiedad.
- Produces (`settings.js`, **completo**, `.import "../panels/tools.js" as T`):
  - `SEC`: las 12 del prototipo, `[clave, título, ícono]`. `FILES`: clave → `sections/<Archivo>.qml` (`pantalla→Pantalla`, `sonido→Sonido`, `barra→Barra`, `apariencia→Apariencia`, `movimiento→Movimiento`, `red→Red`, `bluetooth→Bluetooth`, `avisos→Avisos`, `atajos→Atajos`, `energia→Energia`, `apps→Apps`, `sistema→Sistema`).
  - `IDX`: el del prototipo más `['Monitor','pantalla']`, `['Motor de color, matugen','apariencia']`, `['Carpeta de fondos','apariencia']`, `['Cantidad de espacios','barra']`, `['Distribución del teclado','atajos']`, `['Configuración del compositor','atajos']`, `['Terminal predeterminada','apps']`, `['Neovim','apps']`, `['Zen Browser','apps']`, `['Plantilla propia','apps']`, `['Notificaciones por app','avisos']`, `['Sin suspender','energia']`, `['Tapas de discos','sistema']`, `['Copiar la configuración','sistema']`.
  - `resolve(name) -> {tab, jump} | null`: una clave de `SEC` da `{tab: name, jump: ''}`; `fondo` da `{tab: 'apariencia', jump: 'fondo'}`; otra cosa, `null`.
  - `search(q) -> [{label, tab, icon, short}]`: `IDX` filtrado con `T.nrm(label).includes(T.nrm(q.trim()))`, hasta 10; `short` = la primera palabra del título de la sección.
  - `size(W, H, em, c) -> {w, h}`: `w = min(66em, W − 2g)`, `h = min(46em, H − bar − 3g − 4.2em)`.
  - `maxRect(W, H, em, c) -> {x, y, w, h}`: `x = g`, `y = abajo ? g : bar + 2g`, `w = W − 2g`, `h = H − bar − 3g`.
  - `clampPos(x, y, w, W, H, g) -> {x, y}`: `x` entre `g − w + 160` y `W − 120`; `y` entre `g` y `max(g, H − 90)` (`cfgPos`).
  - `centerPos(W, H, w, h, em, c) -> {x, y}`: `x = (W − w)/2`; `y = abajo ? 4.2em : bar + 2g + max(0, (H − bar − 3g − 4.2em − h)/2)` (`center`).
  - `VERSION = '0.4'`.
- Produces (`Settings.qml`, singleton):
  - `shown`, `screen`, `tab: 'barra'`, `jump: ''`, `max: false`, `moved: false`, `x`, `y`, `query: ''`, `capturing: false`.
  - `open(section, screen)`: `Panels.close()`; si `S.resolve(section)`, toma `tab` y `jump`; `screen = screen || Panels.focusedScreen()`; si no estaba abierta, `moved = false`; `shown = true`.
  - `toggle(screen)`: si `shown` y (`!screen` o `screen === this.screen`) → `close()`; si no, `open('', screen)`.
  - `close()`: `shown = false`, `capturing = false`. `max` no cambia (como el prototipo).
- Produces (`bar.js`): `LABEL` = `MO` del prototipo como `{clave: [nombre, ícono]}`; `MO.lang = ['#p-lang', 'Lang.qml']`.
- Produces (`Bar.qml`):
  - `SettingsHost { id: ajustes; bar: bar; anchors.fill: parent }` declarado **antes** de `fila` (queda debajo de las islas y de los paneles). Su `region` (un `Item`) entra en `mask.regions` cuando `ajustes.visibleHere`.
  - `keyboardFocus`: `Exclusive` si `Settings.capturing && ajustes.visibleHere` o `host.typing`; si no, `OnDemand` si `host.busy || ajustes.visibleHere`; si no, `None`.
  - La isla `set` llama a `Settings.toggle(bar.screen.name)` con `activated` (no abre un panel).
- Produces (`Ipc.qml`): blanco `settings` con `toggle(): void` → `Settings.toggle('')` y `open(section: string): void` → `Settings.open(section, '')`.
- Produces (`Control.qml`): `Btn { objectName: "ajustes"; square: true; icon: "tune" }` después de Bloquear: `Settings.toggle(Panels.shown.screen || Panels.focusedScreen())`.
- Produces (`Ctl.qml`): `signal wallFrom(string screen, real x, real y)`. `Wallpaper.qml` lo escucha y, si `screen` es el suyo, pone `origin` en `(x, y)`.
- Produces (`shell.qml`): `Idle {}` y `Login {}` una vez fuera del `Variants`, y `Component.onCompleted: Gen.start()`.
- Stubs de contenido:
  - `Gen.qml`: `Singleton { function start() {} }`;
  - `Idle.qml` y `Login.qml`: `Scope {}` (`qmldir` suma `Login 1.0 Login.qml`);
  - `SettingsHost.qml`: `Item { property var bar; readonly property bool visibleHere: false; readonly property Item region: this }`;
  - cada sección: `Column { property var win }`;
  - `Lang.qml`: `Island { shown: false }`.
- Stubs de tests:
  - `Pipewire` (singleton): `nodes: ({values: []})`, `defaultAudioSink`, `defaultAudioSource`, `preferredDefaultAudioSink`, `preferredDefaultAudioSource`, `ready: true`; `PwObjectTracker { property var objects }`.
  - `Bluetooth` (singleton): `defaultAdapter: null`, `devices: ({values: []})`.
  - `IdleMonitor`: `QtObject { property real timeout; property bool enabled: true; property bool respectInhibitors; property bool isIdle }`.
  - `Greetd` (singleton, para la Tarea 30): `available: true`, `state`, `user`, `createSession(user)`, `respond(text)`, `cancelSession()`, `launch(command, env)`, señales `authMessage(string message, bool error, bool responseRequired, bool echoResponse)`, `authFailure(string message)`, `readyToLaunch()`, `launched()`, `error(string message)`; guarda lo que recibe en `Stub` para que los tests lo miren. Los nombres se confirman contra la fuente de `Quickshell.Services.Greetd` al implementar.

- [ ] **Step 1: Tests que fallan.**
  - `config.test.mjs`: `stage_four_defaults` (todas las claves nuevas con su valor); `sanitize_compound_keys` (con `mudas: ['a','a',3]` da `['a']`; `temas: {kitty:5, otro:1}` da el de fábrica con `kitty:1`; `pantallas: {'DP-1': {w:2560,h:1440,hz:144,escala:150,rot:90,vrr:'juego'}, 'X': {w:-1}}` conserva solo `DP-1`; `atajos: {run: 7}` da `{}`; 25 plantillas dan 20).
  - `core.test.mjs`: `reduce_stage_four_events` (cada evento nuevo va a su clave; `binds` guarda `actions`; `logind` no cambia nada); `palette_request_engine` (`motor:'matugen'` con `fuente:'tema'` da `engine:'smooty'`); `night_request_city` (con `hor:'sol'` y `city:' Salta '` da `city:'Salta'`; con `manual`, `''`); `themes_request` (`temas` de fábrica da `apps:['kitty','gtk']`); `saved_displays` (el monitor `{name:'DP-1', mode:{width:2560,height:1440,hz:143.9}, scale:1.25, transform:0, vrr:'si'}` con `vrr 'juego'` da `{w:2560,h:1440,hz:143.9,escala:125,rot:0,vrr:'juego'}` y no toca otras claves).
  - `settings.test.mjs`: `sec_and_files_match_prototype` (12 claves en orden, cada una con su archivo); `resolve_aliases`; `search_finds_accents_and_caps_ten` (`'resolucion'` encuentra "Resolución" con `short 'Pantalla'`; `'a'` da 10); `size_max_clamp_center` (con `W 2560, H 1440, em 16`, `c` de fábrica: `size = {w:1056, h:736}`; `maxRect.y === 56`; `clampPos(-5000, -10, 1056, 2560, 1440, 8)` da `{x:-888, y:8}`; `centerPos` da `x 752` y `y = 56 + max(0,(1440−40−24−67.2−736)/2)`).
  - `bar.test.mjs`: `labels_match_prototype_mo`; `lang_has_file`.
  - `tst_settings_state.qml` (con `Config.leido`):
    - `Settings.open('fondo', 'DP-1')` deja `tab 'apariencia'`, `jump 'fondo'`, `screen 'DP-1'`, `shown`; con un panel abierto antes, `Panels.current === ''`.
    - `toggle('DP-1')` cierra; `toggle('HDMI-A-1')` con ella abierta en `DP-1` la mueve a `HDMI-A-1`.
    - `Core.zenInstall('clave')` manda `{"cmd":"zen_install","password":"clave"}` y ninguna propiedad de `Core` contiene `clave`.
    - `Core.setDisplay('DP-1', {...vrr:'juego'})`, luego el evento `display` con `pending:'DP-1'` y luego `Core.confirmDisplay()` dejan `Config.c.pantallas['DP-1'].vrr === 'juego'` y mandan `confirm_display`.
    - El evento `{"ev":"logind","event":"lock"}` emite `Core.logind('lock')` (`SignalSpy`).
- [ ] **Step 2:** `node --test shell/tests/*.test.mjs`. Esperado: FAIL.
- [ ] **Step 3: Implementar** según las Interfaces. `qmldir` suma `singleton Settings`, `singleton Gen` e `Idle 1.0 Idle.qml`.
- [ ] **Step 4: Verificar.** `node --test …`, `lint.sh` y `qmltestrunner` sobre **todos** los `tst_*.qml` (siguen pasando `tst_bar`, `tst_power`, `tst_ipc`, `tst_panel_host`), sin `QWARN` nuevos.
- [ ] **Step 5: Commit:** `git commit -m "Andamiaje de la shell para la etapa 4" -- shell`

---

### Task 3: Notación de teclas y lista de atajos (ola B)

**Files:** `core/src/config/{keys.rs,binds.rs}`

**Interfaces:**
- Consumes: `Kind`, `Apps`, `BindAction` (Tarea 1).
- Produces (`keys.rs`):
  - `pub enum Mod { Super, Ctrl, Alt, Shift }`; `pub struct Combo { pub mods: Vec<Mod>, pub key: String }`.
  - `pub fn parse(s: &str) -> Result<Combo, String>`: partes separadas por `+` con espacios opcionales. Modificadores `Super`, `Ctrl`, `Alt`, `Mayús`, en cualquier orden; se guardan en ese orden. La tecla es la última parte y no puede faltar. Error: `"combinación inválida: <s>"`.
  - `pub fn parse_mods(s: &str) -> Result<Vec<Mod>, String>`: solo modificadores, al menos uno.
  - `pub fn render(kind: Kind, c: &Combo) -> Result<String, String>`:

    | Compositor | Forma | Modificadores (Super, Ctrl, Alt, Mayús) |
    |---|---|---|
    | Hyprland | `SUPER SHIFT, S` | `SUPER CTRL ALT SHIFT` |
    | Niri | `Super+Shift+S` | `Super Ctrl Alt Shift` |
    | Sway | `Mod4+Shift+s` | `Mod4 Control Mod1 Shift` |
    | Mango | `SUPER+SHIFT,s` | `SUPER CTRL ALT SHIFT` |

    Teclas: letra → mayúscula en Hyprland y Niri, minúscula en Sway y Mango; dígitos igual; `Espacio`→`space`, `Enter`→`Return`, `Esc`→`Escape`, `Impr`→`Print`, `←↑→↓`→`Left Up Right Down`, `,`→`comma`, `.`→`period`, `Tab`→`Tab`, `Retroceso`→`BackSpace`, `Supr`→`Delete`, `F1`…`F12` igual. Otra tecla: `Err("no conozco la tecla <k>")`.
- Produces (`binds.rs`):
  - `pub struct Action { pub id: &'static str, pub label: &'static str, pub group: &'static str, pub keys: &'static str, pub mods_only: bool }` y `pub const ACTIONS: &[Action]`, en este orden:

    | id | Etiqueta | Grupo | Defecto | Hace |
    |---|---|---|---|---|
    | run | Launcher | shell | Super + Espacio | `panel toggle run` |
    | terminal | Abrir la terminal | shell | Super + Enter | `apps.terminal` |
    | navegador | Abrir el navegador | shell | Super + Mayús + B | `apps.browser` |
    | archivos | Abrir el gestor de archivos | shell | Super + Mayús + F | `apps.files` |
    | fondo | Elegir fondo de pantalla | shell | Super + Mayús + W | `settings open fondo` |
    | area | Capturar área | shell | Super + Mayús + S | `shot area` |
    | pantalla | Capturar pantalla | shell | Mayús + Impr | `shot screen` |
    | grabar | Grabar | shell | Super + Impr | `rec toggle` |
    | bloquear | Bloquear | shell | Super + L | `lock lock` |
    | energia | Panel de energía | shell | Super + Esc | `panel toggle pow` |
    | ctl | Centro de control | shell | Super + D | `panel toggle ctl` |
    | clip | Portapapeles | shell | Super + V | `panel toggle clip` |
    | notes | Notificaciones | shell | Super + N | `panel toggle notes` |
    | ajustes | Ajustes | shell | Super + , | `settings toggle` |
    | cerrar | Cerrar la ventana activa | ventanas | Super + Q | compositor |
    | completa | Pantalla completa | ventanas | Super + F | compositor |
    | flotante | Ventana flotante | ventanas | Super + Mayús + Espacio | compositor |
    | foco | Mover el foco | ventanas | Super (+ flechas) | compositor |
    | mover | Mover la ventana | ventanas | Super + Mayús (+ flechas) | compositor |
    | espacio | Ir a un espacio | espacios | Super (+ 1…9) | compositor |
    | llevar | Llevar la ventana a un espacio | espacios | Super + Mayús (+ 1…9) | compositor |
    | salir | Salir de la sesión | ventanas | Super + Mayús + E | compositor |

    `mods_only` vale para `foco`, `mover`, `espacio` y `llevar`. Lo de la shell es `qs -c smooty ipc call <…>`.
  - Acciones del compositor:

    | id | Hyprland | Niri | Sway | Mango |
    |---|---|---|---|---|
    | cerrar | `killactive` | `close-window` | `kill` | `killclient` |
    | completa | `fullscreen` | `fullscreen-window` | `fullscreen toggle` | `togglefullscreen` |
    | flotante | `togglefloating` | `toggle-window-floating` | `floating toggle` | `togglefloating` |
    | salir | `exit` | `quit` | `exit` | `quit` |
    | foco ←→↑↓ | `movefocus, l/r/u/d` | `focus-column-left/right`, `focus-window-up/down` | `focus left/right/up/down` | `focusdir,left/right/up/down` |
    | mover ←→↑↓ | `movewindow, l/r/u/d` | `move-column-left/right`, `move-window-up/down` | `move left/…` | `exchange_client,left/…` |
    | espacio N | `workspace, N` | `focus-workspace N` | `workspace number N` | `view,N` |
    | llevar N | `movetoworkspace, N` | `move-column-to-workspace N` | `move container to workspace number N` | `tag,N` |

  - Líneas: Hyprland `bind = <combo>, exec, <cmd>` o `bind = <combo>, <acción>`; Niri `<combo> { spawn "sh" "-c" "<cmd>"; }` o `<combo> { <acción>; }` (con comillas escapadas); Sway `bindsym <combo> exec <cmd>` o `bindsym <combo> <acción>`; Mango `bind=<combo>,spawn,<cmd>` o `bind=<combo>,<acción>`.
  - `pub fn actions(kind: Option<Kind>) -> Vec<BindAction>`: `ACTIONS` como `BindAction`; en Niri la de `flotante` sigue (Niri ≥ 25.01).
  - `pub fn lines(kind: Kind, overrides: &BTreeMap<String, String>, apps: &Apps) -> (Vec<String>, Vec<String>)`: líneas y errores. Usa el cambio de la persona si hay, si no el defecto. Las `mods_only` se expanden (1…9; las 4 flechas). Una combinación inválida o una app vacía se saltea y suma un error con la etiqueta.

- [ ] **Step 1: Tests que fallan** (unitarios en cada archivo):
  - `parse_orders_mods`: `"Mayús + Super + s"` da `mods [Super, Shift]` y `key "S"`; `"Super+,"` vale; `"Super + "` y `"Hiper + A"` dan `Err`.
  - `render_each_compositor`: `Super + Mayús + S` da `SUPER SHIFT, S`, `Super+Shift+S`, `Mod4+Shift+s`, `SUPER+SHIFT,s`; `Mayús + Impr` en Sway da `Shift+Print`; `Super + Espacio` en Hyprland da `SUPER, space`.
  - `actions_match_design_table`: 22 acciones, ids en orden; `run` con `Super + Espacio` y `ajustes` con `Super + ,`.
  - `lines_expand_workspaces`: en Hyprland sin cambios hay `bind = SUPER, 1, workspace, 1` … `9` y `bind = SUPER SHIFT, 9, movetoworkspace, 9`.
  - `lines_use_overrides_and_apps`: con `{"ctl":"Super + C"}` y `terminal "kitty"`: Sway tiene `bindsym Mod4+c exec qs -c smooty ipc call panel toggle ctl` y `bindsym Mod4+Return exec kitty`.
  - `niri_spawn_quotes`: `apps.browser = "zen-browser --private-window"` da `Super+Shift+B { spawn "sh" "-c" "zen-browser --private-window"; }`.
  - `invalid_combo_is_skipped_and_reported`: `{"run":"Hiper + X"}` no da línea de `run` y un error que contiene "Launcher".
  - `empty_app_is_reported`.
- [ ] **Step 2:** `cargo test config::`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Atajos: notación de Smooty y líneas para cada compositor" -- core/src/config/keys.rs core/src/config/binds.rs`

### Task 4: Generador de Hyprland y Sway (ola B)

**Files:** `core/src/config/{hyprland.rs,sway.rs}`, `core/src/config/base/{hyprland.conf,sway.conf}`

**Interfaces:**
- Consumes: `Gen`, `Ctx`, `OutputCfg`, `Borders` (Tarea 1). Recibe las líneas de atajos ya armadas.
- Produces: `hyprland::body` y `sway::body`, que arman el texto en este orden:

  | Parte | Hyprland | Sway |
  |---|---|---|
  | arranque | `exec-once = qs -c smooty` | `exec qs -c smooty` |
  | monitores | `monitor = DP-1, 2560x1440@144, auto, 1.5, transform, 1, vrr, 2` por cada uno, y al final `monitor = , preferred, auto, 1` | `output DP-1 mode 2560x1440@144Hz scale 1.5 transform 90 adaptive_sync on` |
  | teclado | `input { kb_layout = <layout> [kb_options = grp:alt_shift_toggle] }` | `input type:keyboard { xkb_layout <layout> [xkb_options grp:alt_shift_toggle] }` |
  | base | `BASE` (`include_str!("base/hyprland.conf")`) | `BASE` |
  | bordes | `general { col.active_border = rgb(rrggbb); col.inactive_border = rgb(rrggbb) }` | `client.focused <a> <a> <t> <a> <a>` y `client.unfocused <i> <i> <t> <i> <i>` |
  | desenfoque | con `blur`: la regla según `ctx.new_rules` | nada |
  | atajos | las líneas | las líneas |
  | captura | `submap = smooty-captura` / `bind = , Escape, submap, reset` / `submap = reset` | `mode "smooty-captura" { bindsym Escape mode "default" }` |
  | personal | `source = <ctx.personal>` si `include`; si no, `ctx.personal_text` | `include <ctx.personal>` o el texto |

  - `hz` se escribe con hasta 3 decimales, sin ceros al final (`144`, `143.998`). `scale` igual (`1.25`). Hyprland: `transform` 0/90/180/270 → 0/1/2/3; `vrr` `no|si|juego` → 0/1/2. Sway: `adaptive_sync on` con `si` o `juego`; `off` con `no`.
  - La base tiene: entrada (sin teclado), huecos, bordes, redondez, animaciones y desenfoque (Hyprland), diseño de ventanas, mouse con Super (mover con el izquierdo, redimensionar con el derecho), todo con los valores del archivo de fábrica del paquete. No tiene atajos de teclado ni arranques.

- [ ] **Step 1: Tests que fallan** (unitarios; `Ctx` y `Gen` armados a mano):
  - `hyprland_full_order`: las partes aparecen en el orden de la tabla (con `find` en el texto).
  - `hyprland_monitor_line`: el ejemplo de la tabla para `{2560,1440,144.0,1.5,90,"juego"}`.
  - `hyprland_blur_by_version`: `new_rules` da `layerrule = blur on, ignore_alpha 0.2, match:namespace smooty-barra`; sin `new_rules`, `layerrule = blur, smooty-barra` y `layerrule = ignorealpha 0.2, smooty-barra`; sin `blur`, ninguna `layerrule`.
  - `hyprland_two_layouts_add_toggle`: `layout "us,es"` suma `kb_options`.
  - `sway_output_and_borders`: la línea de la tabla y `client.focused #aabbcc #aabbcc #112233 #aabbcc #aabbcc`.
  - `inline_personal_without_include`: con `include: false` y `personal_text "bindsym Mod4+x kill"`, esa línea va al final y no hay `include`.
  - `hz_and_scale_format`: `143.998` y `1.25` sin ceros de más.
- [ ] **Step 2:** `cargo test config::`. Esperado: FAIL.
- [ ] **Step 3: Implementar** y escribir las dos bases.
- [ ] **Step 4:** `cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Configuración generada de Hyprland y Sway" -- core/src/config/hyprland.rs core/src/config/sway.rs core/src/config/base`

### Task 5: Generador de Niri y Mango (ola B)

**Files:** `core/src/config/{niri.rs,mango.rs}`, `core/src/config/base/{niri.kdl,mango.conf}`

**Interfaces:**
- Consumes: igual que la Tarea 4.
- Produces: `niri::body` y `mango::body`, en este orden:

  | Parte | Niri | Mango (a verificar en la PC) |
  |---|---|---|
  | arranque | `spawn-at-startup "qs" "-c" "smooty"` | `exec_once=qs -c smooty` |
  | monitores | `output "DP-1" { mode "2560x1440@144.000"; scale 1.5; transform "90"; variable-refresh-rate on-demand=true }` | `monitorrule=DP-1,0.55,1,tile,<t>,1.5,0,0,2560,1440,144` (`t` 0–3) |
  | teclado | `input { keyboard { xkb { layout "<l>"; [options "grp:alt_shift_toggle"] } } }` | `xkb_rules_layout=<l>` (+ `xkb_rules_options=grp:alt_shift_toggle`) |
  | base | `BASE` | `BASE` |
  | bordes | dentro del bloque `layout { … focus-ring { active-color "#…"; inactive-color "#…" } }` que arma el generador (la base no tiene `layout`) | `focuscolor=0xrrggbbff` y `bordercolor=0xrrggbbff` |
  | desenfoque | nada (Decisiones) | con `blur`: `blur=1`, `blur_layer=1` y `layerrule=noblur:0,layer_name:smooty-barra` |
  | atajos | `binds { … }` con las líneas | las líneas |
  | personal | `include "personal.kdl"` si `include`; si no, el texto | `source=<personal>` o el texto |

  - Niri: el modo siempre con 3 decimales; `transform` `"normal"`, `"90"`, `"180"`, `"270"`; VRR `si` → `variable-refresh-rate`, `juego` → `variable-refresh-rate on-demand=true`, `no` → nada. Sin `borders`, el bloque `layout` igual va (con los valores de fábrica).
  - Mango: VRR no va por monitor; con algún monitor en `si` o `juego`, `adaptive_sync=1`.

- [ ] **Step 1: Tests que fallan** (unitarios):
  - `niri_output_block`: el ejemplo de la tabla.
  - `niri_single_layout_block`: el texto tiene exactamente un `layout {`, con y sin bordes.
  - `niri_binds_block_wraps_lines`.
  - `niri_include_or_inline`.
  - `mango_monitor_rule_and_colors`: `#aabbcc` da `focuscolor=0xaabbccff`.
  - `mango_blur_lines_only_with_blur`.
  - `mango_vrr_global`.
- [ ] **Step 2:** `cargo test config::`. Esperado: FAIL.
- [ ] **Step 3: Implementar** y escribir las dos bases.
- [ ] **Step 4:** `cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Configuración generada de Niri y Mango" -- core/src/config/niri.rs core/src/config/mango.rs core/src/config/base`

### Task 6: Escribir la configuración del compositor (ola B)

**Files:** `core/src/config/write.rs`, `core/src/main.rs`, `core/tests/config.rs`

**Interfaces:**
- Consumes: `ConfigMsg`, `generate`, `marker`, `Ctx`, `binds::{actions, lines}` (Tareas 1 y 3; con los stubs, los tests de esta tarea no dependen del contenido), `sys::files`, `sys::date::today`, las ayudas de IPC de los adaptadores.
- Produces:
  - `pub fn main_path(kind: Kind, home: &Path) -> PathBuf`: `.config/hypr/hyprland.conf`, `.config/niri/config.kdl`, `.config/sway/config`, `.config/mango/config.conf`.
  - `pub fn personal_path(kind: Kind, home: &Path, include: bool) -> PathBuf`: con `include`, `personal.conf` (Niri `personal.kdl`) junto al principal; sin `include`, `.config/smooty/personal/<compositor>`.
  - `pub fn factory_paths(kind: Kind) -> &'static [&'static str]` (Decisiones).
  - `pub enum Owner { Absent, Ours, Factory, Modified }`; `pub fn owner(kind: Kind, existing: Option<&str>, factory: &[String]) -> Owner`.
  - `pub fn system_layout(localectl: &str) -> String`: la `X11 Layout` de la salida de `localectl status`, o `us`.
  - `pub fn supports_include(kind: Kind, version: &str) -> bool`: Hyprland, Sway y Mango sí; Niri desde `25.11`.
  - `pub fn context(kind: Kind, env: &Env, home: &Path, layout: &str) -> Ctx`: versión (Hyprland `j/version` → `tag`; Niri `niri --version`; Sway `swaymsg -t get_version`; Mango `mango -v`; vacía si falla), `include`, la ruta personal, el texto personal si no se incluye, `new_rules` (Hyprland ≥ 0.53) y `layout` (el pedido o `system_layout`).
  - `pub struct Outcome { pub state: &'static str, pub path: PathBuf, pub backup: Option<PathBuf> }`
  - `pub fn apply(kind: Kind, home: &Path, text: &str, force: bool, date: &str, factory: &[String]) -> Result<Outcome, String>`:
    - Hyprland con `hyprland.lua` → `no_soportado`;
    - `Absent`, `Ours`, `Factory`, o `Modified` con `force`: escribe con `write_atomic`. Copia con `files::backup` solo si no era `Ours` ni `Absent`;
    - `Modified` sin `force`: `preguntar`, sin tocar nada;
    - crea el archivo personal si no existe, con un comentario "Lo tuyo va acá. Smooty no toca este archivo.". Nunca lo reescribe.
  - `pub fn reload(kind: Kind, env: &Env) -> Result<(), String>`: Hyprland `reload`; Niri `{"Action":{"LoadConfigFile":{}}}` (y si falla, nada: recarga sola); Sway `reload`; Mango `mmsg -d reload_config` (a verificar).
  - `pub fn capture(kind: Kind, env: &Env, on: bool) -> Result<(), String>`: Hyprland `dispatch submap smooty-captura` / `dispatch submap reset`; Sway `mode smooty-captura` / `mode default`; Niri y Mango: `Ok` sin hacer nada.
  - `worker` (completo):
    - Al arrancar emite `Binds { actions: actions(detect(&env)) }`.
    - `Write`: sin compositor o sin `HOME`, `CompositorConfig{state:"error"}`. Si no: `lines(…)` → `generate` → `apply` → si escribió, `reload`. Emite `CompositorConfig { state, path, backup, msg }`, con `msg` = los errores de atajos unidos con "; " (o el de la recarga).
    - `Capture(true)`: `capture(on)` y plazo de 15 s; al vencer o con `Capture(false)`, sale. Al soltarse el canal, si estaba capturando, sale antes de terminar.
    - `SwitchLayout`: `compositor::switch_layout`; un `Err` se emite como `Error`.
- Produces (`main.rs`): `smooty-core config <compositor>` lee un `Gen` en JSON por stdin e imprime el archivo generado (con `Ctx` de `context` y `HOME`), para revisar en la PC.

- [ ] **Step 1: Tests unitarios que fallan** (en `tempdir` como `home`):
  - `paths_per_compositor`.
  - `owner_detects_ours_factory_modified` (la fábrica compara sin espacios al final de línea).
  - `absent_is_written_without_backup`.
  - `factory_is_backed_up_once`: queda `hyprland.conf.bak-2026-12-23` igual al viejo; una segunda escritura (ya `Ours`) no hace otra copia.
  - `modified_asks_without_force`: el archivo sigue igual y no hay copia.
  - `force_backs_up_once`.
  - `ours_rewritten_without_backup`.
  - `personal_created_once_never_overwritten`: con `personal.conf` que dice `mio`, sigue diciendo `mio`.
  - `hyprland_lua_is_not_supported`.
  - `system_layout_parses_localectl`: `"   X11 Layout: latam\n"` da `latam`; sin línea, `us`.
  - `niri_include_from_25_11`: `"niri 25.11 (abc)"` sí, `"niri 25.08"` no.
- [ ] **Step 2:** `cargo test write`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4: Integración** (`core/tests/config.rs`, con `mod common;`, `HOME` en un `tempdir`, `SWAYSOCK` apuntando a un socket de mentira que contesta `[{"success":true}]` a todo y anota los comandos):
  - `write_config_through_serve`: `{"cmd":"write_config","settings":{}}` da `compositor_config` con `state "escrito"` y `path` `…/.config/sway/config`, y el socket recibió `reload`.
  - `binds_event_at_start`: llega `binds` con 22 acciones.
  - `capture_resets_on_eof`: `capture_binds on:true` y cerrar la entrada: el socket recibió `mode smooty-captura` y después `mode default`.
  - `capture_resets_after_timeout` (con el plazo a 300 ms en un `Worker` de test armado con la misma lógica: `capture_deadline` como parámetro de una función interna `run_with(…, deadline)`).
- [ ] **Step 5:** `cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 6: Commit:** `git commit -m "Smooty escribe la configuración del compositor con copia y permiso" -- core`

### Task 7: Pantalla en vivo con vuelta atrás (ola B)

**Files:** `core/src/config/display.rs`, `core/tests/display.rs`, `core/tests/fixtures/display/{hyprland.json,niri.json,sway.json,wlr-randr.json}`

**Interfaces:**
- Consumes: `DisplayMsg`, `Monitor`, `Mode`, `OutputCfg`, `Event::Display`, ayudas de IPC, `cmd::run`.
- Produces:
  - Lectores, cada uno a `Vec<Monitor>` con los modos sin repetir y de mayor a menor:
    - `parse_hyprland(v: &Value)` (`j/monitors all`: `name`, `description`, `width`, `height`, `refreshRate`, `scale`, `transform` 0–3, `vrr`, `availableModes` `"2560x1440@143.97Hz"`, `x`, `y`; salta `disabled`);
    - `parse_niri(v: &Value)` (respuesta de `"Outputs"`: mapa nombre → `modes` con `refresh_rate` en mHz, `current_mode`, `logical { scale, transform: "Normal"|"_90"|… , x, y }`, `vrr_enabled`);
    - `parse_sway(v: &Value)` (`GET_OUTPUTS`: `modes` con `refresh` en mHz, `current_mode`, `scale`, `transform` `"normal"|"90"…`, `adaptive_sync_status`, `rect`);
    - `parse_wlr_randr(v: &Value)` (`wlr-randr --json`: `modes` con `refresh` en Hz y `current`, `scale`, `transform`, `adaptive_sync`).
    - `vrr` sale `"si"` o `"no"`. El trabajador lo cambia por `"juego"` si eso fue lo último que se pidió para ese monitor y el compositor dice que está prendido.
  - `pub fn apply_args(kind: Kind, output: &str, m: &OutputCfg) -> Applied`, donde `pub enum Applied { Hypr(String), Niri(Vec<Value>), Sway(String), Randr(Vec<String>) }`:
    - Hyprland `keyword monitor DP-1,2560x1440@144,auto,1.5,transform,1,vrr,2`;
    - Niri, un pedido por cosa: `{"Output":{"output":"DP-1","action":{"Mode":{"mode":{"Specific":{"width":2560,"height":1440,"refresh":144.0}}}}}}`, `Scale` `{"scale":{"Specific":1.5}}`, `Transform` `{"transform":"_90"}`, `Vrr` `{"vrr":{"vrr":true,"on_demand":true}}` (a verificar);
    - Sway `output DP-1 mode 2560x1440@144Hz scale 1.5 transform 90 adaptive_sync on`;
    - Mango `wlr-randr --output DP-1 --mode 2560x1440@144Hz --scale 1.5 --transform 90 --adaptive-sync enabled`.
  - `pub fn power_args(kind: Kind, on: bool) -> Applied`: Hyprland `dispatch dpms off|on`; Niri `PowerOffMonitors` / `PowerOnMonitors`; Sway `output * power off|on`; Mango `wlopm --off '*'` / `--on '*'` (sin `wlopm`: `Err("no está instalado wlopm")`).
  - `pub struct Displays<'a> { query: &'a dyn Fn() -> Result<Vec<Monitor>, String>, apply: &'a dyn Fn(&str, &OutputCfg) -> Result<(), String>, wait: Duration }` con:
    - `set(&mut self, output, m, now) -> Result<Event, String>`: si no hay pendiente, guarda el `OutputCfg` actual de ese monitor como "antes"; aplica; pendiente = `output`, plazo = `now + wait`. Si `apply` falla, vuelve a "antes", borra el pendiente y da `Err("no se pudo aplicar: <e>")`.
    - `confirm`, `revert(now)`, `tick(now) -> Option<Event>` (revierte si venció el plazo) y `finish()` (revierte si hay pendiente).
    - Cada uno devuelve `Display { outputs: query(), pending }`.
  - `worker` (completo): al arrancar emite `Display`; `recv_timeout(250 ms)` llama a `tick`; `Query`, `Set`, `Confirm`, `Revert`, `Power`; al soltarse el canal, `finish()`. `wait` = 15 s. Errores como `Error`.

- [ ] **Step 1: Tests unitarios que fallan:**
  - `parse_each_compositor`: los 4 fixtures (escribirlos con la forma documentada) dan el mismo `Monitor` `DP-1` `2560x1440@143.998`, escala 1.25, `transform 90`, `vrr "si"`, 3 modos.
  - `apply_args_each_compositor`: las 4 formas de arriba.
  - Con `Displays` de mentira (que anota lo aplicado):
    - `revert_after_deadline`: `set` a las 0 s y `tick` a los 15,1 s aplican "antes" y dan `pending ""`. A los 14,9 s, nada.
    - `confirm_keeps`;
    - `second_set_keeps_first_previous`: dos `set` seguidos y `revert` vuelven al primer "antes";
    - `apply_error_reports_and_clears`;
    - `juego_is_kept_when_on`.
- [ ] **Step 2:** `cargo test display`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4: Integración** (`core/tests/display.rs`, con `mod common;` y un socket de Sway de mentira que contesta `GET_OUTPUTS` con el fixture y anota `RUN_COMMAND`):
  - `set_then_confirm_through_serve`.
  - `eof_reverts_pending`: `set_display` y cerrar la entrada: el socket recibe el `output DP-1 …` nuevo y después el de antes.
- [ ] **Step 5:** `cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 6: Commit:** `git commit -m "Pantalla en vivo con 15 s para volver atrás" -- core`

### Task 8: Plantillas con sintaxis de matugen y motor matugen (ola B)

**Files:** `core/src/themes/{roles.rs,template.rs,matugen.rs}`, `core/tests/fixtures/matugen/{v2.json,v3.json}`

**Interfaces:**
- Consumes: `Pal`, `Style`, `color::{palette, hex}`.
- Produces (`roles.rs`):
  - `pub const MAP: [(&str, &str); 12]`: `primary→pri`, `on_primary→onpri`, `primary_container→pric`, `on_primary_container→onpric`, `tertiary→ter`, `on_tertiary→onter`, `surface→surface`, `surface_container→s1`, `surface_container_high→s2`, `surface_container_highest→s3`, `on_surface→on`, `on_surface_variant→dim`.
  - `pub enum Variant { Default, Dark, Light }`
  - `pub fn role(pal: &Pal, name: &str, v: Variant) -> Option<String>` (`#rrggbb`):
    - con `pal.roles`, el de matugen;
    - si no, `MAP` (con `colors` u `other` según el modo pedido);
    - si no, los derivados en OKLCH, con `h`, `k`, `n` y `t` de `colors()`. Entre paréntesis, el valor en claro:

      | Rol | Valor |
      |---|---|
      | `background` / `on_background` | `surface` / `on` |
      | `surface_dim` | `surface` |
      | `surface_bright` | `s3` (claro: `surface`) |
      | `surface_container_lowest` | `o(.13, n)` (`o(1, 0)`) |
      | `surface_container_low` | `o(.19, n·1.05)` (`o(.95, n·.75)`) |
      | `surface_variant` | `s3` |
      | `outline` | `o(.6, n·1.5)` (`o(.55, n·1.5)`) |
      | `outline_variant` | `o(.4, n·1.4)` (`o(.8, n·1.4)`) |
      | `secondary` | `o(.8, k·.45)` (`o(.5, k·.5)`) |
      | `on_secondary` | `o(.26, k·.35)` (`o(.985, n·.3)`) |
      | `secondary_container` | `o(.38, k·.4)` (`o(.88, k·.35)`) |
      | `on_secondary_container` | `o(.92, k·.2)` (`o(.28, k·.4)`) |
      | `tertiary_container` | `o(.4, k·.8, t)` (`o(.87, k·.6, t)`) |
      | `on_tertiary_container` | `o(.93, k·.35, t)` (`o(.28, k·.8, t)`) |
      | `error` | `#ff8a7a` (`o(.55, .18, 25)`) |
      | `on_error` | `o(.26, .1, 25)` (`o(.985, .01, 25)`) |
      | `error_container` | `o(.4, .12, 25)` (`o(.88, .06, 25)`) |
      | `on_error_container` | `o(.93, .05, 25)` (`o(.3, .1, 25)`) |
      | `inverse_surface` / `inverse_on_surface` | `on` / `surface` |
      | `inverse_primary` | el `pri` del otro modo |
      | `shadow`, `scrim` | `#000000` |
      | `source_color` | `o(.65, chroma de la semilla, h)` |

      `X_fixed` es el `X_container` de claro; `X_fixed_dim`, el `X` de oscuro; `on_X_fixed`, el `on_X_container` de claro; `on_X_fixed_variant`, el `on_X` de claro. Otro rol: `None`.
  - `pub const ROLES: &[&str]`: los 49 roles de Material 3 que usa matugen.
  - `pub fn from_matugen(roles: &BTreeMap<String, String>) -> BTreeMap<String, String>`: los 12 de Smooty con `MAP` al revés.
- Produces (`template.rs`):
  - `pub fn render(tpl: &str, pal: &Pal) -> (String, Vec<String>)`: texto y lo que no entendió.
    - Expresiones `{{colors.<rol>.<default|dark|light>.<formato>}}`. Formatos: `hex` (`#rrggbb`), `hex_stripped`, `rgb` (`rgb(r, g, b)`), `rgba` (`rgba(r, g, b, 1)`), `red`, `green`, `blue`.
    - `{{mode}}` da `dark` o `light`.
    - Bloques `<* if {{mode}} == "dark" *> … <* else *> … <* endif *>`, anidables, con `==` y `!=` contra un texto entre comillas.
    - Un filtro (`| algo`) se ignora y se cuenta. Una expresión desconocida queda igual y se cuenta. Nunca entra en pánico.
- Produces (`matugen.rs`):
  - `pub fn scheme(style: Style) -> &'static str`: Sobrio → `scheme-neutral`, Vibrante → `scheme-tonal-spot`, Intenso → `scheme-vibrant`.
  - `pub fn args(path: &str, dark: bool, style: Style) -> Vec<String>`: `["image", path, "--json", "hex", "-m", "dark"|"light", "-t", scheme, "--dry-run"]` (a verificar; si `--dry-run` no existe en la versión de la PC, sin él).
  - `pub fn parse(json: &str) -> Option<BTreeMap<String, (String, String)>>`: rol → (oscuro, claro). Acepta `{"colors":{"dark":{rol:hex},"light":{…}}}` (v2) y `{"colors":{rol:{"dark":hex,"light":hex,…}}}` (v3).
  - `palette(…)` (completo): sin `matugen` → `Err("no está instalado matugen")`; corre `cmd::run` con 20 s; `Pal` con `colors`/`other` de `from_matugen` por modo y `roles`.

- [ ] **Step 1: Tests que fallan:**
  - `map_round_trip`: `from_matugen` de los valores de `MAP` da las 12 claves.
  - `every_matugen_role_resolves`: con una `Pal` de Smooty, `role` da `Some` para cada uno de `ROLES`, en `Dark` y `Light`.
  - `light_variant`: `{{colors.primary.light.hex}}` da el `pri` de `other` cuando `dark` es true.
  - `formats`: `#aabbcc` da `aabbcc`, `rgb(170, 187, 204)`, `rgba(170, 187, 204, 1)` y `170`.
  - `if_else_on_mode`, `nested_if`.
  - `unknown_role_is_left_and_reported`: `{{colors.foo.default.hex}}` queda igual y la lista tiene `colors.foo.default.hex`.
  - `filter_is_ignored_and_reported`.
  - `scheme_by_style`, `parse_v2_and_v3` (con los fixtures: `primary` da el mismo par en las dos).
  - `missing_matugen_is_error`.
- [ ] **Step 2:** `cargo test themes`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Plantillas con la sintaxis de matugen y motor matugen" -- core/src/themes core/tests/fixtures/matugen`

### Task 9: Temas para otras apps (ola B)

**Files:** `core/src/themes/{mod.rs,apps.rs}`, `core/templates/{kitty.conf,gtk.css,qt6ct.conf,nvim-theme.lua,zen-chrome.css,zen-content.css}`, `core/tests/themes.rs`

**Interfaces:**
- Consumes: `ThemeMsg`, `Pal`, `ThemeApp`, `Custom`, `template::render` (Tarea 8; mientras sea stub, los tests de esta tarea usan plantillas sin roles), `files::{backup, write_atomic}`, `date::today`, `nvim::install` y `zen::{install, status}` (Tareas 10 y 11, con las firmas de allí).
- Produces (`apps.rs`):
  - `pub struct Paths { pub home: PathBuf, pub themes: PathBuf }` (`themes` = `~/.config/smooty/themes`); `Paths::from_env(env) -> Option<Paths>`.
  - Destinos:

    | id | Plantilla | Sale en | Línea que se ofrece (archivo) | Después |
    |---|---|---|---|---|
    | kitty | `kitty.conf` | `themes/kitty.conf` | `include <themes>/kitty.conf` al final de `~/.config/kitty/kitty.conf` | `pkill -USR1 -x kitty` |
    | gtk | `gtk.css` | `themes/gtk-3.0.css` y `themes/gtk-4.0.css` | `@import url("file://<themes>/gtk-3.0.css");` al principio de `~/.config/gtk-3.0/gtk.css` (y la de 4.0) | `gsettings set org.gnome.desktop.interface color-scheme prefer-dark\|prefer-light` |
    | qt | `qt6ct.conf` | `themes/qt6ct.conf` | en `~/.config/qt6ct/qt6ct.conf`, sección `[Appearance]`: `color_scheme_path=<themes>/qt6ct.conf` y `custom_palette=true` | — |
    | nvim | `nvim-theme.lua` | `~/.config/nvim/lua/plugins/theme.lua`, **solo** si existe `~/.config/nvim/.smooty` | — | la recarga la hace Neovim |
    | zen | `zen-chrome.css`, `zen-content.css` | `themes/zen/userChrome.css`, `themes/zen/userContent.css` | — (lo hace `zen.rs`) | la recarga la hace el script |
    | propia | el archivo `input` | `output` (con `~/` expandido) | — | — |

  - `pub fn render_all(p: &Paths, pal: &Pal, on: &[String], custom: &[Custom]) -> Vec<ThemeApp>`: escribe los prendidos con `write_atomic`, solo si cambió el contenido, y devuelve una fila por destino conocido (prendido o no) con `linked` y `file`. `msg` junta lo no entendido de la plantilla ("plantilla: no entendí colors.foo…") o el error de escritura.
  - `pub fn is_linked(id: &str, p: &Paths) -> bool`: la línea ya está (en GTK, en los dos archivos).
  - `pub fn link(id: &str, p: &Paths, date: &str) -> Result<(), String>`: copia con `backup` y agrega la línea si falta (crea el archivo si no existe). Para `qt`, reemplaza o agrega las dos claves dentro de `[Appearance]`.
  - Plantillas: copiadas de lucid con su aviso MIT. `nvim-theme.lua` devuelve la especificación de LazyVim:
    - `{ "bjarneo/aether.nvim", … }` con los colores de la paleta (`bg = surface`, `fg = on`, `accent = pri`, etc.);
    - `{ "LazyVim/LazyVim", opts = { colorscheme = "aether" } }`.

    La forma exacta sale de cómo Omarchy arma el tema de `aether.nvim`.
- Produces (`themes/mod.rs`, `worker` completo):
  - Guarda la última `Pal` y la última configuración. Con las dos, `Palette` o `Config` llaman a `render_all`, después a las acciones de "Después" de los prendidos que cambiaron, y emiten `Themes`.
  - `Link(id)`: `link` y emite `Themes`.
  - `Zen(secret)`: `zen::install` → `Zen`.
  - `Nvim(force)`: `nvim::install` → `Nvim`; si quedó instalado, vuelve a `render_all`.
  - Al arrancar emite `Zen` con `zen::status`.

- [ ] **Step 1: Tests unitarios que fallan** (en `tempdir`):
  - `renders_only_enabled`: con `on ["kitty"]` existe `themes/kitty.conf` y no `gtk-3.0.css`; la fila de `gtk` dice `on:false`.
  - `nvim_needs_marker`: sin `.smooty` no se escribe `theme.lua`; con él, sí.
  - `custom_expands_home`.
  - `link_kitty_appends_once_with_backup`: dos `link` dejan la línea una sola vez y una copia `kitty.conf.bak-…`.
  - `link_gtk_prepends_to_both`.
  - `link_qt_sets_keys_in_appearance`: con `[Appearance]\nstyle=Fusion\n[Fonts]\n…`, quedan las dos claves dentro de `[Appearance]` y `[Fonts]` igual.
  - `unchanged_content_not_rewritten` (el `mtime` no cambia).
  - `bundled_templates_render_without_leftovers`: con una `Pal` de Smooty, ninguna plantilla incluida deja expresiones sin entender.
- [ ] **Step 2:** `cargo test themes`. Esperado: FAIL.
- [ ] **Step 3: Implementar** y traer las plantillas.
- [ ] **Step 4: Integración** (`core/tests/themes.rs`): con `HOME` en un `tempdir`, `{"cmd":"themes","apps":["kitty"]}` y después una `palette` de tema fijo dan un evento `themes` y el archivo `~/.config/smooty/themes/kitty.conf` con el `pri` de esa paleta.
- [ ] **Step 5:** `cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 6: Commit:** `git commit -m "Temas para kitty, GTK, Qt, Neovim, Zen y plantillas propias" -- core`

### Task 10: Neovim de Omarchy (ola B)

**Files:** `core/src/themes/nvim.rs`, `core/assets/nvim/**`

**Interfaces:**
- Consumes: `files::{backup, write_atomic}`, `Event::Nvim`.
- Produces:
  - `core/assets/nvim/`: la configuración de `omarchy-nvim` con su aviso MIT, con estos ajustes:
    - LazyVim starter en una versión fija (`lazy.lua` con `version` fijada), extra `lazyvim.plugins.extras.editor.neo-tree`;
    - opciones `relativenumber = false`, `autoformat = false` y portapapeles del sistema (OSC 52 por SSH y tmux, como Omarchy);
    - fondo transparente (también lualine y neo-tree), snacks sin animación de scroll, sin aviso de novedades;
    - **sin** los temas de Omarchy;
    - `lua/plugins/theme-hotreload.lua`: vigila `lua/plugins/theme.lua` con `vim.uv.new_fs_event` y, al cambiar, lo vuelve a leer y aplica el tema;
    - un `lua/plugins/theme.lua` inicial que devuelve `{}`, y el archivo marca `.smooty`.
  - `pub const FILES: &[(&str, &str)]`: ruta relativa → contenido (`include_str!`).
  - `pub fn install(home: &Path, force: bool, date: &str) -> Event`:

    | `~/.config/nvim` | `force` | Hace | `Nvim.state` |
    |---|---|---|---|
    | no existe | — | copia | `instalado` |
    | tiene `.smooty` | — | reescribe los archivos de `FILES` salvo `theme.lua` | `instalado` |
    | otro | false | nada | `preguntar` |
    | otro | true | `files::backup` (renombra la carpeta) y copia | `instalado`, con `backup` |

    Un error da `error` con el mensaje.
- [ ] **Step 1: Tests que fallan** (en `tempdir`): `fresh_install`, `existing_config_asks`, `force_moves_old_aside` (la copia `nvim.bak-…` tiene el archivo viejo), `update_keeps_theme` (un `theme.lua` con `X` sigue igual), `files_have_license_and_marker`.
- [ ] **Step 2:** `cargo test nvim`. Esperado: FAIL.
- [ ] **Step 3: Implementar** y traer los archivos.
- [ ] **Step 4:** `cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Configuración de Neovim de Omarchy con los colores de Smooty" -- core/src/themes/nvim.rs core/assets/nvim`

### Task 11: Zen con colores en vivo (ola B)

**Files:** `core/src/themes/zen.rs`, `core/assets/zen/**`

**Interfaces:**
- Consumes: `Secret`, `cmd::pipe` (etapa 3), `files`, `Event::Zen`.
- Produces:
  - `core/assets/zen/`: de fx-autoconfig, `program/config.js`, `program/defaults/pref/config-prefs.js` y `profile/chrome/utils/*`, con `LICENSE` (MPL-2.0). Además `smooty_recarga.uc.js`: cada 1 s mira el `lastModifiedTime` de `~/.config/smooty/themes/zen/userChrome.css` y `userContent.css` y, si cambió, los vuelve a registrar con el servicio de hojas de estilo (`unregisterSheet` + `loadAndRegisterSheet`, `USER_SHEET`).
  - `pub enum Install { Native(PathBuf), Flatpak }`
  - `pub fn find_profile(home: &Path) -> Option<(PathBuf, Install)>`: lee `~/.zen/profiles.ini` (nativo) o `~/.var/app/app.zen_browser.zen/.zen/profiles.ini` (flatpak). Usa el `Default=` de la primera sección `[Install…]`; si no hay, el `[ProfileN]` con `Default=1`; respeta `IsRelative`.
  - `pub fn install_dir(which: &dyn Fn(&str) -> Option<PathBuf>) -> Option<PathBuf>`: el primero que exista de `/opt/zen-browser-bin`, `/usr/lib/zen-browser`, `/opt/zen-browser`; si no, la carpeta real de `zen-browser` (siguiendo enlaces).
  - `pub fn prepare_profile(profile: &Path, themes: &Path, date: &str) -> Result<(), String>`:
    - `user.js` con `user_pref("toolkit.legacyUserProfileCustomizations.stylesheets", true);` (una sola vez);
    - al principio de `chrome/userChrome.css` y `chrome/userContent.css`, `@import url("file://<themes>/zen/userChrome.css");` (y `userContent`), con copia antes del primer cambio;
    - copia `chrome/utils/` y `chrome/JS/smooty_recarga.uc.js`.
  - `pub fn loader_present(dir: &Path) -> bool`: existe `config.js` y `defaults/pref/config-prefs.js`.
  - `pub fn status(home: &Path, which: …) -> Event`:

    | Caso | `state` |
    |---|---|
    | sin perfil | `sin_zen` |
    | flatpak | `flatpak` |
    | nativo, perfil preparado y cargador | `listo` |
    | nativo, perfil preparado, sin cargador | `falta_cargador` |
    | nativo sin preparar | `nada` |

  - `pub fn install(home: &Path, password: &Secret, which: …, sudo: &dyn Fn(&[&str], &[u8]) -> io::Result<Vec<u8>>, date: &str) -> Event`:
    - prepara el perfil;
    - en flatpak termina ahí (`flatpak`);
    - si no, por cada archivo del cargador: `sudo -S -k -p "" install -Dm644 <origen temporal> <destino>`, con `<contraseña>\n` por stdin. Los temporales van en `$XDG_RUNTIME_DIR/smooty/zen/`.
    - Errores:
      - salida con "incorrect password" / "Sorry" → "La contraseña no es correcta.";
      - otro → "No se pudo instalar el cargador: <stderr sin la contraseña>".
    - Nunca escribe la contraseña en un mensaje. Al final, `status`.
- [ ] **Step 1: Tests que fallan** (en `tempdir`, con `sudo` de mentira):
  - `profile_from_install_section`, `profile_from_default_flag`, `flatpak_profile`.
  - `prepare_profile_is_idempotent`: dos veces dejan el import y el `user_pref` una vez, y una sola copia.
  - `flatpak_skips_sudo`: el `sudo` de mentira no se llamó.
  - `wrong_password_message`: el `sudo` de mentira falla con `Sorry, try again.` y da "La contraseña no es correcta.".
  - `password_never_in_errors`: con un `sudo` que devuelve como error lo que recibió por stdin, el `msg` no contiene la contraseña.
  - `missing_loader_is_reported`: perfil preparado sin `config.js` da `falta_cargador`.
- [ ] **Step 2:** `cargo test zen`. Esperado: FAIL.
- [ ] **Step 3: Implementar** y traer los archivos.
- [ ] **Step 4:** `cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Zen con los colores de Smooty en vivo" -- core/src/themes/zen.rs core/assets/zen`

### Task 12: Bloquear con logind y antes de suspender (ola B)

**Files:** `core/src/sys/logind.rs`

**Interfaces:**
- Consumes: `LogindMsg`, `Event::Logind`, `cmd::which`.
- Produces:
  - `pub fn session_path(id: &str) -> String`: `/org/freedesktop/login1/session/` + el id con el escape de D-Bus (cada byte que no es letra ni número, y un dígito inicial, como `_xx` en hex minúscula): `"2"` da `…/_32`, `"c1"` da `…/c1`.
  - `pub enum Signal { Lock, Sleep(bool) }`
  - `pub fn parse(line: &str, session: &str) -> Option<Signal>`: una línea de `busctl --system monitor --json=short`. `Lock` si `member == "Lock"` y `path == session`; `Sleep(b)` si `member == "PrepareForSleep"` con `payload.data[0]`.
  - `worker` (completo):
    - Sin `busctl` o sin `XDG_SESSION_ID`, emite `Error` una vez y solo consume el canal.
    - Corre `busctl --system monitor --json=short --match=type='signal',sender='org.freedesktop.login1'` y lo lee en un hilo.
    - Toma el inhibidor `systemd-inhibit --what=sleep --mode=delay --who=Smooty --why="Bloquear antes de suspender" sleep infinity`.

      | Llega | Hace |
      |---|---|
      | `Lock` | emite `Logind{event:"lock"}` |
      | `Sleep(true)` | emite `sleep`; suelta el inhibidor con `SleepReady` o a los 4 s |
      | `Sleep(false)` | lo vuelve a tomar y emite `wake` |

    - Al soltarse el canal mata los dos procesos (`TERM` y espera de 1 s).
- [ ] **Step 1: Tests que fallan:** `session_path_escapes`; `parse_lock_only_for_this_session` (otra sesión da `None`); `parse_prepare_for_sleep` (con la línea JSON de ejemplo con `"payload":{"type":"b","data":[true]}`); `worker_releases_on_ready_or_timeout` (con `busctl` y `systemd-inhibit` de mentira en el `PATH` de `env`: `busctl` imprime una línea de `PrepareForSleep` true y espera; el `systemd-inhibit` de mentira muere antes de 5 s sin `sleep_ready`).
- [ ] **Step 2:** `cargo test logind`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Bloquear con loginctl y antes de suspender" -- core/src/sys/logind.rs`

### Task 13: Reducción de ruido y lo que hay instalado (ola B)

**Files:** `core/src/sys/{ruido.rs,caps.rs}`

**Interfaces:**
- Consumes: `RuidoMsg`, `Event::{Ruido, Caps}`, `pidfile`, `cmd`.
- Produces (`ruido.rs`):
  - `pub fn plugin(dirs: &[&Path]) -> Option<PathBuf>`: `librnnoise_ladspa.so` en `/usr/lib/ladspa`, `/usr/lib64/ladspa`, `/usr/local/lib/ladspa`.
  - `pub fn conf(plugin: &Path) -> String`: configuración de `pipewire` con `context.spa-libs` (`audio.convert.*`, `support.*`), los módulos `rt`, `protocol-native`, `client-node`, `adapter` y `filter-chain`. El filtro es un nodo LADSPA `rnnoise` (`label noise_suppressor_mono`, `"VAD Threshold (%)" = 50.0`). La captura es `capture.smooty-sin-ruido` (pasiva) y la salida, `node.name = "smooty-sin-ruido"`, `media.class = Audio/Source`, `node.description = "Micrófono sin ruido"`. A verificar en la PC.
  - `worker` (completo):
    - al arrancar: `pidfile::reap(path(env,"ruido"), &["pipewire"], "TERM", 1 s)` y emite `Ruido { available, on: false }`;
    - `Set(true)`: escribe `$XDG_RUNTIME_DIR/smooty/ruido.conf`, lanza `pipewire -c <archivo>`, anota el pid y, a los 500 ms, `pactl set-default-source smooty-sin-ruido`;
    - `Set(false)` o al soltarse el canal: `TERM` y espera.
    - Si el proceso muere solo, emite `Error` y `Ruido{on:false}`. Sin plugin, `Set(true)` da `Error("hace falta noise-suppression-for-voice")`.
- Produces (`caps.rs`):
  - `pub fn os_name(os_release: &str) -> String` (`PRETTY_NAME`, sin comillas; si no, `Linux`);
  - `pub fn others(comms: &[String]) -> Vec<String>`: los de `swww-daemon`, `swww`, `hyprpaper`, `swaybg`, `wpaperd`, `mpvpaper` que estén, sin repetir;
  - `pub fn caps(env: &Env) -> Event`: con `/etc/os-release`, `/proc/*/comm`, `which` de `matugen`, `nvim`, `zenity` (antes) o `kdialog`; `zen` con `zen::find_profile` (Tarea 11; si es stub, `""`); `rnnoise` con `plugin`.
- [ ] **Step 1: Tests que fallan:** `plugin_found_in_first_dir`; `conf_has_nodes` (contiene `smooty-sin-ruido`, `Micrófono sin ruido` y la ruta del plugin); `os_name_strips_quotes`; `others_detects_and_dedups`; `set_true_without_plugin_is_error` (con `dirs` vacíos); `worker_starts_and_stops_pipewire` (con un `pipewire` de mentira en el `PATH` de `env` que hace `exec sleep 30`: está vivo después de `Set(true)` y muerto 2 s después de `Set(false)`).
- [ ] **Step 2:** `cargo test ruido caps`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Reducción de ruido del micrófono y programas instalados" -- core/src/sys/ruido.rs core/src/sys/caps.rs`

### Task 14: Luz cálida por horario y carpeta de fondos (ola B)

**Files:** `core/src/sys/{sun.rs,wallpapers.rs}`

**Interfaces:**
- Consumes: `weather::{geo_url, parse_geo}` y el mismo `curl` que `weather::fetch`, `date::day_of_year`, `WallMsg`, `Event::Wallpapers`.
- Produces (`sun.rs`):
  - `pub enum Sun { Times(f64, f64), AlwaysDay, AlwaysNight }` (salida y puesta en minutos UTC, 0–1440).
  - `pub fn times(lat: f64, lon: f64, day: u32) -> Sun`: ecuación del tiempo y declinación de NOAA, con cenit 90,833°. `cos(H)` > 1 da `AlwaysNight`; < −1, `AlwaysDay`.
  - `pub fn is_night(now_min: f64, s: &Sun) -> bool`: con `Times(r, p)`, si `r < p`: `now < r || now >= p`; si no (cruza la medianoche UTC): `now >= p && now < r`.
  - `Locator` (completo): caché ciudad → `(lat, lon)` (no se vuelve a pedir; un error se reintenta a los 10 min). `is_night(city, now)` da `None` si no se pudo ubicar.
- Produces (`wallpapers.rs`):
  - `pub fn default_dir(home: &Path, user_dirs: &str) -> PathBuf`: `<XDG_PICTURES_DIR>/Wallpapers`, con `$HOME` reemplazado; si no hay línea, `~/Pictures/Wallpapers`.
  - `pub fn list(dir: &Path) -> Vec<String>`: rutas absolutas de `jpg`, `jpeg`, `png`, `webp` (sin importar mayúsculas), de la más nueva (`mtime`) a la más vieja, hasta 60.
  - `worker` (completo):
    - `Dir("")` usa `default_dir` (con `~/.config/user-dirs.dirs`); `Dir(p)` expande `~/`;
    - crea la carpeta al elegirla;
    - mientras alguien mira, cada 1 s compara el `mtime` de la carpeta y, si cambió (y al empezar a mirar), emite `Wallpapers { dir, files }`.
- [ ] **Step 1: Tests que fallan:**
  - `buenos_aires_solstice`: `times(-34.6, -58.38, 357)` da salida ≈ 08:37 UTC y puesta ≈ 23:07 UTC (±10 min).
  - `polar_cases`: lat 78, día 357 → `AlwaysNight`; día 172 → `AlwaysDay`.
  - `is_night_wraps`.
  - `default_dir_from_user_dirs`: `XDG_PICTURES_DIR="$HOME/Imágenes"` da `/h/Imágenes/Wallpapers`; sin línea, `/h/Pictures/Wallpapers`.
  - `list_filters_and_orders`.
  - `worker_emits_on_change` (en `tempdir`: copiar una imagen después de `Watch(true)` da un segundo evento con 2 archivos antes de 3 s).
- [ ] **Step 2:** `cargo test sun wallpapers`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Luz cálida del atardecer al amanecer y carpeta de fondos vigilada" -- core/src/sys/sun.rs core/src/sys/wallpapers.rs`

### Task 15: Idioma del teclado (ola B)

**Files:** `core/src/compositor/{mod.rs,hyprland.rs,niri.rs,sway.rs,mango.rs}`, `core/tests/fixtures/` (los que hagan falta), `shell/bar/Lang.qml`, `shell/tests/tst_lang.qml`

**Interfaces:**
- Consumes: `Keyboard`, `State.keyboard`, `Event::Keyboard`, `Core.keyboard`, `Core.switchLayout()`, `Island`.
- Produces (`compositor`):
  - `short_layout(name)` (completo):

    | Nombre | Corto |
    |---|---|
    | `English (US)` | `US` |
    | `English (UK)` | `GB` |
    | `Spanish` | `ES` |
    | `Spanish (Latin American)` | `LA` |
    | `Portuguese (Brazil)` | `BR` |
    | `Portuguese` | `PT` |
    | `French` | `FR` |
    | `German` | `DE` |
    | `Italian` | `IT` |
    | `Russian` | `RU` |

    Otro: las 2 primeras letras en mayúscula.
  - Cada adaptador llena `State.keyboard`:
    - Hyprland: `j/devices` (el teclado `main`, o el primero) → `active_keymap`; la lista sale de `getoption input:kb_layout` (`j/getoption input:kb_layout`) por comas, con nombre XKB. Si no se pueden alinear nombres y lista, `layouts = [active_keymap]`. El evento `activelayout` vuelve a armar el estado (sumarlo a `EVENTS`).
    - Niri: `KeyboardLayoutsChanged { keyboard_layouts: { names, current_idx } }` y `KeyboardLayoutSwitched { idx }`.
    - Sway: `GET_INPUTS` (el primer `type == "keyboard"`: `xkb_layout_names`, `xkb_active_layout_index`), con suscripción a `input`.
    - Mango: `None` (a verificar).
  - `switch_layout` (completo): Hyprland `switchxkblayout all next`; Niri `{"Action":{"SwitchLayout":{"layout":"Next"}}}`; Sway `input type:keyboard xkb_switch_layout next`; Mango `Err` "Mango no informa el teclado".
- Produces (`Lang.qml`): `Island { button: true }`; `shown` si `Core.keyboard !== null`; muestra `Core.keyboard.short` con `isla.font(600)`; `onActivated: Core.switchLayout()`.

- [ ] **Step 1: Tests que fallan:**
  - Rust: `short_layout_table_and_fallback`; `hyprland_keyboard_from_devices` (con `build` ampliado o una función `keyboard(devices, layouts)`); `niri_layout_events` (los dos eventos sobre `Niri::apply`); `sway_keyboard_from_inputs`.
  - `tst_lang.qml`: sin `keyboard` no se ve; con el evento `{"ev":"keyboard","layouts":["Spanish","English (US)"],"current":0,"short":"ES"}` se ve "ES"; el clic manda `{"cmd":"switch_layout"}`.
- [ ] **Step 2:** `cargo test compositor` y el test QML. Esperado: FAIL.
- [ ] **Step 3: Implementar.** Los adaptadores siguen pasando todos sus tests de la etapa 1.
- [ ] **Step 4:** `cargo test && cargo clippy --all-targets -- -D warnings`, `qmltestrunner … tst_lang.qml`, `lint.sh`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Isla del idioma del teclado en los 4 compositores" -- core shell/bar/Lang.qml shell/tests/tst_lang.qml`

### Task 16: Piezas de Ajustes (ola B)

**Files:** `shell/widgets/{Switch,Select,SetRow,Group,RangeOpt,TextBox}.qml`, `shell/settings/{chooser.js,Chooser.qml}`, `shell/tests/{chooser.test.mjs,tst_settings_widgets.qml}`

**Interfaces:**
- Consumes: `Theme`, `Config`, `Ease`, `Label`, `Slider`, `widgets.js`.
- Produces (cada uno como su CSS del prototipo):
  - `Switch` (`.swi`):
    - 3,4 × 2 em, radio 1 em, fondo `s3`, o `pri` si `checked`;
    - perilla de 1,2 em en (.4, .4) em, `dim`; con `checked`, se corre 1,4 em, escala 1,25 y va `onpri` (con `Ease sp`);
    - zona de clic .4 em más grande;
    - props `checked`, `enabled` (sin él, opacidad .45 y sin clic); `signal toggled`.
  - `Select` (`select`):
    - alto 2,75 em, relleno 0 2,6 0 1,1 em, radio 1,4 em, `s2`, letra 650 .94 em; el triángulo `on` de .4 em a 1,35 em del borde derecho;
    - props `options: [[valor, texto]]`, `current`, `overlay: Item` (la capa de la ventana); `signal picked(var value)`;
    - al clic abre en `overlay` una lista `s1` de radio 1,2 em, debajo del control (o arriba si no entra), con filas `.it` (la actual en `pric/onpric`) y hasta 7 a la vista con desplazamiento; se cierra con clic afuera o Esc.
  - `SetRow` (`rw`/`rx`):
    - fondo `s1`, relleno .8 1,1 em, alto mínimo 3,9 em, separación 1 em;
    - radio .4·rk em, y 1,4·rk em en las esquinas de arriba si `first` y de abajo si `last`;
    - props `label` (negrita), `desc` (dim .86), `descColor`, `icon` (un `IconCircle` a la izquierda), `full: bool` (como `rx`: solo el contenido, de ancho entero);
    - el contenido (`default property`) va a la derecha. Si no entra con el texto de al menos 12 em, baja a otra línea de ancho entero (`flex-wrap`).
  - `Group` (`grp`): `title` (h3: .92 em 650 dim, relleno izquierdo .3 em; sin título no se ve). Abajo, una columna con 3 px de separación de `SetRow`. Marca `first`/`last` en los hijos **visibles**.
  - `RangeOpt` (`rg`):
    - `Opt` con `label` y el valor `v + unit` en dim, y un `Slider { thin: true }`;
    - props `key` (clave de `Config`), `min`, `max`, `unit`;
    - el `Slider` muestra `(v − min)/(max − min)·100`. Al moverlo, `Config.set(key, Math.round(min + p·(max − min)/100))`.
  - `TextBox` (`input.btn` de la ciudad): alto 2,75 em, `s2`, radio 1,4·min(1, rk) em, relleno 0 1,1 em, letra 600; props `text`, `placeholder` (en dim), `password: bool`, `width`; `signal accepted(string text)` (Enter o al perder el foco).
  - `chooser.js` (**completo**):
    - `command(kind, tool, start)`: `kind` es `'imagen'`, `'carpeta'` o `'archivo'`; `tool` es `'zenity'` o `'kdialog'`. Da:
      - zenity: `['zenity','--file-selection','--title=<título>']` más `--directory` o `--file-filter=Imágenes | *.jpg *.jpeg *.png *.webp`;
      - kdialog: `['kdialog','--getopenfilename', start, 'image/jpeg image/png image/webp']` o `--getexistingdirectory`.
      - Títulos: "Elegir un fondo", "Elegir una carpeta", "Elegir una plantilla".
    - `copyCommand(src, dir) -> ['sh','-c','mkdir -p "$1" && cp -n "$2" "$1"/','sh', dir, src]`.
  - `Chooser.qml`: `property string tool` (`Core.caps.chooser`); `pick(kind, start)` corre un `Process` y, con código 0, emite `chosen(string path)` (stdout sin el salto final). Sin `tool`, no hace nada y emite `unavailable()`.
- [ ] **Step 1: Tests que fallan:**
  - `chooser.test.mjs`: las formas exactas.
  - `tst_settings_widgets.qml`:
    - `test_switch_toggles_and_disabled`;
    - `test_select_opens_in_overlay_and_picks` (la lista aparece como hijo de `overlay`; el clic en la segunda fila emite `picked` con su valor y la cierra);
    - `test_group_marks_first_last_visible` (con el primer hijo invisible, `first` es el segundo);
    - `test_row_wraps_when_narrow` (a 300 px, el control queda debajo del texto);
    - `test_range_opt_maps` (`RangeOpt { key: "alto"; min: 30; max: 56 }`: mover al 50 % deja `Config.c.alto === 43`);
    - `test_textbox_password_echo`;
    - `test_chooser_emits_path` (el `Process` del stub termina con stdout `/a/b.png\n` y código 0).
- [ ] **Step 2:** `node --test …`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `qmltestrunner … tst_settings_widgets.qml`, `node --test …`, `lint.sh`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Piezas de Ajustes: interruptor, lista, filas, grupos y selector de archivos" -- shell/widgets shell/settings shell/tests`

### Task 17: La ventana de Ajustes (ola B)

**Files:** `shell/settings/{SettingsHost.qml,SettingsWindow.qml,Nav.qml,KeepBar.qml,Overlay.qml}`, `shell/bar/Title.qml`, `shell/tests/tst_settings_window.qml`

**Interfaces:**
- Consumes: `Settings`, `settings.js` (`SEC`, `FILES`, `search`, `size`, `maxRect`, `clampPos`, `centerPos`), `Field`, `Btn`, `Ease`, `Motion`, `Core.display`, `Core.{confirmDisplay, revertDisplay}`, `bar.islands()`.
- Produces (`SettingsHost.qml`):
  - `property var bar`; `readonly property bool visibleHere`: abierta en este monitor o cerrándose acá; `readonly property Item region`: el rectángulo de la ventana.
  - Contiene un `SettingsWindow` del tamaño de `size()`, o de `maxRect()` si `Settings.max`. Su posición:
    - `centerPos()` mientras `!Settings.moved`;
    - si no, `clampPos(Settings.x, Settings.y, …)`.
    - Si cambia el tamaño del monitor, se vuelve a acomodar como `center()`.
- Produces (`SettingsWindow.qml`), como `#cfg`:
  - Fondo `surface`, radio 1,9·rk em, borde de 2 px `s3` y sombra `0 1,6 em 4 em #0008` (con `Shadow` si está). Recorte con `ClippingRectangle`. Atrapa su mouse.
  - **Costado** (16,5 em, `s1`, relleno 1 .75 em, separación .7 em):
    - `Field` "Buscar un ajuste" (ícono `search`, alto 2,9, relleno 1, letra 1 em) que escribe `Settings.query`;
    - `Nav` debajo: sin búsqueda, las 12 secciones (`.nv button`: alto 2,75, relleno 0 1, separación .8, radio 1,4·min(1, rk); elegida `pri/onpri` con radio .9·rk; encima `s2`); con búsqueda, `search()` con el `short` a la derecha (.8 em, opacidad .75), o "Ningún ajuste coincide." Clic: `Settings.tab = tab` y vuelve arriba.
  - **Cabecera** (relleno 1 1 .8 1,6 em):
    - título de la sección (1,75 em, 750, alto de línea 1,1);
    - `Btn` cuadrado `open_in_full` → `Settings.max = !Settings.max`;
    - `Btn` cuadrado `close` → `Settings.close()`.
    - Arrastrar la cabecera fuera de los botones y sin `max` mueve la ventana: `Settings.moved = true` y `x/y` con `clampPos` (`cfgPos`), con el cursor de agarrar.
  - **Cuerpo** (`#setb`): un `Flickable` con relleno .2 1,6 1,6 em, que carga con `Loader` `FILES[Settings.tab]`, con `win` = la ventana. Al cambiar de sección vuelve arriba. Con `Settings.jump`, baja hasta el hijo del contenido con ese `objectName` y lo limpia.
  - `readonly property Item overlay`: una capa `Overlay.qml` encima de todo, para las listas de `Select`.
  - `KeepBar` abajo (como `#keep`, margen 0 1,2 1,2 em, relleno .7 .7 .7 1,3, radio 1,8 em, `pric/onpric`, 650):
    - visible si `Core.display.pending !== ''`;
    - "¿Se ve bien? Vuelve atrás en **N** s", con `N` de 15 a 0 (un `Timer` de 1 s que arranca cuando aparece `pending`);
    - `Btn` "Volver" → `Core.revertDisplay()`, `Btn p` "Conservar" → `Core.confirmDisplay()`;
    - en 0, `Core.revertDisplay()`.
  - **Animación** (`anim()`), salvo con `Motion.still`:
    - al abrir: desde el centro de la isla `#p-set` (o de la barra si no se ve) hasta su lugar, con escala de .12 a 1 y opacidad de 0 a 1 en el primer 35 %, con la curva y la duración de `sp`;
    - al cerrar: 200 ms con `Easing.Bezier [.3,0,.8,.15,1,1]` de vuelta al botón, y recién ahí deja de verse.
- Produces (`Title.qml`): muestra "Ajustes" mientras `Settings.shown && Settings.screen === output`.
- [ ] **Step 1: Tests que fallan** (`tst_settings_window.qml`, un `SettingsHost` de 2560 × 1440 con una `bar` de mentira con `islands()`):
  - `test_opens_centered_with_size` (1056 × 736 en `centerPos`);
  - `test_drag_header_clamps`;
  - `test_max_fills`;
  - `test_nav_and_search` ("resolucion" muestra una fila; el clic deja `Settings.tab === 'pantalla'`);
  - `test_close_waits_animation` (con `Motion.still` false sigue visible a los 100 ms y no a los 300 ms);
  - `test_still_has_no_animation`;
  - `test_keep_bar_counts` (el evento `display` con `pending:'DP-1'` la muestra con 15; a los 2 s, 13; "Volver" manda `revert_display`);
  - `test_title_says_ajustes`.
- [ ] **Step 2:** el test QML. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `qmltestrunner` sobre `tst_settings_window.qml` y `tst_bar.qml`, `lint.sh`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Ventana de Ajustes: nace del botón, se arrastra, se maximiza y busca" -- shell/settings shell/bar/Title.qml shell/tests`

### Task 18: Editor de la barra (ola B)

**Files:** `shell/settings/{editor.js,BarEditor.qml,Chip.qml}`, `shell/settings/sections/Barra.qml`, `shell/bar/Bar.qml`, `shell/tests/{editor.test.mjs,tst_bar_editor.qml}`

**Interfaces:**
- Consumes: `bar.js` (`LABEL`, `ZONES`), `config.js` (`MO_KEYS`), `Group`, `SetRow`, `Seg`, `Switch`, `RangeOpt`, `Btn`, `Config`, `Core.compositor`.
- Produces (`editor.js`, **completo**):
  - `zoneOf(mods, m) -> 'izq'|'cen'|'der'|''`;
  - `free(mods) -> [claves]` (las de `MO_KEYS` sin zona, en ese orden);
  - `move(mods, m, z, i) -> mods` (`mvMod`; `z ''` la saca; `i` indefinido va al final);
  - `step(mods, m, d) -> mods` (Orden: `clamp(i + d, 0, largo − 1)`);
  - `valid(mods) -> bool` (alguna zona con algo);
  - `insertIndex(centers, y) -> i`: el primero cuyo centro está debajo de `y`, o el largo.
- Produces (`Chip.qml`, `.chip`):
  - alto 2,9 em, separación .6, relleno 0 .7 0 .9, radio 1,45·min(1, rk), `s2`, 650 .92 em;
  - ícono `pri`, texto cortado y `drag_indicator` (1,1 em, opacidad .5);
  - encima `s3`; elegido `pri/onpri` con radio .9·rk; `hold` → opacidad .3.
- Produces (`BarEditor.qml`):
  - `.zones`: 3 columnas con .5 em; cada zona `s1`, radio 1,4·rk, relleno .8 .6 .6, separación .35, alto mínimo 9 em, con su título. Abajo, "Sin usar": borde de 2 px `s2`, sin fondo, alto mínimo 4,6 em, chips en columnas de 12,5 em o más.
  - **Arrastre** (`md`/`mdEnd`):
    - empieza al moverse más de 6 px desde el clic izquierdo; aparece una copia que vuela con el puntero (sombra `0 1em 2em #0007`, giro −2°, escala 1,05) y el chip original queda en `hold`;
    - el chip se pasa a la zona bajo el puntero, en `insertIndex`, sobre una copia de trabajo de `mods`;
    - al soltar: si `valid`, `Config.set('mods', …)`; si no, vuelve. El arrastrado queda elegido.
  - Un clic sin arrastre lo elige.
  - Debajo, las opciones del elegido (`mopt`):
    - "Lugar" (`Seg` Izquierda/Centro/Derecha/Oculto, desc "También podés arrastrarlo");
    - "Orden" (dos `Btn` cuadrados `arrow_back`/`arrow_forward`), si está en una zona;
    - y lo propio de cada uno:

      | Isla | Opciones |
      |---|---|
      | clock | "Mostrar la fecha" (`fecha`), "Mostrar los segundos" (`segundos`), "Formato" 24 h / 12 h |
      | tags | "Se muestran como" Puntos/Números; "Cantidad" (`RangeOpt espacios 1–10`, salvo en Niri) |
      | mus | "Mostrar el nombre de la canción" (`cancion`) |
      | ctl | "Mostrar el volumen en número" (`volnum`) |

- Produces (`Barra.qml`): el grupo "Módulos: arrastralos, o tocá uno para ver sus opciones" con `BarEditor`, las opciones y el grupo "Forma": Estilo Islas/Continua, Posición Arriba/Abajo, "Al abrir un panel" La isla se transforma / Se desprende, `RangeOpt alto 30–56 px` ("Alto") y `separacion 2–20 px` ("Separación con los bordes").
- Produces (`Bar.qml`): cuando cambia `mods`, las islas que se movieron se deslizan con `Ease sp` desde su `x` anterior y las nuevas crecen de escala .3 y opacidad 0 a 1 (`bar(true)` del prototipo). Con `Motion.still`, saltan.
- [ ] **Step 1: Tests que fallan:**
  - `editor.test.mjs`: `move_between_zones`, `move_to_hidden`, `step_clamps`, `free_in_mo_order`, `invalid_when_all_empty`, `insert_index`.
  - `tst_bar_editor.qml`:
    - `test_drag_chip_to_other_zone` (arrastrar `clock` hasta la zona derecha deja `Config.c.mods.der` con `clock` y `cen` vacía);
    - `test_short_move_is_click` (4 px: no cambia `mods` y elige el chip);
    - `test_dropping_last_chip_keeps_mods`;
    - `test_mopt_for_clock` (con `clock` elegido hay 3 opciones más y el interruptor de la fecha cambia `Config.c.fecha`);
    - `test_lugar_oculto` (lo pasa a "Sin usar").
- [ ] **Step 2:** los tests. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `qmltestrunner` sobre `tst_bar_editor.qml` y `tst_bar.qml`, `node --test …`, `lint.sh`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Editor de la barra con arrastre entre zonas" -- shell/settings shell/bar/Bar.qml shell/tests`

### Task 19: Lo que la shell le pide escribir al núcleo (ola B)

**Files:** `shell/core/{Gen.qml,gen.js,apps.js}`, `shell/panels/{launcher.js,Launcher.qml}`, `shell/tests/{gen.test.mjs,apps.test.mjs,tst_gen.qml}`, `shell/tests/launcher.test.mjs`

**Interfaces:**
- Consumes: `Core.{compositor, colors, compositorConfig, writeConfig, setThemes, setRuido}`, `K.themesRequest`, `Config`, `DesktopEntries`, `Notifs.push`.
- Produces (`apps.js`, **completo**):
  - `ROLES = {ter: {cat:'TerminalEmulator', prefer:['kitty','foot']}, nav: {cat:'WebBrowser', prefer:['zen-browser','zen','firefox']}, arc: {cat:'FileManager', prefer:['folio']}, ed: {cat:'TextEditor', prefer:['nvim']}}`.
  - `program(entry)`: el nombre del primer elemento de `entry.command` sin la ruta.
  - `clean(command) -> [..]`: sin los `%f %F %u %U %i %c %k`.
  - `quote(arg)`: entre comillas simples si tiene algo fuera de `[A-Za-z0-9_./:=@+-]`.
  - `candidates(entries, role) -> [{id, name, icon, command}]`: las de `prefer` primero y en ese orden, después las demás de la categoría por nombre, sin repetir. `command` es `clean(...).map(quote).join(' ')`.
  - `chosen(entries, c, role)`: la de `c[role]` si está instalada; si no, la primera candidata; si no hay, `null`.
  - `mimeCommands(role, id) -> [argv]`:
    - `nav`: `['xdg-settings','set','default-web-browser',id]` y `['xdg-mime','default',id,'x-scheme-handler/http','x-scheme-handler/https','text/html']`;
    - `arc`: `['xdg-mime','default',id,'inode/directory']`;
    - `ed`: `['xdg-mime','default',id,'text/plain']`;
    - `ter`: `[]`.
- Produces (`gen.js`, **completo**):
  - `blurSupported(compositor)`: false en `sway` y `niri`.
  - `settings(c, colors, apps, compositor) -> Gen`: `{binds: c.atajos, apps: {terminal, browser, files} (los command, o ''), outputs: pantallas → {width: w, height: h, hz, scale: escala/100, transform: rot, vrr}, keyboard: c.teclado, blur: c.blur === 'si' && blurSupported(compositor), borders: c.temas.bordes ? {active: colors.pri, inactive: colors.s3, text: colors.on} : null}`.
  - `pretty(compositor)`: `Hyprland`, `Niri`, `Sway`, `Mango`.
- Produces (`Gen.qml`, singleton):
  - `terminal`, `browser`, `files`, `editor`: `chosen(...)` de cada rol, que siguen a `DesktopEntries` y a `Config`.
  - `start()`: lo llama `shell.qml`.
  - **Escribir:** `_texto` = `JSON.stringify(settings(...))` cuando `Config.leido`, `Core.compositor` es uno de los 4 y `generar !== 'no'`. Si no, vacío. Cuando cambia, a los 500 ms, `Core.writeConfig(JSON.parse(_texto), false)`. También al reiniciarse el núcleo (`Core.compositorChanged`).
  - **Permiso:**

    | `compositorConfig.state` | `generar` | Hace |
    |---|---|---|
    | `preguntar` | `''` | el aviso de "Textos nuevos" una vez por sesión (`symbol 'settings_alert'`) |
    | `escrito` | `''` | `Config.set('generar','si')` |

  - `accept()`: `Config.set('generar','si')` y `Core.writeConfig(…, true)`. `decline()`: `Config.set('generar','no')`.
  - **Temas y ruido:** con `temas` o `plantillas`, a los 500 ms, `Core.setThemes(...)` con `K.themesRequest`. Cuando cambia `ruido`, `Core.setRuido(ruido === 1)`.
- Produces (`launcher.js`): `terminalCommand(command, term)`: `term` es el comando de la terminal (por defecto `kitty`) → `['sh','-c','exec ' + term + ' -e "$@"','sh'].concat(command)`. `Launcher.qml` le pasa `Gen.terminal ? Gen.terminal.command : 'kitty'`.
- [ ] **Step 1: Tests que fallan:**
  - `apps.test.mjs`:
    - `candidates_prefer_installer_first` (con firefox, zen y chromium da zen, firefox, chromium);
    - `chosen_falls_back` (`nav: 'nada.desktop'` da la primera);
    - `clean_and_quote` (`['zen-browser','%u']` da `zen-browser`; un argumento con espacio va entre comillas);
    - `mime_commands`.
  - `gen.test.mjs`: `settings_shape` (con `pantallas` de ejemplo da `scale 1.5`; en `sway` da `blur false`; con `bordes 0` da `borders null`).
  - `launcher.test.mjs`: `terminal_command` con `foot`.
  - `tst_gen.qml`:
    - con `Config.leido` y el evento `compositor` `sway`, a los 500 ms se manda un `write_config` con `force:false`;
    - el evento `compositor_config` `preguntar` suma un aviso que dice "Sway", y uno segundo no suma otro;
    - `accept()` manda `force:true` y deja `generar 'si'`;
    - con `generar 'no'` no se manda nada al cambiar `atajos`;
    - cambiar `temas.qt` manda `themes` con `qt`.
- [ ] **Step 2:** los tests. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `node --test …`, `qmltestrunner` sobre `tst_gen.qml` y `tst_launcher.qml`, `lint.sh`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "La shell arma la configuración del compositor, los temas y las apps" -- shell/core shell/panels shell/tests`

---

Las Tareas 20 a 27 son una sección cada una. Todas consumen `Group`, `SetRow`, `Switch`, `Select` (con `overlay: win.overlay`), `Seg`, `RangeOpt`, `TextBox`, `Opt`, `Slider`, `Btn` y `Chooser` (Tarea 16), y la ventana (Tarea 17). Cada test QML carga la sección con un `win` de mentira (`{overlay: <Item>}`) y `Config.leido`. El `objectName` del `Group` es el ancla de `Settings.jump`.

### Task 20: Pantalla (ola C)

**Files:** `shell/settings/{display.js,sections/Pantalla.qml}`, `shell/tests/{display.test.mjs,tst_pantalla.qml}`

**Interfaces:**
- Consumes: `Core.{display, queryDisplay, setDisplay, brightness, setBrightness, compositor, caps}`, `Config.c.{pantallas, night, warm, hor, city, generar, fondo, fondoPropio}`, `K.wallpaperPath`, `gen.js pretty`.
- Produces (`display.js`, **completo**):
  - `resolutions(m) -> [[ 'WxH', 'W × H' ]]`: sin repetir, de mayor a menor área;
  - `rates(m, w, h) -> [[hz, 'N Hz']]`: redondeado, sin repetir, de menor a mayor;
  - `SCALES`, `ROTS`, `VRR`: las opciones del prototipo (`100 %`, …; `Normal`, `90°`, `180°`; `Nunca`, `Pantalla completa`, `Siempre`) con valores 100/125/150/200, 0/90/180 y `no|juego|si`;
  - `request(m, change) -> OutputCfg`: los valores actuales de `m` con `change` encima. Al cambiar la resolución, se elige la frecuencia más alta de esa resolución.
- Produces (`Pantalla.qml`), como `VW.pantalla`:
  - Al crearse, `Core.queryDisplay()`.
  - Fila "Monitor" (`Seg` con los nombres) si hay más de uno; el elegido de entrada es el de `Settings.screen`.
  - `.mon`: tarjeta `s1` (relleno 1,2, radio 1,4·rk) con el fondo actual de 16:9 y hasta 17 em de ancho (70 %), radio .8 em, borde de 4 px `pri`, girado `transform` (con `Ease sp`) y el nombre del monitor en una píldora `surface` (relleno .2 .7, radio 1, .86 650).
  - Grupo "Imagen":
    - Resolución (`Select`);
    - Frecuencia (`Seg`);
    - Escala (desc "Tamaño de todo, también de las apps");
    - Rotación;
    - "Frecuencia variable" (desc "Evita cortes en juegos"; en Sway/Mango, "Pantalla completa" lleva la nota "En <Compositor> es lo mismo que Siempre.").
    - Cada cambio: `Core.setDisplay(nombre, request(…))`.
    - Con `generar === 'no'`, una fila con el texto "Se aplica, pero no se guarda…".
  - Grupo "Luz":
    - "Brillo" (`Opt` + `Slider` `brightness_6`), visible si `Core.brightness.available`;
    - "Luz cálida" (`Switch` → `night`; desc "Reduce el azul de noche");
    - "Intensidad" (`warm`);
    - "Cuándo" A mano / Del atardecer al amanecer (`hor`). "Del atardecer…" va desactivada con la nota si `city` está vacía; si estaba elegida y se borró la ciudad, se muestra A mano.
- [ ] **Step 1: Tests que fallan:**
  - `display.test.mjs`: `resolutions_sorted_unique`, `rates_for_resolution`, `request_picks_highest_rate`.
  - `tst_pantalla.qml`:
    - al crearse manda `display_query`;
    - con el evento `display` de 2 monitores aparece la fila Monitor;
    - elegir 1920 × 1080 manda `set_display` con `width 1920` y la frecuencia más alta;
    - `test_keep_bar_counts_and_reverts`: con una ventana real (`SettingsHost`), el evento `pending:'DP-1'` muestra la barra y a los 15 s se manda `revert_display`;
    - sin ciudad, "Del atardecer al amanecer" no se puede elegir;
    - con `generar:'no'` se ve la nota.
- [ ] **Step 2:** los tests. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `qmltestrunner … tst_pantalla.qml`, `node --test …`, `lint.sh`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Ajustes: Pantalla con vuelta atrás y luz" -- shell/settings shell/tests`

### Task 21: Sonido (ola C)

**Files:** `shell/settings/{sound.js,sections/Sonido.qml}`, `shell/tests/{sound.test.mjs,tst_sonido.qml}`, el stub `Pipewire.qml` si hace falta algo más

**Interfaces:**
- Consumes: `Pipewire` (nodos con `isSink`, `isStream`, `audio.volume`, `audio.muted`, `description`, `nickname`, `name`, `properties`), `PwObjectTracker`, `Config.c.{mas, ruido}`, `Core.{ruido, setRuido}`.
- Produces (`sound.js`, **completo**):
  - `device(node) -> {label, desc, icon}`: `label` = `nickname || description || name`; `icon`:
    - `headphones`/`headset_mic` si el nombre o la descripción tienen `headphone|headset|auricular|bluez`;
    - `desktop_windows` si tienen `hdmi|displayport`;
    - si no, `speaker` o `mic`.
    - `desc` = `'Bluetooth'` con `bluez`; `'DisplayPort'`/`'HDMI'`; o `'Salida analógica'`/`'Entrada'`.
  - `outputs(nodes)` y `inputs(nodes)`: los sinks y las fuentes de audio que no son flujos.
  - `streams(nodes)`: los flujos de reproducción, con `label` = `properties['application.name'] || description`.
  - `maxVolume(mas)`: 150 o 100.
  - `toVolume(p) = p / 100` y `toPercent(v) = Math.round(v·100)`.
- Produces (`Sonido.qml`), como `VW.sonido`:
  - "Salida": una fila por salida, con un `Btn` "En uso" (`p`) o "Usar" que pone `Pipewire.preferredDefaultAudioSink`; "Volumen general" (`volume_up`); "Permitir más de 100 %" (desc "Puede distorsionar", `mas`).
  - "Volumen por app": una fila por flujo (`music_note`, o el ícono de la app); sin flujos, `Empty` "Ninguna app está sonando.".
  - "Entrada": las fuentes con "En uso"/"Usar"; "Nivel" (`mic`); "Reducción de ruido" → `Config.set('ruido', …)`. Va desactivada con "Hace falta noise-suppression-for-voice" si `!Core.ruido.available`.
  - Los deslizadores llegan a `maxVolume`; el `Slider` (0–100) se escala.
  - Un `PwObjectTracker` con los nodos visibles.
- [ ] **Step 1: Tests que fallan:**
  - `sound.test.mjs`: `device_icons_and_desc`, `streams_use_app_name`, `outputs_skip_streams`, `max_volume`.
  - `tst_sonido.qml` (nodos de mentira en el stub):
    - 2 salidas y 1 flujo dan 2 filas de salida y 1 de app;
    - "Usar" cambia `preferredDefaultAudioSink`;
    - con `mas:1`, mover al 100 % del deslizador deja el volumen en 1,5;
    - sin `ruido.available`, el interruptor está desactivado.
- [ ] **Step 2:** los tests. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `qmltestrunner … tst_sonido.qml`, `node --test …`, `lint.sh`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Ajustes: Sonido con salidas, entradas, apps y reducción de ruido" -- shell/settings shell/tests`

### Task 22: Apariencia y Movimiento (ola C)

**Files:** `shell/settings/{Thumbs.qml,Swatches.qml,sections/Apariencia.qml,sections/Movimiento.qml}`, `shell/tests/tst_apariencia.qml`

**Interfaces:**
- Consumes: `Core.{wallpapers, wallpaperDir, watch, unwatch, seeds, caps, compositor}`, `Ctl.wallFrom`, `Config.c.{fondo, fondoPropio, semilla, fuente, motor, tema, estilo, modo, redondez, opacidad, blur, letra, escala, carpeta, rebote, velocidad, calma}`, `C.TH`, `K.FONDOS`, `widgets.js oklch`, `gen.js blurSupported`, `chooser.js copyCommand`, `Panels`.
- Produces (`Thumbs.qml`), como `.thumbs`:
  - 5 columnas con .4 em de separación; cada una cuadrada, radio 1,2·rk, `s2` con la imagen recortada (`sourceSize` de 200 px);
  - la elegida es un círculo con anillo de 3 px `surface` y 6 px `pri` (con `Ease sp`);
  - las 4 incluidas primero, después `Core.wallpapers.files`, al final el "+" (`add_photo_alternate`, título "Usar una imagen tuya").
  - Clic en una incluida: `fondo = i`, `fondoPropio = ''`, `semilla = 0`. En una de la carpeta: `fondoPropio = ruta`, `semilla = 0`. En los dos casos, antes, `Ctl.wallFrom(Settings.screen, x, y)` con el punto del clic en el monitor.
  - "+": `Chooser.pick('imagen')`, después `copyCommand` a la carpeta y se elige la copia. Sin selector, `xdg-open <carpeta>`.
  - Un `DropArea` acepta urls de imágenes y hace lo mismo. Otra cosa: el aviso "No pude abrir la imagen" / "Probá con un JPG, PNG o WebP" (`broken_image`), como el prototipo.
- Produces (`Swatches.qml`), como `.sw`: círculos de 2,75 em con `oklch(.72, clamp(c, .02, .15), h)`; el elegido con radio .8 em y anillo de 3 px `surface` y 5 px `on`.
- Produces (`Apariencia.qml`), como `VW.apariencia`:
  - Mientras existe: `Core.watch('wallpapers')` y `Core.wallpaperDir(Config.c.carpeta)` (de nuevo si cambia).
  - "Fondo" (`objectName: "fondo"`):
    - `Thumbs`;
    - fila "Carpeta de fondos" con la ruta (relativa a `~`), `Btn` "Abrir" y `Btn` "Cambiar" (`Chooser.pick('carpeta')` → `carpeta`);
    - si `Core.caps.others` no está vacío, la fila del aviso de otro programa de fondo (ícono `warning`).
  - "Color":
    - Origen Del fondo / Tema fijo;
    - con Del fondo: "Motor" Smooty/Matugen (Matugen desactivado con "Hace falta instalar matugen" si `!caps.matugen`) y, con Smooty, "Color principal" (`Swatches` de `Core.seeds` → `semilla`);
    - con Tema fijo: "Tema" (los 5 de `TH`);
    - "Intensidad" Sobria/Vibrante/Intensa; "Modo" Oscuro/Claro.
  - "Superficies": Redondez 0–150 %, Opacidad 35–100 %, Desenfoque Sí/No (desactivado con la nota de Decisiones si `!blurSupported`).
  - "Texto": Letra (Google Sans/Nunito/Rubik), "Tamaño general de la shell" 80–130 %.
- Produces (`Movimiento.qml`):
  - "Resorte": Rebote 0–90 %, Velocidad 40–200 %, "Probar" (desc "Abre y cierra la isla central", `Btn p`) → `Panels.toggle('dash', Settings.screen)` y, a los 1100 ms, si sigue abierto el dash, lo cierra;
  - "Accesibilidad": "Movimiento reducido" (desc "Los cambios son inmediatos", `calma`).
- [ ] **Step 1: Tests que fallan** (`tst_apariencia.qml`):
  - al crearse manda `watch wallpapers` y `wallpaper_dir`; al destruirse, `unwatch`;
  - el evento `wallpapers` con 2 archivos da 7 miniaturas (4 + 2 + "+");
  - el clic en la quinta deja `fondoPropio` con esa ruta y emite `Ctl.wallFrom`;
  - con `motor:'matugen'` no hay `Swatches`; sin `caps.matugen`, Matugen está desactivado;
  - en `sway`, Desenfoque está desactivado con la nota;
  - con `caps.others ['swaybg']` se ve el aviso;
  - el "+" sin selector ejecuta `xdg-open` (en `Quickshell.ejecutado`);
  - Movimiento: "Probar" abre el dash y a los 1100 ms se cierra.
- [ ] **Step 2:** los tests. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `qmltestrunner … tst_apariencia.qml`, `lint.sh`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Ajustes: Apariencia con carpeta de fondos y motor de color, y Movimiento" -- shell/settings shell/tests`

### Task 23: Red y Bluetooth (ola C)

**Files:** `shell/settings/{net.js,sections/Red.qml,sections/Bluetooth.qml}`, `shell/tests/{net.test.mjs,tst_red.qml}`, el stub `Bluetooth.qml` si hace falta algo más

**Interfaces:**
- Consumes: `Core.{net, watch, unwatch, wifiRadio, wifiConnect, wifiDisconnect}`, `Bluetooth` (`defaultAdapter.{enabled, discovering}`, `devices.values` con `name`, `connected`, `paired`, `batteryAvailable`, `battery`, `icon`, `connect()`, `disconnect()`).
- Produces (`net.js`, **completo**):
  - `wifiRows(net) -> [{ssid, desc, icon, action}]`: la conectada primero (`Conectada`, `wifi`, `desconectar`); después por señal, `Con clave` (`wifi_lock`) o `Abierta` (`wifi`), con `conectar`. Sin repetir el ssid.
  - `ethernet(net)`: `'Conectado'` si `kind === 'ethernet'`; si no, `'Sin cable'`.
  - `btRows(devices) -> [{name, desc, action}]`: conectados (`Conectado` + `, batería al N %` si la da, `desconectar`), vinculados (`Vinculado`, `conectar`) y el resto (`Disponible`, `conectar`), en ese orden.
- Produces (`Red.qml`):
  - Mira `net` mientras existe.
  - "Wi-Fi": interruptor → `Core.wifiRadio`; con el wifi prendido, las filas (`Btn` "Desconectar" o `Btn t` "Conectar"). "Conectar" en una con clave abre debajo una fila con `TextBox { password: true; placeholder: "Contraseña" }` y "Conectar" → `wifiConnect(ssid, clave)`.
  - "Cable": fila "Ethernet" (`lan`).
- Produces (`Bluetooth.qml`): sin título; interruptor "Bluetooth" (`defaultAdapter.enabled`); con él prendido, las filas (ícono `headphones` si `icon` lo dice, si no `bluetooth`) y "Buscar dispositivos" (`add`, `Btn p` "Buscar"/"Parar" → `discovering`). Sin adaptador: `Empty` "No hay Bluetooth en esta compu.".
- [ ] **Step 1: Tests que fallan:** `net.test.mjs` (`wifi_rows_order_and_dedup`, `bt_rows_battery_text`); `tst_red.qml` (manda `watch net`; "Conectar" en una con clave muestra la contraseña y Enter manda `wifi_connect` con `password`; una abierta conecta directo; Bluetooth apagado no muestra filas).
- [ ] **Step 2:** los tests. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `qmltestrunner … tst_red.qml`, `node --test …`, `lint.sh`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Ajustes: Red y Bluetooth" -- shell/settings shell/tests`

### Task 24: Notificaciones y Sistema (ola C)

**Files:** `shell/settings/sections/{Avisos.qml,Sistema.qml}`, `shell/panels/notifs.js`, `shell/core/Notifs.qml`, `shell/tests/{notifs.test.mjs,tst_avisos_sistema.qml}`

**Interfaces:**
- Consumes: `Notifs.{list, setDnd}`, `Config.c.{dnd, tn, hist, crit, mudas, city, tapas}`, `Core.{caps, compositor}`, `S.VERSION`, `C.DEF`.
- Produces (`notifs.js`):
  - `shouldToast(dnd, crit, urgent, panelOpen, muted)`: con `muted` y sin urgente con `crit`, false; lo demás como antes.
  - `apps(list, mudas) -> [nombres]`: los `appName` de la lista más `mudas`, sin repetir, por nombre.
- Produces (`Notifs.qml`): pasa `Config.c.mudas.indexOf(n.appName) >= 0` como `muted`.
- Produces (`Avisos.qml`), como `VW.avisos`:
  - "Avisos": No molestar (desc "Se guardan sin mostrarse") → `Notifs.setDnd`; "Duración en pantalla" 3/5/10 s; "Conservar el historial" (desc "También después de reiniciar"); "Mostrar los urgentes siempre" (desc "Aun en juegos o con No molestar").
  - "Por app": una fila por `apps(...)` con el ícono de la app (o `notifications`); el interruptor prendido = no está en `mudas`. Sin apps: `Empty` "Todavía no llegó ningún aviso.".
- Produces (`Sistema.qml`), como `VW.sistema`:
  - "Equipo": `caps.os` (`computer`, desc "<Compositor>, sesión Wayland"); "Smooty" (`toolbar`, desc "Versión " + `VERSION`).
  - "Internet": "Ciudad del clima" (desc "Vacía: no se consulta", `TextBox` de 12 em "Tu ciudad" → `city` al aceptar); "Tapas de discos" (desc "Se bajan si el reproductor da una dirección web").
  - "Configuración":
    - "Copiar" (desc "Para compartirla o pegarla en el chat", `Btn p`): `['wl-copy', JSON.stringify(Config.c, null, 1)]` y el texto pasa a "Copiado" 1,5 s;
    - "Restablecer" (desc "Vuelve la apariencia y la barra al estado inicial"): `Config.set` de cada clave del `DEF` del prototipo (`barra` … `volnum`, más `fondoPropio` y `espacios`). La transición del fondo sale del centro arriba (`Ctl.wallFrom`).
- [ ] **Step 1: Tests que fallan:**
  - `notifs.test.mjs`: `muted_app_no_toast_unless_critical`, `apps_union_sorted`.
  - `tst_avisos_sistema.qml`:
    - con 2 avisos de "Chat" y "Correo" hay 2 filas; apagar "Chat" deja `mudas ['Chat']`;
    - "Copiar" ejecuta `wl-copy` y muestra "Copiado";
    - "Restablecer" con `alto 50` y `city 'Salta'` deja `alto 40` y `city 'Salta'`;
    - escribir la ciudad y Enter la guarda.
- [ ] **Step 2:** los tests. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `qmltestrunner` sobre `tst_avisos_sistema.qml`, `tst_notifs.qml` y `tst_notes.qml`, `node --test …`, `lint.sh`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Ajustes: Notificaciones por app y Sistema" -- shell/settings shell/panels/notifs.js shell/core/Notifs.qml shell/tests`

### Task 25: Energía, inactividad y logind (ola C)

**Files:** `shell/core/{Idle.qml,idle.js}`, `shell/settings/sections/Energia.qml`, `shell/tests/{idle.test.mjs,tst_energia.qml}`

**Interfaces:**
- Consumes: `IdleMonitor`, `Ctl.{awake, locked, lock}`, `Core.{logind, screenPower, sleepReady}`, `Config.c.{lk, so, su}`, `C.MIN`.
- Produces (`idle.js`, **completo**): `seconds(v)`: `'nunca'` → 0; si no, minutos·60.
- Produces (`Idle.qml`):
  - Tres `IdleMonitor` con `respectInhibitors: true`, `timeout` = `seconds(...)` y `enabled` = `!Ctl.awake && seconds(...) > 0`:
    - bloquear: al volverse inactivo, `Ctl.lock()`;
    - apagar pantalla: al volverse inactivo, `Core.screenPower(false)`; al volver, `Core.screenPower(true)`;
    - suspender: al volverse inactivo, `Ctl.lock()` y `systemctl suspend`.
  - Con `Core.logind`:
    - `lock` → `Ctl.lock()`;
    - `sleep` → `Ctl.lock()` y, a los 300 ms de estar `Ctl.locked` (o enseguida si ya lo estaba), `Core.sleepReady()`;
    - `wake` → `Core.screenPower(true)`.
- Produces (`Energia.qml`), como `VW.energia`:
  - "Sin actividad": Bloquear, "Apagar la pantalla", Suspender (`Select` con `MIN`); "Sin suspender" (desc "Frena todo lo anterior hasta reiniciar", `Ctl.awake`).
  - "Ahora": "Bloquear la sesión" (`lock`, `Btn p` "Bloquear" → `Ctl.lock()`).
  - "Inicio de sesión", como el prototipo: "Pantalla de inicio" (desc "Smooty sobre greetd, con el mismo estilo que el bloqueo", ícono `login`, `Btn p` "Vista previa" → `Quickshell.execDetached(["env","SMOOTY_GREETER_PREVIEW=1","qs","-p","/usr/local/share/smooty/shell/greeter/shell.qml"])`); "Sesión predeterminada" (`Select` con las sesiones instaladas de los 4 compositores → `ses`); "Mismo fondo y colores que la shell" (`dmw`); "Recordar el último usuario" (`dmu`); "Entrar sin contraseña" (`Core.greeter.auto_user` no vacío; al cambiarlo se abre la tarjeta de contraseña y se manda `Core.greeterAuto(on, <usuario actual>, <sesión>, password)`). Con `Core.greeter.installed` falso, las filas van desactivadas con su nota.
- Produces (`Login.qml`): con 1 s de espera después de cada cambio de `letra`, `redondez`, `rebote`, `velocidad`, `calma`, `ses`, `dmw` o `dmu` (y una vez al arrancar), `Core.greeterSync(K.greeterLook(Config.c, Core.compositor))`.
- [ ] **Step 1: Tests que fallan:**
  - `idle.test.mjs`: `seconds_values`.
  - `tst_energia.qml` (inicio de sesión): con `greeter.installed` falso las 5 filas están desactivadas; prender "Entrar sin contraseña", escribir `clave` y "Aplicar" manda `greeter_auto` con `on:true` y la contraseña, y ninguna propiedad guarda `clave`; cambiar `dmw` manda un `greeter_sync` con `same:false` al segundo.
  - `tst_energia.qml`:
    - `Idle {}` con `lk '10'` tiene un monitor de 600 s prendido; con `Ctl.awake` se apagan los 3; con `su 'nunca'` el de suspender está apagado;
    - poner `isIdle = true` en el de bloquear deja `Ctl.locked`;
    - en el de la pantalla manda `screen_power` `on:false` y, al volver, `on:true`;
    - el evento `logind` `sleep` bloquea y a los 300 ms manda `sleep_ready`;
    - elegir "1 minuto" en Bloquear deja `lk '1'`.
- [ ] **Step 2:** los tests. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `qmltestrunner … tst_energia.qml`, `node --test …`, `lint.sh`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Energía: inactividad, logind e inicio de sesión" -- shell/core shell/settings shell/tests`

### Task 26: Atajos (ola C)

**Files:** `shell/settings/{keys.js,BindRow.qml,Consent.qml,sections/Atajos.qml}`, `shell/tests/{keys.test.mjs,tst_atajos.qml}`

**Interfaces:**
- Consumes: `Core.{binds, compositor, compositorConfig, captureBinds}`, `Config.c.{atajos, teclado, generar}`, `Settings.capturing`, `Gen.{accept, decline}`, `gen.js pretty`.
- Produces (`keys.js`, **completo**):
  - `ORDER = ['Super','Ctrl','Alt','Mayús']`.
  - `NAMES`: `Qt.Key_*` → nombre: `Key_Space` Espacio, `Key_Print` Impr, `Key_Up/Down/Left/Right` ↑↓←→, `Key_Return`/`Key_Enter` Enter, `Key_Escape` Esc, `Key_Tab` Tab, `Key_Backspace` Retroceso, `Key_Delete` Supr, `Key_Comma` `,`, `Key_Period` `.`, `Key_F1`…`Key_F12`. Las letras y los dígitos van por su código, en mayúscula, aunque haya `Mayús`.
  - `combo(modifiers, key) -> string|null`: `null` si `key` es un modificador o no se conoce; si no, los modificadores en `ORDER` más la tecla, unidos con `' + '` (`Qt.MetaModifier` es Super).
  - `modsOnly(modifiers) -> string|null`: los modificadores; `null` si no hay.
  - `current(actions, atajos) -> [{id, label, group, keys, mods_only}]`: con los cambios de la persona encima.
  - `expand(row) -> [combos]`: las `mods_only` de espacios dan `<mods> + 1`…`9`; las de foco y mover, las 4 flechas; las demás, `[keys]`.
  - `dupes(rows) -> {id: etiqueta de otra}`: si alguna combinación expandida se repite con otra fila.
  - `GROUPS = [['shell','Tocá una combinación y presioná la nueva'],['ventanas','Ventanas'],['espacios','Espacios']]`.
  - `shown(row)`: `mods_only` en espacios → `<mods> + 1…9`; en flechas → `<mods> + flechas`.
- Produces (`BindRow.qml`): `SetRow` con `label`; `desc` "También la usa <otra>" en `Theme.err` si hay duplicado; `Btn` con `shown(row)`, o `p` y "Presioná las teclas…" mientras captura.
- Produces (`Consent.qml`): la tarjeta de "Textos nuevos" según `compositorConfig.state` y `generar`, con `Gen.accept`/`Gen.decline` (o `Config.set('generar','')` + `Gen.accept()` en "Dejar que la maneje").
- Produces (`Atajos.qml`):
  - Arriba, `Consent` si corresponde; si `compositorConfig.state === 'no_soportado'` o `'error'`, una fila con `msg`.
  - Los grupos de `GROUPS` con `BindRow`.
  - **Captura:** el clic en una fila pone `capturing` en esa fila, `Settings.capturing = true` y `Core.captureBinds(true)`. Un `FocusScope` toma las teclas:
    - Esc cancela;
    - una tecla da `combo` (o `modsOnly` en las `mods_only`) → `Config.set('atajos', …)` con esa fila;
    - después, o a los 15 s sin nada, `capturing = -1`, `Settings.capturing = false` y `Core.captureBinds(false)`. También al destruirse.
  - En Niri y Mango, debajo del primer grupo, la nota de captura de "Decisiones".
  - "Teclado": "Distribución" (`TextBox` con `teclado`, texto de ejemplo "latam", desc de "Textos nuevos").
- [ ] **Step 1: Tests que fallan:**
  - `keys.test.mjs`: `combo_orders_modifiers`, `combo_shift_digit_uses_code` (`Mayús` + `Key_1` da `Mayús + 1`), `mods_only_requires_modifier`, `dupes_expand_mods_rows` (`run: 'Super + 1'` choca con "Ir a un espacio"), `shown_texts`.
  - `tst_atajos.qml` (con el evento `binds` de 22 acciones):
    - hay 22 filas en 3 grupos;
    - capturar en "Centro de control" y presionar Super + C deja `atajos.ctl === 'Super + C'` y manda `capture_binds` on y después off;
    - `test_mods_row_keeps_only_modifiers` (en "Ir a un espacio", Super + Alt + K guarda `Super + Alt`);
    - `test_capture_timeout_resets` (a los 15 s, `capturing` vuelve y se manda off);
    - con `ctl` igual a `run` aparece "También la usa Launcher";
    - con `compositor_config preguntar` se ve la tarjeta y "Reemplazar" manda `force:true`.
- [ ] **Step 2:** los tests. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `qmltestrunner … tst_atajos.qml`, `node --test …`, `lint.sh`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Ajustes: Atajos con captura y aviso de repetidos" -- shell/settings shell/tests`

### Task 27: Apps y temas para otras apps (ola C)

**Files:** `shell/settings/{ThemeRow.qml,sections/Apps.qml}`, `shell/tests/tst_apps.qml`

**Interfaces:**
- Consumes: `apps.js` (`candidates`, `chosen`, `mimeCommands`), `Gen`, `Core.{themes, themeLink, zen, zenInstall, nvim, nvimInstall, caps}`, `Config.c.{nav, ter, arc, ed, temas, sinLinea, plantillas}`, `Chooser`.
- Produces (`ThemeRow.qml`): `SetRow` con `Switch` (`temas[id]`). Debajo, si `on && !linked && file && sinLinea` no lo tiene, una fila "¿Agregar la línea en <archivo relativo a ~>?" con `Btn p` "Sí" (`Core.themeLink(id)`) y `Btn` "No" (suma `id` a `sinLinea`). Si la fila de `Core.themes` trae `msg`, va como `desc` en `Theme.err`.
- Produces (`Apps.qml`), como `VW.apps`:
  - "Predeterminadas": Navegador, Terminal, Archivos, Editor (`Select` con `candidates`; el elegido es `chosen`). Sin candidatas, la fila dice "No hay ninguna instalada". Elegir otra hace `Config.set(rol, id)` y corre cada `mimeCommands` con `Quickshell.execDetached`.
  - "Usar los colores de la shell en":
    - Terminal (kitty), Apps GTK, Apps Qt, Bordes de ventanas;
    - Neovim (si `caps.nvim`). Al prenderlo, `Core.nvimInstall(false)`; con `nvim.state === 'preguntar'`, la fila de "Textos nuevos" ("Reemplazar" → `nvimInstall(true)`, "Cancelar" apaga `temas.nvim`);
    - Zen Browser (si `caps.zen`). Al prenderlo, si `zen.state` no es `listo`: el texto del riesgo, `TextBox { password: true }` y "Instalar" → `Core.zenInstall(clave)`, y el campo se vacía enseguida. Con `flatpak`, la nota sin contraseña; con `falta_cargador`, el texto y "Instalar de nuevo"; con `zen.msg`, el mensaje en `Theme.err`.
  - "Plantillas propias": una fila por plantilla (`description`, desc = salida, `Btn` cuadrado `delete`). "Sumar una plantilla propia": "Elegir archivo" (`Chooser.pick('archivo')`) → `TextBox` "Dónde va el resultado" → "Sumar" (agrega a `plantillas`).
- [ ] **Step 1: Tests que fallan** (`tst_apps.qml`, con `DesktopEntries` de mentira: kitty, foot, firefox, folio):
  - Terminal muestra kitty;
  - elegir firefox en Navegador ejecuta `xdg-settings set default-web-browser firefox.desktop`;
  - con el evento `themes` (kitty `on`, `linked:false`, `file`) aparece la pregunta; "Sí" manda `theme_link kitty`; "No" suma `sinLinea`;
  - prender Neovim manda `nvim_install` `force:false` y con `preguntar` aparece "Reemplazar";
  - Zen: escribir la contraseña e "Instalar" manda `zen_install` y el campo queda vacío; con `flatpak` no hay campo;
  - sumar una plantilla deja `plantillas` con `{entrada, salida}`.
- [ ] **Step 2:** los tests. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `qmltestrunner … tst_apps.qml`, `lint.sh`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Ajustes: Apps predeterminadas y colores para otras apps" -- shell/settings shell/tests`

---

### Task 29: Núcleo de la pantalla de inicio (ola B)

**Files:** `core/src/greeter/{mod,host,sync,auto}.rs`, `core/tests/greeter.rs`

**Interfaces:**
- Consumes: `Look`, `GreeterMsg`, `Pal`, `Secret`, `Event::Greeter` (Tarea 1); `files::{backup_name, write_atomic}`, `date::today`, `cmd::{run, feed}`; `image` para achicar el fondo.
- Produces (`host.rs`): `pub fn config(kind: Kind, layout: &str, qml: &str) -> String`. Cada texto empieza con la marca (`config::marker`) y tiene solo:
  - el teclado (`<layout>`, con `grp:alt_shift_toggle` si tiene coma), como en las Tareas 4 y 5;
  - sin huecos, bordes, animaciones ni atajos; Hyprland además `misc { disable_hyprland_logo = true; disable_splash_rendering = true }` (y lo que haga falta para no mostrar avisos de bienvenida, a verificar);
  - el arranque: `sh -c 'qs -p <qml>; <salir>'` (ver "Decisiones").
- Produces (`sync.rs`): `pub fn write(dir: &Path, look: &Look, pal: Option<&Pal>, wall: Option<&Path>) -> Result<(), String>`:
  - si `dir` no existe o no se puede escribir: `Err("no se puede escribir en <dir>")` sin crear nada;
  - `greeter.json` con el formato de "Decisiones": `colors` = `pal.colors` (los 12 roles en `#rrggbb`) solo con `look.same` y `pal`; si no, `null`;
  - `wallpaper.jpg`: con `look.same` y `wall`, la imagen achicada a 1920 de ancho como máximo, JPEG calidad 85; solo si cambió la ruta o la fecha del archivo; si `!look.same`, se borra;
  - `host`: el compositor de `look.session` (`hyprland|niri|sway|mango`, sin importar mayúsculas; `MangoWC` → `mango`), o vacío;
  - todo con `write_atomic` y permisos 0644.
- Produces (`auto.rs`):
  - `pub fn render(old: &str, on: bool, user: &str, session_cmd: &str) -> String`: el `config.toml` de greetd con `[initial_session]` (`command`, `user`) agregado o cambiado (con `on`) o sacado (sin `on`); lo demás del archivo queda igual, comentarios incluidos;
  - `pub fn auto_user(text: &str) -> String`: el `user` de `[initial_session]`, o vacío;
  - `pub fn set(on: bool, user: &str, session: &str, password: &Secret, sudo: &dyn Fn(&[&str], &[u8]) -> io::Result<Vec<u8>>, date: &str) -> Event`: lee `/etc/greetd/config.toml`; el `Exec` de la sesión sale del `.desktop` de `/usr/share/wayland-sessions/` cuyo `Name` es `session`; con `sudo -S -k -p ""` copia antes el archivo a su `backup_name` (solo la primera vez: si ya hay un `.bak-*`, no) y lo reemplaza con `install -m644 <temporal> /etc/greetd/config.toml`. La contraseña va solo por stdin. Contraseña mala: `Greeter { …, msg: "La contraseña no es correcta." }`.
- Produces (`mod.rs`): `status()` (`installed` = existe `SHARE/shell/greeter/shell.qml` y `config.toml` usa `smooty-greeter`; `writable` = se puede escribir en `DATA`; `auto_user`); el trabajador guarda el último `Look` y la última `Pal`/ruta, y con cada mensaje espera 1 s sin mensajes nuevos antes de `sync::write`; emite `Greeter` después de cada escritura y de cada `Auto`.
- [ ] **Step 1: Tests que fallan** (en `tempdir`, con `sudo` de mentira):
  - `host_config_has_layout_and_start` (los 4: tienen `latam`, `qs -p /x/shell.qml` y su orden de salir; ninguno tiene `bind`); `host_two_layouts_add_toggle`;
  - `sync_writes_json_colors_and_host` (`same:true` con una `Pal` da los 12 colores, `wallpaper "wallpaper.jpg"`, `host "niri"` para `session "Niri"`); `sync_not_same_has_null_colors_and_removes_wallpaper`; `sync_shrinks_wallpaper` (una imagen de 3000×1000 queda de 1920 de ancho); `sync_unwritable_dir_errors_and_creates_nothing`;
  - `render_adds_changes_and_removes_initial_session` (con comentarios que siguen iguales); `auto_user_reads_it`;
  - `set_backs_up_once_and_installs` (el primer `set` pide `cp` al `.bak-<fecha>` e `install`; el segundo, solo `install`); `set_wrong_password_message`; `password_never_in_events_or_errors`;
  - `worker_debounces_sync` (tres `Sync` seguidos dan una escritura).
- [ ] **Step 2:** `cd core && cargo test greeter`. Esperado: FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4:** `cd core && cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Núcleo de la pantalla de inicio: compositor mínimo, datos y entrar sin contraseña" -- core`

### Task 30: La pantalla de inicio (ola B)

**Files:** `shell/greeter/{shell.qml,Greeter.qml,GreeterState.qml,Look.qml,greeter.js}`, `shell/tests/{greeter.test.mjs,tst_greeter.qml}`, `shell/tests/stubs/Quickshell/Services/Greetd/*` (si hay que completar el de la Tarea 2)

**Interfaces:**
- Consumes: `Greetd` (Quickshell); las piezas puras de la shell (formas, `Spring`, `Ease`, `Btn`, `Field`, `Seg`/`Select`, los íconos) por import relativo (`../widgets`, `../core/*.js`). **No** usa los singletons que leen `~/.config/smooty` ni el núcleo (`Config`, `Core`, `Theme`, `Ctl`).
- Produces (`greeter.js`, puro):
  - `users(passwd) -> [{name, uid, gecos}]`: UID 1000–59999, shell que no termine en `nologin` ni `false`, ordenados por UID;
  - `sessions(files) -> [{name, exec}]` a partir de `[{file, text}]` de `.desktop` (`Name`, `Exec`, salteando `NoDisplay=true` y `Hidden=true`): primero los 4 compositores con sus nombres ("Hyprland", "Niri", "MangoWC", "Sway"), después los demás por nombre;
  - `pickSession(list, state, user, def) -> name`: la última de ese usuario si `remember` y sigue instalada; si no, `def`; si no, la primera;
  - `look(json) -> {dark, colors, wallpaper, font, redondez, rebote, velocidad, calma}` con Jacarandá oscuro de fábrica para lo que falte o venga mal.
- Produces (`GreeterState.qml`), mismo contrato que `LockState` de la etapa 3: `pw` (tope 512; las formas, 24), `shapes`, `busy`, `bad`, `msg`; `submit()`:
  - `Greetd.createSession(user)`; con `authMessage` que pide respuesta y no es visible → `Greetd.respond(pw)`; visible → cancela y falla con "No se pudo verificar la contraseña.";
  - `authFailure` → tiembla, "Contraseña incorrecta. Probá de nuevo.", `pw` vacía, `Greetd.cancelSession()`;
  - `readyToLaunch` → "Iniciando <sesión>…", guarda `state.json` (si `remember`) y `Greetd.launch(exec)`; con `launched`, `Qt.quit()`;
  - `error` → "No se pudo verificar la contraseña.";
  - en vista previa (`SMOOTY_GREETER_PREVIEW=1`) no llama a `Greetd`: Enter muestra "Vista previa: acá se iniciaría la sesión." y Esc sale.
- Produces (`Greeter.qml`, una `PanelWindow` por monitor con `WlrLayershell` `Overlay` y teclado `Exclusive`): la vista del prototipo (`#login`, `lview`, `lkeys`, `lsubmit`): fondo desenfocado (o liso), hora y fecha grandes, tarjeta `.lc` con `.av`, nombre (clic → siguiente usuario), campo con las formas y el botón de entrar, mensaje; abajo, la sesión (`Select`), el idioma del teclado y Suspender / Reiniciar / Apagar (`systemctl suspend|reboot|poweroff`). La tarjeta, en el monitor con el mouse al arrancar; en los demás, solo el fondo y la hora. Entrada y salida con el resorte (`.go`: escala .7 y opacidad 0).
- [ ] **Step 1: Tests que fallan:**
  - `greeter.test.mjs`: `users_filters_system_accounts`; `sessions_orders_compositors_first`; `pick_session_remembers_per_user`; `look_defaults_when_missing_or_bad`.
  - `tst_greeter.qml` (con el stub `Greetd`): `test_only_success_launches` (`authFailure` y `error` no llaman a `launch`; solo `readyToLaunch` lo hace, con el `Exec` de la sesión elegida); `test_password_cleared_after_failure`; `test_visible_prompt_is_refused`; `test_preview_never_calls_greetd`; `test_switch_user_resets_password`; `test_shapes_cap_24_password_512`.
- [ ] **Step 2:** los tests. Esperado: FAIL.
- [ ] **Step 3: Implementar.** Comprobar los nombres de `Quickshell.Services.Greetd` contra la fuente de Quickshell y ajustar el stub si difieren (decirlo en el reporte).
- [ ] **Step 4:** `node --test …`, `lint.sh` (que también revise `shell/greeter/`) y `qmltestrunner … tst_greeter.qml`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Pantalla de inicio de sesión" -- shell/greeter shell/tests`

### Task 31: Instalador (ola C)

**Files:** `install.sh`, `tools/smooty-greeter`, `core/src/setup.rs`, `core/tests/setup.rs`, `tests/install/{run.sh,fake/*}`

**Interfaces:**
- Consumes: `config::{generate, binds, write::{apply, context, main_path, factory_paths}}` (Tarea 6), `greeter` (Tarea 29), los subcomandos de la Tarea 1.
- Produces (`setup.rs`): `setup::run(home, yes, input, out)`: por cada compositor instalado (`Hyprland`, `niri`, `sway`, `mango` en el `PATH`), genera el archivo con los ajustes de fábrica (atajos de la Tarea 3, apps predeterminadas instaladas, teclado del sistema) y lo escribe con `write::apply` y sus reglas. Con `preguntar`, pregunta "Tu configuración de <Compositor> tiene cambios tuyos. ¿Guardar una copia y reemplazarla? [s/N]" (con `yes`, sí). Imprime una línea por compositor con el resultado y la copia.
- Produces (`tools/smooty-greeter`, sh): lo de "Decisiones" (orden de compositores, respaldo con `tuigreet`, salida rápida con error → `tuigreet`).
- Produces (`install.sh`, bash con `set -euo pipefail`), en este orden; cada orden con efecto pasa por `run` (que con `--dry-run` solo la imprime):
  1. Revisar: no correr como root; `pacman` presente; al menos un compositor de los 4; `sudo -v`.
  2. Paquetes: `sudo pacman -S --needed` con los de los repos (`rust`, `greetd`, `greetd-tuigreet`, `grim`, `wl-clipboard`, `cliphist`, `curl`, `wf-recorder`, letras); `quickshell` con `pacman` y, si no está en los repos, con `paru` o `yay`; si no se puede, se corta con un mensaje claro **antes** de tocar greetd.
  3. `cargo build --release` en `core/`; si falla, se corta antes de tocar nada del sistema.
  4. `sudo install` del binario y de `tools/smooty-greeter` en `/usr/local/bin/`; `shell/` a `/usr/local/share/smooty/shell/` (reemplazando la copia anterior); `~/.config/quickshell/smooty` → enlace a esa carpeta (si había otra cosa, se mueve a `.bak-<fecha>`).
  5. `smooty-core setup` (con `--yes` si se pidió).
  6. Sin `--no-greeter`: `smooty-core greeter-config <c> --layout <xkb del sistema> --qml /usr/local/share/smooty/shell/greeter/shell.qml` para cada compositor instalado → `/usr/local/share/smooty/greeter/<c>.conf`; crear `/var/lib/smooty/greeter` (de la persona, 0755) y `/var/cache/smooty-greeter` (de `greeter`, 0700); `smooty-core greeter-sync --wallpaper /usr/local/share/smooty/shell/assets/fondos/<el de fábrica>`; copia fechada de `/etc/greetd/config.toml` (solo si no hay una) y escribir `[default_session] command = "smooty-greeter"`, `user = "greeter"` (el `vt` que hubiera se conserva; si no, `1`).
  7. Otro gestor: si `systemctl is-enabled` da `enabled` para `sddm`, `gdm`, `lightdm` o `ly`, avisa "Smooty va a usar greetd como pantalla de inicio y desactivar <gestor>." (pregunta con [S/n], salvo `--yes`), lo desactiva y hace `sudo systemctl enable greetd`.
  8. Final: muestra qué hizo y las copias. Sin sesión gráfica (`$WAYLAND_DISPLAY` vacío y `$XDG_SESSION_TYPE` `tty` o vacío) → `sudo systemctl restart greetd` enseguida. Con sesión gráfica → "¿Reiniciar ahora para entrar con la pantalla de inicio de Smooty? [S/n/c]" (`c` = cerrar la sesión: `sudo systemd-run --on-active=2 systemctl restart <gestor que corría o greetd>` y `loginctl terminate-session "$XDG_SESSION_ID"`, a verificar); `S` → `systemctl reboot`. Con `--yes`, reinicia.
- [ ] **Step 1: Tests que fallan:**
  - `core/tests/setup.rs`: `setup_writes_each_installed_compositor` (con `PATH` de mentira con `niri` y `sway`, escribe los dos y no los otros); `setup_asks_when_modified` (responde `n`: no toca; `--yes`: copia y reemplaza).
  - `tests/install/run.sh` (bash, sin red; `fake/` trae `pacman`, `sudo`, `systemctl`, `cargo`, `paru`, `localectl`, `loginctl`, `systemd-run`, `smooty-core` de mentira que anotan en un registro, y `HOME`, `/etc`, `/usr/local`, `/var` redirigidos a una carpeta temporal con variables `SMOOTY_ROOT`): `dry_run_changes_nothing`; `stops_before_greetd_if_build_fails`; `quickshell_from_aur_when_not_in_repos`; `greetd_config_backed_up_once` (dos corridas: una sola copia); `other_dm_is_disabled` (con `sddm` activo: `disable sddm` y `enable greetd`); `tty_starts_greetd_now`; `graphical_session_asks_and_reboots_with_yes`; `greeter_falls_back_to_tuigreet` (`smooty-greeter` sin `qs` en el `PATH` corre `tuigreet`); `greeter_falls_back_when_host_dies_fast`.
- [ ] **Step 2:** `bash tests/install/run.sh` y `cargo test setup`. Esperado: FAIL.
- [ ] **Step 3: Implementar.** Las rutas del sistema salen de `${SMOOTY_ROOT:-}` + la ruta real, solo para los tests.
- [ ] **Step 4:** `bash tests/install/run.sh`, `shellcheck install.sh tools/smooty-greeter` (si está instalado) y `cd core && cargo test && cargo clippy --all-targets -- -D warnings`. Esperado: pasa.
- [ ] **Step 5: Commit:** `git commit -m "Instalador que deja la pantalla de inicio de Smooty" -- install.sh tools core tests`

### Task 28: README y verificación (ola D)

**Files:** `README.md`

- [ ] **Step 1: README.md.** Actualizar:
  - **Estado:** etapa 4 de 4. Ajustes funciona y Smooty genera la configuración del compositor.
  - **Configuración del compositor:**
    - qué archivo genera en cada uno, la copia `.bak-<fecha>`, el archivo personal y cómo se incluye;
    - qué pasa si ya estaba modificado;
    - `generar` y `smooty-core config <compositor> < ajustes.json` para revisar;
    - Hyprland en Lua no se genera.
  - **Atajos:** la tabla de la Tarea 3 y los nombres de IPC nuevos (`settings toggle`, `settings open <sección>`).
  - **Temas para otras apps:** `~/.config/smooty/themes/`, las líneas que se ofrecen, Neovim (`~/.config/nvim` con copia) y Zen (fx-autoconfig con `sudo`, el riesgo y el flatpak). Créditos y licencias: lucid (MIT), omarchy-nvim (MIT), fx-autoconfig (MPL-2.0).
  - **Dependencias nuevas:** las de la cabecera de este plan, cuáles son opcionales y qué pasa sin cada una.
  - **Instalación:** `./install.sh` (y `--yes`, `--dry-run`, `--no-greeter`), qué instala y dónde, y que al terminar arranca o reinicia en la pantalla de inicio.
  - **Pantalla de inicio:** cómo funciona (greetd + `smooty-greeter` + Quickshell), el respaldo con `tuigreet` y **cómo volver atrás desde una consola** (Ctrl + Alt + F2): `sudo cp /etc/greetd/config.toml.bak-<fecha> /etc/greetd/config.toml && sudo systemctl restart greetd`.
  - **Qué mirar en la PC**, en cada compositor:
    - que el archivo generado arranque bien (base, monitores, teclado, bordes, desenfoque, submapa de captura);
    - las rutas de fábrica y la versión que admite `include` en Niri;
    - la sintaxis de Mango (`exec_once`, `monitorrule`, `source`, blur, `reload_config`);
    - las órdenes en vivo de la pantalla (sobre todo Niri y `wlr-randr`) y que vuelva atrás sola;
    - la pantalla de inicio en cada compositor mínimo (que salga sola al iniciar sesión), el respaldo con `tuigreet`, Entrar sin contraseña y el final del instalador (reiniciar y cerrar sesión);
    - `wlopm` en Mango;
    - el formato de `busctl monitor --json=short` y el bloqueo antes de suspender;
    - la configuración de `pipewire` del ruido;
    - matugen (`--dry-run` y su JSON);
    - el perfil y la carpeta de Zen y el script de recarga;
    - la recarga del tema de Neovim;
    - que la ventana de Ajustes reciba el teclado al hacer clic;
    - el arrastre de imágenes a las miniaturas.
- [ ] **Step 2: Verificación completa.** Corré:
  - `cd core && cargo test && cargo clippy --all-targets -- -D warnings`, 3 veces seguidas (hay tests con tiempos);
  - `node --test shell/tests/*.test.mjs`;
  - `bash shell/tests/lint.sh`;
  - `bash tests/install/run.sh`;
  - `qmltestrunner` sobre cada `shell/tests/tst_*.qml`;
  - `printf '{}' | HOME=$(mktemp -d) core/target/debug/smooty-core config hyprland` (y `niri`, `sway`, `mango`): cada uno imprime un archivo que empieza con la marca y tiene el arranque de Smooty.

  Esperado: todo en verde y sin `QWARN` ni warnings. Si algo falla, se corrige en el archivo de la tarea que lo dueña y se dice en el reporte.
- [ ] **Step 3: Commit:** `git commit -m "README de la etapa 4" -- README.md`. El push lo hace el controlador.
