# Tanda 3: módulos nuevos de la barra — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Actualizaciones, velocidad de internet, Pomodoro/temporizador y batería de auriculares en la barra.

**Architecture:** El núcleo revisa e instala actualizaciones (reusando la maquinaria de Paquetes: askpass, salida embebida) y mide el tráfico; la shell dibuja los módulos, lleva el Pomodoro y lee la batería de los auriculares del módulo Bluetooth de Quickshell.

**Tech Stack:** Rust, Quickshell/QML, `cargo test`, `node --test`, `qmltestrunner`.

**Spec:** `docs/superpowers/specs/2026-12-26-tanda3-barra-design.md`; prototipo `docs/prototipo/smooty.html` (commit a33c2d9).

## Global Constraints

- Protocolo (fijo, lo usan las dos tareas en paralelo):
  - `{"cmd":"upd_check"}` → `{"ev":"upd_list","checked":<ms desde 1970>,"next":<ms>,"repo":[{"name":"linux","old":"6.18.1.arch1-1","new":"6.18.2.arch1-1","repo":"core"}],"aur":[…, "repo":"aur"],"download":<bytes>,"checking":false,"error":""}` (también al arrancar con lo último que se sabe y cada `revisar` horas; mientras revisa manda el último con `checking:true`). Sin `checkupdates` → `error` «Falta pacman-contrib para revisar actualizaciones.».
  - `{"cmd":"upd_run","id":N,"password":"…"}` → los mismos `pkg_state`/`pkg_out` de Paquetes (mismo `id`, mismas etapas y `pct`), con `"reboot":true|false` en el `pkg_state` final `ok` (se actualizó `linux*`). Comparte con Paquetes la regla de una instalación a la vez.
  - `{"cmd":"net_watch","on":true|false}` → mientras está prendido, `{"ev":"net_speed","iface":"wlan0","rx":<bytes/s>,"tx":<bytes/s>,"today_rx":<bytes>,"today_tx":<bytes>}` una vez por segundo.
- Config (`shell/core/config.js`, mismos nombres que el prototipo): `ocultarAct:'si'`, `revisar:'1'|'6'|'24'` ('6'), `incAur:'si'`, `trafico:'ambos'|'bajada'|'grafico'`, `unidad:'mb'|'mbit'`, `tempo:'anillo'|'texto'|'pildora'`, `foco:25`, `corto:5`, `largo:15`, `ciclos:4`, `pdnd:'si'`, `auris:'ambos'|'icono'|'oculto'` (revisar los valores exactos y los estilos de `upd` en el prototipo: `DEF`, `ST`), `t3Mig` (migración única de `upd`). El núcleo lee `revisar` e `incAur` de config.json como ya lee otras claves.
- Contraseña: las mismas reglas de Paquetes (askpass atado al árbol de procesos, nunca en argv/entorno/registros/eventos).
- Textos como el prototipo, en castellano + `shell/i18n/en.js`/`pt.js`. `IDX` de Ajustes igual al del prototipo. Commits en español, sin atribuciones ni referencias a herramientas de IA. `install.sh`: `pacman-contrib` en los necesarios (y su test), README.
- Suites: `cd core && cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`; `node --test shell/tests/*.test.mjs`; `bash shell/tests/lint.sh`; `bash tests/install/run.sh`; qmltestrunner completo sin tipos nuevos de QWARN.

## Review Focus

1. Actualizar todo: la contraseña sigue las reglas de Paquetes; pacman ocupado, sin red o con un conflicto (`--noconfirm` no resuelve conflictos de archivos) terminan en un error claro, nada se traba.
2. `checkupdates` sin red o con la base sincronizándose: no rompe la lista anterior.
3. Pomodoro: pausar, saltar y reiniciar en cualquier etapa; No molestar vuelve a como estaba.
4. Velocidad: cambio de interfaz (Wi-Fi → cable), contadores que se reinician, medianoche.
5. Auriculares que no informan batería: no aparecen; varios conectados: el de menor batería.

---

### Task 1: Núcleo — actualizaciones y velocidad
**Files:** `core/src/sys/upd.rs` (nuevo; reusa `core/src/sys/pkg.rs`: askpass, etapas, salida, una a la vez), `core/src/sys/netspeed.rs` (nuevo), `core/src/proto.rs`, `core/src/serve.rs`, `install.sh` + `tests/install/run.sh` (`pacman-contrib`), README; fixtures de `checkupdates` y `paru -Qua`; fakes.
- [ ] Tests primero (protocolo exacto; parseo; periodicidad y `checking`; sin checkupdates; upd_run con los comandos exactos y `reboot`; contraseña como en Paquetes; net_watch prende/apaga; tasas, cambio de interfaz, contadores reiniciados, medianoche y guardado). Commit `Núcleo: actualizaciones y velocidad de internet`.

### Task 2: Shell — módulos `upd`, `net`, `tim` y auriculares
**Files:** `shell/bar/` (islas nuevas con sus estilos, como las demás), `shell/panels/` (paneles), `shell/core/Core.qml`/`core.js` (comandos y eventos), `shell/core/config.js` (claves, MO_KEYS, migración `t3Mig`), `shell/settings/settings.js` (ST/IDX como el prototipo), `shell/settings/sections/Modulos.qml` (tarjetas), Bluetooth.qml + panel de control (batería), un singleton para el Pomodoro, i18n, README; tests.
- [ ] Usa el protocolo de Global Constraints (Task 1 en paralelo: eventos armados a mano). Reusar la pestaña Paquetes para el flujo de Actualizar todo. Tests primero (estilos; ocultar sin actualizaciones; lista y kernel; actualizar con contraseña, reboot; net_watch solo con el módulo/panel; unidades; Pomodoro completo con No molestar; temporizador; auriculares, estilos y aviso al 15 %; migración). Commit `Barra: actualizaciones, velocidad, temporizador y auriculares`.
