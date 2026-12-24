# Fondos de la web Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Buscar y bajar fondos de Wallhaven y Wallhalla desde Ajustes → Apariencia → Fondo, pestaña Web, filtrando por resolución.

**Architecture:** Un trabajador nuevo del núcleo (`core/src/sys/webwall.rs`) busca (API de Wallhaven, HTML de Wallhalla) y baja con curl a la carpeta de fondos; la shell manda `web_search` / `web_download` y dibuja los resultados.

**Tech Stack:** Rust (núcleo, curl por `sys::cmd`), Quickshell/QML (shell), `cargo test`, `node --test`, `qmltestrunner`.

**Spec:** `docs/superpowers/specs/2026-12-24-fondos-web-design.md` (referencia visual: `docs/prototipo/smooty.html`, pestañas de Fondo y la pestaña Web).

## Global Constraints

- Protocolo (JSON por línea, como los demás comandos y eventos):
  - Comando `{"cmd":"web_search","id":N,"query":"…","sources":["wallhaven","wallhalla"],"min_w":3840,"min_h":2160,"page":1}`.
  - Evento `{"event":"web_results","id":N,"source":"wallhaven"|"wallhalla","page":1,"items":[{"source","id","title","thumb","full","w","h","ext"}],"more":bool,"error":""}` — uno por fuente; `error` no vacío = esa fuente falló (los `items` vacíos).
  - Comando `{"cmd":"web_download","source":"…","id":"…","full":"https://…","ext":"jpg|png|webp"}`.
  - Evento `{"event":"web_download","source","id","state":"bajando"|"listo"|"error","progress":0..1,"path":"","msg":""}` (progreso al menos al empezar y al terminar; `path` absoluto en `listo`).
- Wallhaven: `https://wallhaven.cc/api/v1/search?q=…&purity=100&categories=111&atleast=WxH&sorting=` (`toplist` sin texto, `relevance` con texto) `&page=N`; sin clave. Wallhalla: páginas HTML públicas (investigar la URL de búsqueda y de cada fondo; las imágenes están en `/storage/wallpapers/variants/<uuid>/1/<ancho>.webp`); se quedan las que llegan a `min_w × min_h`.
- Lo bajado: `<carpeta de fondos>/wallhaven-<id>.<ext>` / `wallhalla-<id>.<ext>`, por temporal + rename en la misma carpeta; si existe, `listo` enseguida sin bajar.
- curl con `--max-time` (búsqueda 15 s, bajada 120 s), sin seguir a hosts que no sean de la fuente; solo `https`.
- Textos y aspecto como el prototipo. Commits en español, sin atribuciones ni referencias a herramientas de IA.
- Suites: `cd core && cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`; `node --test shell/tests/*.test.mjs`; `bash shell/tests/lint.sh`; qmltestrunner completo sin QWARN nuevos.

## Review Focus

1. Sin red o con una fuente caída: la otra fuente muestra sus resultados y la que falla dice cuál fue; nada se traba.
2. Una bajada que se corta a la mitad: no queda un archivo a medias en la carpeta de fondos (ni aparece en Mis fondos).
3. HTML de Wallhalla que cambió: error de esa fuente, no un pánico del núcleo ni resultados basura.
4. URL de imagen que apunta a otro host o no es https: se rechaza.
5. Cambiar de búsqueda rápido: los resultados de una búsqueda vieja (otro `id`) no pisan los nuevos.

---

### Task 1: Núcleo — buscar y bajar fondos de la web

**Files:** Create `core/src/sys/webwall.rs` (y fixtures en `core/tests/fixtures/webwall/`: una respuesta real de la API de Wallhaven y páginas reales de Wallhalla, guardadas); Modify `core/src/sys/mod.rs`, `core/src/proto.rs`, `core/src/serve.rs`; Test unidad en `webwall.rs` y `core/tests/webwall.rs` (serve de punta a punta con un curl falso).

**Interfaces:** Produces el protocolo de Global Constraints.

- [ ] Tests: Wallhaven arma la URL exacta (purity=100, atleast, sorting según haya texto, page) y parsea la fixture (id, thumb `large`, path, resolución, ext); Wallhalla parsea las fixtures (ids, miniatura, imagen completa, resolución) y filtra por `min_w×min_h`; HTML irreconocible → `error` de esa fuente; host ajeno o `http` → rechazado; bajada: temporal + rename, existente → `listo` sin curl, curl que falla → `error` y sin archivo; `web_search` con dos fuentes emite dos `web_results` con el mismo `id` aunque una falle; un pánico en una fuente no tumba el trabajador.
- [ ] Correr, ver fallar; implementar (curl por `sys::cmd`; temporales en la carpeta de fondos con nombre oculto `.smooty-<pid>.part` que la lista ignora; investigar Wallhalla con curl de verdad y guardar las fixtures); correr, ver pasar.
- [ ] Commit: `Núcleo: buscar y bajar fondos de Wallhaven y Wallhalla`.

### Task 2: Shell — pestañas de Fondo y la pestaña Web

**Files:** Modify `shell/core/Core.qml`, `shell/core/core.js` (comandos y eventos), `shell/settings/sections/Apariencia.qml`, `shell/settings/Thumbs.qml`; Create `shell/settings/WebWalls.qml` (y lo que haga falta, p. ej. `webwall.js` con la lógica pura); Modify `shell/settings/settings.js` (IDX "Fondos de la web", "Wallhaven y Wallhalla" → apariencia con salto a la pestaña Web), `README.md`; Test nuevo `shell/tests/webwall.test.mjs`, `shell/tests/tst_fondos_web.qml`.

**Interfaces:** Consumes el protocolo (Task 1 en paralelo: probar con eventos armados a mano con esa forma).

- [ ] Tests: las pestañas cambian entre Mis fondos y Web; buscar manda `web_search` con `id` nuevo, las fuentes prendidas y `min_w/min_h` de la resolución elegida (de fábrica la del monitor más cercana hacia abajo: 3840×2160 → 4K); 350 ms de espera y Enter inmediato; apagar la última fuente no se puede; resultados de un `id` viejo se ignoran; error de una fuente muestra su aviso y "Reintentar" sin borrar la otra; "No se encontró nada" y "No hay fondos de 4K…" con "Ver en 1440p"; tocar un resultado manda `web_download`, muestra el aro con el progreso y al `listo` pone el fondo (con el círculo desde la miniatura) y lo marca "Nuevo" en Mis fondos; uno ya bajado (está en la lista de fondos) muestra tilde y se pone sin bajar; las miniaturas remotas solo se cargan con la pestaña Web visible; "Cargar más" pide `page+1`.
- [ ] Correr, ver fallar; implementar como el prototipo (esqueletos con shimmer quietos con `Motion.still`); README; correr, ver pasar.
- [ ] Commit: `Ajustes: fondos de la web con Wallhaven y Wallhalla`.
