# Smooty

Una shell de escritorio para Wayland: un núcleo en Rust (`core/`) y una interfaz en Quickshell/QML (`shell/`). Pensada para Hyprland, Niri, Sway y Mango.

## Estado

En desarrollo: **etapa 3 de 4 (las herramientas)**. Ya están:

- la barra de islas en cada monitor, el fondo de pantalla con su transición y los colores sacados del fondo (etapa 1);
- los paneles que nacen de su isla: Dashboard, Música, Centro de control, OSD de volumen, Notificaciones con sus avisos en pantalla, y Apagar (etapa 2);
- las herramientas: lanzador con calculadora, portapapeles con historial y fijados, captura de área y de pantalla, grabación y pantalla de bloqueo (etapa 3).

Se configura a mano en `~/.config/smooty/config.json`, que se crea en el primer arranque. Lo que falta está en "Qué falta".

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
| systemd y logind (`loginctl`, `systemctl`, `busctl`) | cerrar sesión, suspender, reiniciar y apagar; brillo de notebook sin permisos especiales | esos botones de Apagar no hacen nada y el brillo se escribe directo en `/sys` (puede pedir permisos) |
| `grim` | captura de área y de pantalla | aparece el aviso "No se pudo hacer la captura" |
| `wl-clipboard` (`wl-copy`, `wl-paste`) | copiar la captura, lo elegido en el portapapeles y las cuentas del lanzador; `wl-paste` llena el historial | la captura se guarda igual, con el aviso "Captura guardada"; no se copia nada más y el historial no se llena |
| `cliphist` | historial del portapapeles | el panel dice "Para tener historial hace falta cliphist." (los fijados se siguen viendo) |
| `gpu-screen-recorder` o `wf-recorder` | grabar la pantalla (si están los dos, se usa `gpu-screen-recorder`) | la isla vuelve a apagado y queda un aviso en el registro de Quickshell |
| PAM, con `/etc/pam.d/login` | comprobar la contraseña de la pantalla de bloqueo | **no uses el bloqueo**: PAM puede rechazar todas las contraseñas y dejar la sesión bloqueada |

El audio (Pipewire), la música (Mpris), el Bluetooth (BlueZ) y las notificaciones los da Quickshell.

Mientras la luz cálida está prendida, el núcleo anota el pid de su programa en `$XDG_RUNTIME_DIR/smooty/night.pid`: si el núcleo se cae sin cerrarlo, lo cierra en el próximo arranque.

Mientras corre, el núcleo también anota en esa carpeta los pid del vigía del portapapeles (`clip.pid`), del que sigue los cambios de la red (`net.pid`) y del grabador (`rec.pid`), y lo que dice el grabador al fallar (`rec.log`). No abras dos Smooty a la vez en la misma sesión: los dos núcleos usan los mismos archivos y se pisan los programas hijos (el que arranca cierra el vigía, la grabación y la luz cálida del otro).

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

Todo se abre por IPC, así que cualquier atajo del compositor puede usarlo:

| Atajo de ejemplo | Llamada (`qs -c smooty ipc call …`) | Qué hace |
|---|---|---|
| Super+Espacio | `panel toggle run` (o `lanzador`) | lanzador y calculadora |
| Super+V | `panel toggle clip` (o `portapapeles`) | portapapeles |
| Super+Mayús+S | `shot area` | capturar un área |
| Mayús+Impr | `shot screen` | capturar el monitor con el foco |
| Super+Impr | `rec toggle` | empezar o parar la grabación |
| Super+L | `lock lock` | bloquear |
| Super+D | `panel toggle ctl` | Centro de control |
| Super+N | `panel toggle notes` | Notificaciones |
| Super+Esc | `panel toggle pow` (o `energia`) | Apagar |

`panel toggle <nombre>` abre el panel en el monitor con el foco, o lo cierra; los otros nombres son `dash`, `music`, `osd` y `toast`. `panel close` cierra el que esté abierto.

Desde la etapa 4 Smooty escribe los atajos solo. Hasta entonces, estas líneas son ejemplos. **Revisá que no choquen con atajos que ya tengas** (las configuraciones de fábrica suelen usar Super+L, Super+V o Super+Espacio para otra cosa): sacá o cambiá los viejos.

**Hyprland** (`hyprland.conf`):

