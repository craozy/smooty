# Smooty

Una shell de escritorio para Wayland: un núcleo en Rust (`core/`) y una interfaz en Quickshell/QML (`shell/`). Pensada para Hyprland, Niri, Sway y Mango.

## Estado

En desarrollo: **etapa 1 de 4 (la base)**. Ya están la barra de islas en cada monitor, el fondo de pantalla con su transición y los colores sacados del fondo. Se configura a mano en `~/.config/smooty/config.json`, que se crea en el primer arranque.

Algunas islas todavía no aparecen y los botones que abren paneles aún no hacen nada. Falta:

- **Etapa 2 (paneles):** Dashboard, Música, Centro de control, Notificaciones, OSD y Apagar.
- **Etapa 3 (herramientas):** lanzador con calculadora, portapapeles, captura, grabación y bloqueo.
- **Etapa 4 (Ajustes):** la ventana con sus 12 secciones; Smooty genera la configuración del compositor.

La referencia visual es el "Prototipo de Smooty", en `docs/prototipo/smooty.html`. El diseño está en `docs/superpowers/specs/`.

## Requisitos

- [Quickshell](https://quickshell.org) sobre Qt 6.7 o más nuevo.
- Rust estable 1.88 o más nuevo, para compilar el núcleo.
- Letras:
  - Material Symbols Rounded (la versión variable), para los íconos.
  - Google Sans Flex (si no está, se usa Nunito).
  - Rubik.
  - JetBrains Mono.

## Instalación

Desde la raíz del repo:

```sh
# Núcleo
(cd core && cargo build --release)
install -Dm755 core/target/release/smooty-core ~/.local/bin/smooty-core

# Shell
mkdir -p ~/.config/quickshell
ln -s "$PWD/shell" ~/.config/quickshell/smooty
```

`~/.local/bin` tiene que estar en el `PATH` de la sesión. Si no, se puede indicar la ruta del núcleo en la variable `SMOOTY_CORE`.

## Cómo correrla

```sh
qs -c smooty
```

Para que arranque con la sesión, agregá la línea de tu compositor a su configuración. Desde la etapa 4, Smooty genera ese archivo solo.

| Compositor | Línea |
|---|---|
| Hyprland | `exec-once = qs -c smooty` |
| Niri | `spawn-at-startup "qs" "-c" "smooty"` |
| Sway | `exec qs -c smooty` |
| Mango | `exec_once=qs -c smooty` |

## Desenfoque

El desenfoque lo hace el compositor. En Hyprland (`hyprland.conf`), con la sintaxis de reglas de la versión 0.53 en adelante:

```
layerrule = blur on, ignore_alpha 0.2, match:namespace smooty-barra
```

En versiones anteriores:

```
layerrule = blur, smooty-barra
layerrule = ignorealpha 0.2, smooty-barra
```

Falta verificar la regla en una PC real: la sintaxis cambia entre versiones de Hyprland (y la configuración en Lua usa otra forma), así que revisá la de la tuya. `ignore_alpha` evita que se desenfoquen las partes transparentes entre las islas.

Sway no tiene desenfoque.

## Tests

Desde la raíz del repo. Hacen falta Rust, Node 22 y las herramientas de Qt 6 (`qmltestrunner` y `qmllint`). No hace falta Wayland ni Quickshell.

```sh
(cd core && cargo test && cargo clippy --all-targets -- -D warnings)
node --test shell/tests/*.test.mjs
QT_QPA_PLATFORM=offscreen /usr/lib/qt6/bin/qmltestrunner -import shell -import shell/tests/stubs -input shell/tests/
bash shell/tests/lint.sh
```

## Licencia

MIT. Ver `LICENSE`.
