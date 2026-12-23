# Smooty

Una shell de escritorio para Wayland: un núcleo en Rust (`core/`) y una interfaz en Quickshell/QML (`shell/`). Pensada para Hyprland, Niri, Sway y Mango.

## Estado

En desarrollo: **etapa 2 de 4 (los paneles)**. Ya están:

- la barra de islas en cada monitor, el fondo de pantalla con su transición y los colores sacados del fondo (etapa 1);
- los paneles que nacen de su isla: Dashboard, Música, Centro de control, OSD de volumen, Notificaciones con sus avisos en pantalla, y Apagar (etapa 2).

Se configura a mano en `~/.config/smooty/config.json`, que se crea en el primer arranque. Falta:

- **Etapa 3 (herramientas):** lanzador con calculadora, portapapeles, captura, grabación y bloqueo.
- **Etapa 4 (Ajustes):** la ventana con sus 12 secciones; Smooty genera la configuración del compositor, con los atajos incluidos.
- **La isla de idioma del teclado:** necesita los eventos de teclado de los cuatro compositores, así que queda para la etapa 4.

La referencia visual es el "Prototipo de Smooty", en `docs/prototipo/smooty.html`. El diseño está en `docs/superpowers/specs/`.

## Requisitos

- [Quickshell](https://quickshell.org) sobre Qt 6.7 o más nuevo.
- Rust estable 1.88 o más nuevo, para compilar el núcleo.
- Letras:
  - Material Symbols Rounded (la versión variable), para los íconos.
  - Google Sans Flex (si no está, se usa Nunito).
  - Rubik.
  - JetBrains Mono.

### Programas que usa

Smooty llama a estos programas como subprocesos. Si falta uno, esa parte se oculta o deja un aviso en el registro de Quickshell, y lo demás sigue andando.

| Programa | Para qué | Si falta |
|---|---|---|
| NetworkManager (`nmcli`) | Wi-Fi del Centro de control e ícono de red de la isla de estado | el botón de Wi-Fi queda deshabilitado |
| `ddcutil` (opcional) | brillo de monitores externos | sin pantalla de notebook, no aparece el deslizador de brillo |
| `wlsunset` o `hyprsunset` | luz cálida (`hyprsunset` solo en Hyprland) | deja un aviso en el registro de Quickshell y el botón vuelve a apagado |
| `curl` | clima de Open-Meteo, solo si hay una ciudad escrita | no aparece el clima (el error queda en el registro de Quickshell) |
| `cava` (opcional) | visualizador del panel de Música (su configuración va en `$XDG_RUNTIME_DIR/smooty/cava.conf`) | el visualizador usa una animación propia |
| `nvidia-smi` (opcional) | uso de una GPU NVIDIA en el Dashboard (las AMD se leen de `/sys`) | la GPU muestra "–" |
| systemd y logind (`loginctl`, `systemctl`, `busctl`) | bloquear, suspender, reiniciar y apagar; brillo de notebook sin permisos especiales | los botones de Apagar no hacen nada y el brillo se escribe directo en `/sys` (puede pedir permisos) |

El audio (Pipewire), la música (Mpris), el Bluetooth (BlueZ) y las notificaciones los da Quickshell.

Mientras la luz cálida está prendida, el núcleo anota el pid de su programa en `$XDG_RUNTIME_DIR/smooty/night.pid`: si el núcleo se cae sin cerrarlo, lo cierra en el próximo arranque.

### Notificaciones

Smooty es el servidor de notificaciones del escritorio, así que no puede haber otro corriendo: cerrá y sacá del arranque a mako, dunst, swaync o el que uses. Si hay otro, los avisos le llegan a ese.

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

## Atajos

Los paneles se abren por IPC, así que cualquier atajo del compositor puede abrirlos:

```sh
qs -c smooty ipc call panel toggle <nombre>   # lo abre en el monitor con el foco, o lo cierra
qs -c smooty ipc call panel close             # cierra el que esté abierto
```

Los nombres son `dash`, `music`, `ctl` (Centro de control), `notes`, `pow` (también `energia`), `osd` y `toast`. Desde la etapa 4 Smooty escribe los atajos solo; hasta entonces, estos son ejemplos para Super+D (Centro de control), Super+N (Notificaciones) y Super+Esc (Apagar). Revisá que no choquen con atajos que ya tengas.

**Hyprland** (`hyprland.conf`):

```
bind = SUPER, D, exec, qs -c smooty ipc call panel toggle ctl
bind = SUPER, N, exec, qs -c smooty ipc call panel toggle notes
bind = SUPER, Escape, exec, qs -c smooty ipc call panel toggle energia
```

**Niri** (`config.kdl`, dentro de `binds { }`):

```
Mod+D { spawn "qs" "-c" "smooty" "ipc" "call" "panel" "toggle" "ctl"; }
Mod+N { spawn "qs" "-c" "smooty" "ipc" "call" "panel" "toggle" "notes"; }
Mod+Escape { spawn "qs" "-c" "smooty" "ipc" "call" "panel" "toggle" "energia"; }
```

**Sway** (`config`):

```
bindsym Mod4+d exec qs -c smooty ipc call panel toggle ctl
bindsym Mod4+n exec qs -c smooty ipc call panel toggle notes
bindsym Mod4+Escape exec qs -c smooty ipc call panel toggle energia
```

**Mango** (`config.conf`):

```
bind=SUPER,d,spawn,qs -c smooty ipc call panel toggle ctl
bind=SUPER,n,spawn,qs -c smooty ipc call panel toggle notes
bind=SUPER,Escape,spawn,qs -c smooty ipc call panel toggle energia
```

Falta probar estas líneas en una PC real con cada compositor: los nombres de las teclas y la sintaxis pueden cambiar entre versiones.

## Ajustes a mano

Hasta que esté la ventana de Ajustes (etapa 4), estas claves se editan en `~/.config/smooty/config.json`. Un valor que no corresponde vuelve al de fábrica, y un número fuera de rango se lleva al borde.

| Clave | Valores | Qué hace |
|---|---|---|
| `city` | texto, `""` de fábrica | ciudad del clima; vacía, no se consulta ni se muestra |
| `tapas` | `1` / `0` | mostrar la tapa del disco en Música |
| `dnd` | `0` / `1` | No molestar: los avisos van a la lista sin aparecer en pantalla |
| `tn` | `"3"`, `"5"`, `"10"` | segundos que se ve un aviso en pantalla |
| `hist` | `1` / `0` | guardar el historial de avisos en `avisos.json` |
| `crit` | `1` / `0` | los avisos urgentes aparecen aunque esté No molestar |
| `night` | `0` / `1` | luz cálida prendida |
| `warm` | `0` a `100`, `60` de fábrica | calidez de la luz cálida |

## Desenfoque

El desenfoque lo hace el compositor. La superficie de la barra ocupa toda la pantalla (para que los paneles puedan crecer y para el clic afuera), así que hay que pedirle que no desenfoque lo transparente; si no, se desenfoca la pantalla entera. En Hyprland (`hyprland.conf`), con la sintaxis de reglas de la versión 0.53 en adelante:

```
layerrule = blur on, ignore_alpha 0.2, match:namespace smooty-barra
```

En versiones anteriores:

```
layerrule = blur, smooty-barra
layerrule = ignorealpha 0.2, smooty-barra
```

Falta verificar la regla en una PC real: la sintaxis cambia entre versiones de Hyprland (y la configuración en Lua usa otra forma), así que revisá la de la tuya. `ignore_alpha 0.2` deja sin desenfocar todo lo que es casi transparente: el espacio entre las islas y el resto de la pantalla.

Sway no tiene desenfoque.

## Qué mirar en la PC

Los tests corren sin Wayland ni Quickshell, así que esto queda para probar a mano en una PC real (con Qt 6.7 o más nuevo):

- **Sombra de los paneles:** se ve suave alrededor del panel abierto y sigue su forma mientras crece desde la isla.
- **Recorte redondeado:** el contenido de cada panel (tapas de discos, imágenes de los avisos, el contenido que se desplaza) no se sale de las esquinas redondeadas.
- **Máscara de entrada:** sin un panel abierto, los clics fuera de la barra llegan a las ventanas de abajo, también mientras se ve el OSD o un aviso. Con un panel abierto, un clic en cualquier parte de cualquier monitor lo cierra.
- **Foco del teclado:** con un panel abierto con un clic o con un atajo, Esc lo cierra sin hacer clic antes (mientras está abierto, la barra de ese monitor se queda con todo el teclado), y se puede escribir en el campo para responder un aviso. Al cerrar el panel, el foco vuelve a la ventana que lo tenía. Con el OSD o un aviso en pantalla, el teclado sigue en la ventana donde estabas escribiendo.
- **OSD de volumen:** las teclas de volumen del teclado muestran el OSD en el monitor con el foco, y se va solo.
- **Centro de control:** los deslizadores de volumen, brillo y micrófono cambian el valor de verdad (y siguen los cambios hechos desde afuera); el botón de Bluetooth prende y apaga el adaptador.
- **Sin suspender:** con el botón prendido, la pantalla no se apaga ni la sesión se suspende por inactividad.
- **Varios monitores:** cada monitor tiene su barra; un panel abierto por atajo sale en el monitor con el foco, y abrir y volver a tocar la misma isla lo cierra.
- **Atajos y desenfoque:** las líneas de arriba, en tu compositor y tu versión.

## Tests

Desde la raíz del repo. Hacen falta Rust, Node 22 y las herramientas de Qt 6 (`qmltestrunner` y `qmllint`). No hace falta Wayland ni Quickshell: los tests de QML usan los de mentira de `shell/tests/stubs`.

```sh
(cd core && cargo test && cargo clippy --all-targets -- -D warnings)
node --test shell/tests/*.test.mjs
XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-$(mktemp -d)} QT_QPA_PLATFORM=offscreen /usr/lib/qt6/bin/qmltestrunner -import shell -import shell/tests/stubs -input shell/tests/
bash shell/tests/lint.sh
```

`XDG_RUNTIME_DIR` hace falta solo donde no hay sesión (un contenedor, por ejemplo): sin esa variable Qt escribe `QStandardPaths: XDG_RUNTIME_DIR not set` en la salida.

Para correr un solo archivo de QML, cambiá `-input shell/tests/` por el archivo, por ejemplo `-input shell/tests/tst_music.qml`. La salida tiene que quedar sin avisos (`QWARN`): los esperados se declaran en cada test. Si después de cambiar un stub un test falla con un error de tipos que ya no corresponde, es la caché de QML: corré con `QML_DISABLE_DISK_CACHE=1` o borrá `~/.cache/qmltestrunner`.

## Licencia

MIT. Ver `LICENSE`.