```
bind = SUPER, D, exec, qs -c smooty ipc call panel toggle ctl
bind = SUPER, N, exec, qs -c smooty ipc call panel toggle notes
bind = SUPER, Escape, exec, qs -c smooty ipc call panel toggle energia
bind = SUPER, space, exec, qs -c smooty ipc call panel toggle run
bind = SUPER, V, exec, qs -c smooty ipc call panel toggle clip
bind = SUPER SHIFT, S, exec, qs -c smooty ipc call shot area
bind = SHIFT, Print, exec, qs -c smooty ipc call shot screen
bind = SUPER, Print, exec, qs -c smooty ipc call rec toggle
bind = SUPER, L, exec, qs -c smooty ipc call lock lock
```

**Niri** (`config.kdl`, dentro de `binds { }`):

```
Mod+D { spawn "qs" "-c" "smooty" "ipc" "call" "panel" "toggle" "ctl"; }
Mod+N { spawn "qs" "-c" "smooty" "ipc" "call" "panel" "toggle" "notes"; }
Mod+Escape { spawn "qs" "-c" "smooty" "ipc" "call" "panel" "toggle" "energia"; }
Mod+Space { spawn "qs" "-c" "smooty" "ipc" "call" "panel" "toggle" "run"; }
Mod+V { spawn "qs" "-c" "smooty" "ipc" "call" "panel" "toggle" "clip"; }
Mod+Shift+S { spawn "qs" "-c" "smooty" "ipc" "call" "shot" "area"; }
Shift+Print { spawn "qs" "-c" "smooty" "ipc" "call" "shot" "screen"; }
Mod+Print { spawn "qs" "-c" "smooty" "ipc" "call" "rec" "toggle"; }
Mod+L { spawn "qs" "-c" "smooty" "ipc" "call" "lock" "lock"; }
```

**Sway** (`config`):

```
bindsym Mod4+d exec qs -c smooty ipc call panel toggle ctl
bindsym Mod4+n exec qs -c smooty ipc call panel toggle notes
bindsym Mod4+Escape exec qs -c smooty ipc call panel toggle energia
bindsym Mod4+space exec qs -c smooty ipc call panel toggle run
bindsym Mod4+v exec qs -c smooty ipc call panel toggle clip
bindsym Mod4+Shift+s exec qs -c smooty ipc call shot area
bindsym Shift+Print exec qs -c smooty ipc call shot screen
bindsym Mod4+Print exec qs -c smooty ipc call rec toggle
bindsym Mod4+l exec qs -c smooty ipc call lock lock
```

**Mango** (`config.conf`):

```
bind=SUPER,d,spawn,qs -c smooty ipc call panel toggle ctl
bind=SUPER,n,spawn,qs -c smooty ipc call panel toggle notes
bind=SUPER,Escape,spawn,qs -c smooty ipc call panel toggle energia
bind=SUPER,space,spawn,qs -c smooty ipc call panel toggle run
bind=SUPER,v,spawn,qs -c smooty ipc call panel toggle clip
bind=SUPER+SHIFT,s,spawn,qs -c smooty ipc call shot area
bind=SHIFT,Print,spawn,qs -c smooty ipc call shot screen
bind=SUPER,Print,spawn,qs -c smooty ipc call rec toggle
bind=SUPER,l,spawn,qs -c smooty ipc call lock lock
```

Falta probar estas líneas en una PC real con cada compositor: los nombres de las teclas y la sintaxis pueden cambiar entre versiones.

## Herramientas

### Lanzador

Se escribe apenas se abre. Muestra hasta 6 apps; con `=` al principio hace una cuenta, y Enter copia el resultado. Las apps de terminal se abren con `${TERMINAL:-kitty} -e`.

### Portapapeles

- Smooty arranca su propio `wl-paste --watch cliphist store`. Si ya tenés uno en la configuración del compositor no molesta: `cliphist` descarta los repetidos.
- Con las flechas se elige, Enter o un clic copian y cierran, Supr borra la entrada elegida y el botón de la derecha la fija. Se ven hasta 7 filas, con los fijados primero.
- Los fijados son un archivo cada uno en `~/.config/smooty/pinned/`. Las miniaturas van en `$XDG_RUNTIME_DIR/smooty/clip/`.

### Capturas y grabaciones

