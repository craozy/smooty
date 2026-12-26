# Tanda 4: uso diario — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Alt+Tab con vista previa, selector de emojis, chuleta de atajos y modo juego.

**Architecture:** El núcleo da los atajos nuevos en los cuatro compositores, la lista de ventanas con su escritorio y orden de uso, enfocar una ventana y el perfil de energía; la shell dibuja Alt+Tab, emojis, chuleta y modo juego.

**Tech Stack:** Rust, Quickshell/QML, `cargo test`, `node --test`, `qmltestrunner`.

**Spec:** `docs/superpowers/specs/2026-12-26-tanda4-uso-diario-design.md`; prototipo `docs/prototipo/smooty.html` (commit 47e1b4f).

## Global Constraints

- Protocolo (fijo, lo usan las tareas en paralelo):
  - `{"ev":"windows","list":[{"id":"<id del compositor>","app":"kitty","title":"…","workspace":"2","output":"DP-1","focused":bool,"fullscreen":bool,"used":<ms del último foco>}]}` al arrancar y en cada cambio (desde el IPC de cada compositor; `used` lo lleva el núcleo).
  - `{"cmd":"focus_window","id":"…"}` enfoca (cambiando de escritorio si hace falta). `{"cmd":"close_window","id":"…"}`.
  - `{"cmd":"power_profile","set":"power-saver"|"balanced"|"performance"}`; `{"ev":"power_profile","current":"balanced","available":["power-saver","balanced","performance"],"error":""}` al arrancar y al cambiar (de `powerprofilesctl` o D-Bus `net.hadess.PowerProfiles`/`org.freedesktop.UPower.PowerProfiles`; sin el demonio: `available:[]` y `error` «Falta power-profiles-daemon.»).
  - Atajos nuevos (ids para `binds.rs`, mismos textos que el prototipo): `alttab` (Alt + Tab), `cerrar` (Super + Q), `completa` (Super + F), `foco` (Super + flechas, mods_only), `emojis` (Super + .), `atajos` (Super + /; también Super + F1), `juego` (Super + G); revisar choques con los existentes y los escritorios. Los que abren cosas de la shell usan el IPC como los demás (`smooty ipc …`). Alt+Tab necesita saber cuándo se suelta Alt: la shell toma el teclado (capa con foco exclusivo) mientras está abierta.
- Config (como el prototipo; revisar `DEF` y `ST` allí): estilos de Alt+Tab y «Solo este escritorio», preferencia de emojis (escribir/copiar) y tono, modo juego (prendido, automático, esconder barra) y su marca para restaurar al reiniciar.
- Textos como el prototipo, en castellano + `shell/i18n/en.js`/`pt.js`. `IDX` igual al del prototipo. Commits en español, sin atribuciones ni referencias a herramientas de IA. `install.sh`: `power-profiles-daemon` en los necesarios (y su test), README.
- Suites: `cd core && cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`; `node --test shell/tests/*.test.mjs`; `bash shell/tests/lint.sh`; `bash tests/install/run.sh`; qmltestrunner completo sin tipos nuevos de QWARN.

## Review Focus

1. Alt+Tab no deja el teclado tomado (Esc, soltar Alt, perder el foco, cerrar la ventana elegida).
2. Emojis: lo escrito va por la entrada estándar de `wtype`, no por argumentos; secuencias con ZWJ y tonos se escriben bien.
3. Modo juego: al apagar o al reiniciar la shell vuelve todo, salvo lo cambiado a mano.
4. Sin power-profiles-daemon, sin captura de ventanas o en un compositor sin algo: se degrada con un aviso, nada se rompe.
5. Atajos nuevos sin choques en los cuatro compositores (y la chuleta los marca si la persona crea uno).

---

### Task 1: Núcleo — ventanas, atajos y perfil de energía
**Files:** `core/src/compositor/*` (lista de ventanas con escritorio y foco para Hyprland, Niri, MangoWC y Sway; `focus_window`, `close_window`), `core/src/config/binds.rs` (+ tests de líneas por compositor), `core/src/sys/power.rs` (nuevo), `core/src/proto.rs`, `core/src/serve.rs`, `install.sh` + `tests/install/run.sh`, README; fixtures de cada IPC.
- [ ] Tests primero. Commit `Núcleo: ventanas, atajos nuevos y perfil de energía`.

### Task 2: Shell — Alt+Tab y chuleta de atajos
**Files:** overlay de Alt+Tab (capa con teclado exclusivo mientras está abierta, miniaturas con `ScreencopyView` y respaldo de ícono), sección Ajustes → Ventanas (settings.js SEC/IDX/FILES), chuleta (de `Core.binds`, con buscador y choques), IPC para abrirlas, i18n, README; tests.
- [ ] Usa el protocolo de Global Constraints (Task 1 en paralelo: eventos armados a mano). Commit `Alt+Tab con vista previa y chuleta de atajos`.

### Task 3: Shell — emojis y modo juego
**Files:** datos de emojis generados de CLDR (guion de generación + JSON + aviso de licencia), isla de emojis (escribir con `wtype` por stdin vía `shell/core/Entrada.qml`, copiar, Recientes en `~/.config/smooty`), modo juego (singleton: aplica y restaura con marca persistente, automático por ventanas en pantalla completa, píldora + panel + mosaico), Ajustes → Energía «Rendimiento y juegos» con el perfil de energía, i18n, README; tests.
- [ ] Usa el protocolo de Global Constraints (Task 1 en paralelo). Commit `Emojis y modo juego`.