- Las capturas van a `Screenshots` dentro de tu carpeta de imágenes, y las grabaciones a `Recordings` dentro de la de videos. Las dos carpetas salen de `~/.config/user-dirs.dirs` (`XDG_PICTURES_DIR` y `XDG_VIDEOS_DIR`); si no dice nada, `~/Pictures` y `~/Videos`.
- La captura también queda copiada. Para capturar un área se arrastra dentro de un monitor; Esc cancela.
- Se graba el monitor con el foco, sin audio. Al parar, el grabador recibe `INT` para que cierre bien el archivo. Al cerrar o recargar la shell, Quickshell mata con `KILL` a `sh`, el intermediario con que lanzó el núcleo: el núcleo ve que se cerró su entrada y para igual la grabación con `INT` (y el vigía del portapapeles). Si al que matan es el núcleo mismo (un `kill -9`, un cuelgue), el grabador sigue hasta el próximo arranque del núcleo, que lo para con `INT` y avisa "Grabación guardada".

### Bloqueo

Se bloquea con el atajo, con Bloquear en Apagar o con el botón del Centro de control. Solo la contraseña correcta desbloquea (se comprueba con PAM, configuración `login`); Esc borra lo escrito. La primera vez probalo teniendo a mano otra consola (Ctrl+Alt+F3): si la shell se cae con la sesión bloqueada, el compositor deja la pantalla bloqueada.

Si quedás afuera (la shell se cayó con la sesión bloqueada, o no te deja escribir la contraseña), entrá con tu usuario en otra consola (Ctrl+Alt+F3) y:

- en Hyprland, dejá que otro programa retome el bloqueo y volvé a lanzar la shell desde el compositor (si la shell sigue corriendo, primero `qs kill -c smooty`):

  ```sh
  hyprctl --instance 0 'keyword misc:allow_session_lock_restore 1'
  hyprctl --instance 0 'dispatch exec qs -c smooty'
  # esperá unos segundos a que arranque
  qs -c smooty ipc call lock lock
  ```

  Volvé a la consola de la sesión (Ctrl+Alt+F1 o la que use tu sistema) y desbloqueá con la contraseña;
- si no se puede (u otro compositor no deja retomar el bloqueo), cerrá el compositor (por ejemplo `pkill -x Hyprland`): se pierde lo que estaba abierto.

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

Las herramientas, en cada compositor:

- **Lanzador y portapapeles:** reciben el teclado enseguida al abrirlos con el atajo, y al cerrarlos el foco vuelve a la ventana que lo tenía.
- **Bloqueo:**
  - se escriben bien en la contraseña las tildes con tecla muerta y los caracteres de AltGr;
  - el fondo se ve desenfocado y los números del reloj no bailan (Qt 6.5 o más nuevo);
  - bloqueá y forzá una recarga de la shell: tiene que seguir bloqueada;
  - bloqueá con otro bloqueador activo (hyprlock, por ejemplo): Smooty no se tiene que trabar, y después se tiene que poder volver a bloquear;
  - en Mango, que bloquee y desbloquee.
- **Grabación:**
  - la línea de comando real de `gpu-screen-recorder` y de `wf-recorder` (que acepten las opciones que les pasa Smooty);
  - el mp4 se reproduce después de parar;
  - grabá y cerrá la shell (`qs kill -c smooty`): el mp4 también se tiene que reproducir, y no tiene que quedar corriendo ningún grabador ni `wl-paste --watch` (`pgrep -af 'recorder|wl-paste'`);
  - grabá y recargá la shell: el mp4 se tiene que reproducir y queda un solo `wl-paste --watch`. El aviso "Grabación guardada" puede salir o no: depende de si el núcleo nuevo encuentra el grabador antes de que el viejo lo pare.
- **Captura:**
  - Esc cancela con varios monitores, estés en el que estés;
  - la capa oscura no sale en la imagen (se esperan 150 ms antes de capturar; "Capturar pantalla" espera 600 si había un panel abierto);
  - con escala distinta de 1 (fraccionaria incluida) y con varios monitores, la imagen es justo lo que elegiste. La medida que muestra es en píxeles lógicos.
- **Portapapeles:** con `cliphist` de verdad, que textos, imágenes y colores se vean bien (el formato de `cliphist list` y el de su vista previa), y que fijar y desfijar funcionen.

## Qué falta

- **Etapa 4 (Ajustes):** la ventana con sus 12 secciones; Smooty genera la configuración del compositor, con los atajos incluidos.
- El bloqueo por inactividad (`IdleMonitor`) y el `Lock` de logind: que `loginctl lock-session` bloquee y que se bloquee antes de suspender.
- La terminal de Apps para las apps de terminal, y el audio al grabar.
- La pantalla de inicio de sesión y el instalador.
- **La isla de idioma del teclado:** necesita los eventos de teclado de los cuatro compositores.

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
