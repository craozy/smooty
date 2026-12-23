# Smooty: diseño técnico

Fecha: 2026-12-23

## Para qué es

Smooty es una **shell de escritorio propia** para Linux con Wayland: la barra,
los paneles, los avisos, el lanzador, la pantalla de bloqueo y los ajustes. Juega
en la misma liga que DankMaterialShell, Caelestia o Serpantinum, las shells que
ofrece el `os-installer`.

El diseño ya existe: es el **"Prototipo de Smooty"**
(`docs/prototipo/smooty.html`), un HTML interactivo. Este
proyecto lo convierte en una shell real **sin cambiar el diseño**: se ve, se
anima y se configura igual que el prototipo, pero con datos reales del sistema.

**El código del prototipo es la referencia.** El primer paso del plan lo copia
a `docs/prototipo/smooty.html`. De ahí salen, sin reinventarlos:

- el resorte (`adv()`, `kin()`, `ease()`);
- las formas (`SH`, `pth()`);
- los colores (`lch()`, `extract()`, `colors()`, `TH`);
- las medidas, los tiempos y los radios del CSS;
- las 12 secciones de Ajustes con sus opciones (`SEC`, `VW`, `IDX`);
- las claves de configuración (`DEF`, `R`).

La persona que lo pidió la quiere usar en su propia PC (CachyOS) y, más
adelante, ofrecerla en su instalador.

## Objetivos

- Reproducir el prototipo **tal cual**:
  - la barra de **islas** (o continua), arriba o abajo;
  - cada isla **se transforma** en su panel (o el panel "se desprende"), con
    física de resorte;
  - **todas** las animaciones: el indicador de espacios que cambia de forma, la
    ventana de Ajustes que nace del botón, el OSD de volumen, la onda de la
    música, los avisos que se descartan arrastrando, etc.;
  - **las 12 secciones de Ajustes** con todas sus opciones.
- Funcionar en los **4 entornos del `os-installer`**: Hyprland, Niri, MangoWC y
  Sway.
- Datos reales: espacios, ventana activa, audio, música, notificaciones, red,
  bluetooth, uso del sistema, portapapeles, capturas y bloqueo.
- Colores sacados del fondo de pantalla (OKLCH), aplicados a la shell y, si se
  elige, a otras apps (terminal, GTK, Qt y bordes de ventanas).
- **Pantalla de inicio de sesión propia** (agregado): al terminar de instalar
  Smooty, el equipo arranca en la pantalla de inicio de Smooty, con el mismo
  estilo que el bloqueo, para entrar a cualquiera de los 4 compositores.

## Fuera del alcance (por ahora)

- Otros idiomas: la interfaz arranca en español rioplatense, como el
  prototipo.
- Compositores fuera de los 4.
- X11.
- Empaquetado (PKGBUILD) y la opción en el `os-installer`: van en una etapa
  posterior. Mientras tanto, Smooty se instala desde el repo con
  `install.sh` (ver "Instalación").
- Las piezas **de demostración** del prototipo: las ventanas falsas del
  escritorio, la barra inferior de "Accesos de la demo" y los valores
  inventados.

## Anti-objetivos (sería un fracaso aunque "ande")

- Que se vea o se mueva distinto al prototipo: animaciones lineales, saltos al
  cambiar de destino a mitad de camino o paneles que aparecen sin transformarse.
- Que un ajuste de Pantalla deje la pantalla negra sin volver atrás solo. El
  aviso de "vuelve atrás en 15 s" es obligatorio.
- Reemplazar la configuración del compositor **sin guardar antes una copia**,
  o sin preguntar cuando la persona ya la había modificado. Tampoco se toca
  nunca el archivo personal de la persona (ver "Configuración del
  compositor").
- Depender del código de Serpantinum o copiarlo. El núcleo se escribe desde
  cero.
- Gastar CPU sin que nadie mire: la onda, el visualizador y las lecturas del
  sistema solo corren mientras se ven.

## Enfoques considerados

1. **Todo en QML.** Quickshell ya habla con Hyprland y Sway; Niri y Mango se
   leen con sus comandos. Un solo lenguaje, pero escribir la configuración de 4
   compositores y sacar colores en JavaScript es frágil y difícil de testear.
2. **QML + un núcleo propio en Rust.** QML dibuja y anima; el núcleo detecta el
   compositor, traduce sus eventos a un formato común, escribe configuración y
   calcula colores. Hay dos lenguajes, pero se puede testear y sumar un
   compositor no toca la interfaz. **Elegido.**
3. **QML + una herramienta en Rust que solo se llama cuando hace falta.** Más
   simple, pero los espacios hay que escucharlos en vivo, y eso vuelve a dejar 4
   caminos en QML.

También se miró usar `serpantinum-core` (Rust, AGPL-3.0), que ya traduce Sway,
Niri y Mango. **Se descartó** porque la persona quiere un núcleo propio que no
dependa de Serpantinum. Además no escribe la configuración del compositor ni
saca colores.

## Cómo está armado

Todo vive en este mismo repo, en dos carpetas (decidido con la persona): la
shell y el núcleo cambian juntos todo el tiempo. Si más adelante otro proyecto
quiere usar el núcleo, se separa en su propio repo.

```
shell/                     la interfaz (Quickshell + QML)
  shell.qml                arranque: una barra por monitor
  core/                    Spring.qml, Shapes.js, Theme.qml, Config.qml, Core.qml
  bar/                     Bar.qml, islas (Tags, Title, Clock, Music, Status, Bell, ...)
  panels/                  PanelHost.qml (la transformación) + Dash, Run, Clip,
                           Osd, Music, Control, Notes, Toast, Power
  settings/                SettingsWindow.qml + una vista por sección
  overlays/                Lock.qml, ShotOverlay.qml, Warm.qml
  widgets/                 Slider, Seg, Tile, Switch, Chip, Row, Btn... (piezas del prototipo)
core/                      el núcleo (Rust, un solo binario: smooty-core)
  src/compositor/          mod.rs (detección + modelo común) + hyprland, niri, sway, mango
  src/config/              escritura de configuración por compositor
  src/color/               colores del fondo y plantillas para otras apps
  src/sys/                 CPU, GPU, RAM, temperatura, brillo, red
  src/proto.rs             mensajes JSON entre la shell y el núcleo
docs/
```

### Cómo hablan la shell y el núcleo

La shell arranca `smooty-core serve` como proceso hijo (`Process` de
Quickshell) y hablan por **una línea JSON por mensaje**: la shell escribe en su
entrada y el núcleo contesta por su salida. Si la shell se cierra, el núcleo
también, así no hay un demonio suelto que administrar. Si el núcleo se cae, la
shell lo vuelve a arrancar.

- **Del núcleo a la shell (eventos):** `workspaces`, `window`, `sys`,
  `network`, `brightness`, `palette`, `display`, `error`.
- **De la shell al núcleo (pedidos):** `focus_workspace`, `watch` y `unwatch`
  de cada fuente (para no medir lo que nadie mira), `set_display`,
  `confirm_display`, `revert_display`, `write_binds`, `set_wallpaper`,
  `set_brightness`, `wifi_connect`...

El mismo binario sirve como comando suelto (`smooty-core palette fondo.jpg`,
`smooty-core detect`) para probarlo y depurarlo a mano.

Los atajos de teclado del compositor abren paneles con el `IpcHandler` de
Quickshell (`qs -c smooty ipc call panel toggle run`).

### Modelo común de espacios

Cada compositor organiza los espacios distinto. El núcleo los traduce a esta
lista por monitor:

```json
{"output":"DP-1","workspaces":[{"id":"3","index":3,"name":"3","active":true,"occupied":true}]}
```

| Compositor | De dónde lee | Qué muestra la barra |
|---|---|---|
| Hyprland | socket de eventos (`.socket2.sock`) + `hyprctl -j` | espacios 1 a N (N configurable, 5 por defecto) más los ocupados por encima de N |
| Sway | IPC de i3 (`SWAYSOCK`, suscripción a `workspace` y `window`) | igual que Hyprland |
| Niri | `NIRI_SOCKET`, `EventStream` | los espacios que existen en ese monitor (son dinámicos) |
| Mango | `mmsg` en modo escucha (a verificar: el formato exacto de su salida) | tags 1 a N (5 por defecto) |

La detección mira, en orden, `NIRI_SOCKET`, `MANGO_INSTANCE_SIGNATURE`
(a verificar el nombre), `SWAYSOCK`, `HYPRLAND_INSTANCE_SIGNATURE` y, como
respaldo, `XDG_CURRENT_DESKTOP`.

### La animación de resorte

El prototipo usa un resorte resuelto con la fórmula exacta (`adv()`): conserva
la velocidad si el destino cambia a mitad de camino. `SpringAnimation` de Qt
no es lo mismo, así que se porta esa función tal cual a un componente
`Spring.qml`, movido por `FrameAnimation`. Los ajustes **Rebote** (0 a 90 %) y
**Velocidad** (40 a 200 %) alimentan los mismos parámetros que en el
prototipo (`kin()`): `z = 1 - rebote·0,6` y `k = 380·velocidad²`, más las
variantes `fast` y `fx`.

Para las transiciones simples (colores, bordes que se redondean) se usa
`Behavior` con una curva generada a partir del mismo resorte, como hace el
prototipo con `linear()` en CSS.

**Movimiento reducido** y la preferencia del sistema hacen que todo salte al
valor final.

### La isla que se transforma en panel

Por cada monitor hay **una sola superficie** de capa (`PanelWindow`, capa
superior) del ancho de la pantalla:

- reserva solo el alto de la barra (zona exclusiva);
- dibuja las islas y, encima, el panel abierto;
- usa una **máscara de entrada** (`mask: Region`) para que los clics fuera de
  las islas y del panel lleguen a las ventanas de abajo.

Así la isla y el panel están en la misma superficie y la transformación es un
solo rectángulo que anima `x`, `y`, ancho, alto, radio y opacidad, como
`place()` y `tick()` del prototipo. La isla de origen se "convierte" en el
panel. Al abrir otro panel desde la misma isla, el contenido viejo se
desvanece (`.gh.old`). Los paneles "de paso" (OSD, aviso) se cierran solos y
pausan su cuenta mientras el puntero está encima.

El foco de teclado de esa superficie es `Exclusive` mientras hay un panel de
verdad abierto (lanzador, portapapeles, Centro de control, etc.): con
`OnDemand` el compositor no da el teclado hasta un clic, y un panel abierto por
atajo no se cerraría con Esc ni se podría escribir en él. `OnDemand` queda solo
para los paneles de paso (OSD, aviso); sin paneles, `None`.

### La ventana de Ajustes

Se dibuja **dentro de la misma superficie de capa**, no como ventana normal.
En un compositor en mosaico una ventana normal se acomodaría sola y no podría
nacer del botón ni arrastrarse como en el prototipo. Se mueve arrastrando la
cabecera, se maximiza y se cierra igual que en el prototipo.

### Fondo y colores

- El fondo lo pinta la shell (una superficie en la capa de fondo por monitor),
  con la transición de círculo que se abre desde donde se hizo clic.
- Los 4 fondos pintados del prototipo (Cordillera, Salar, Quebrada, Noche de
  luna) se generan una vez como imágenes y quedan como fondos incluidos.
  También se puede elegir una imagen propia.
- El núcleo saca hasta 4 colores semilla de la imagen con el mismo método que
  `extract()`: un histograma por tono en OKLCH. Después arma la paleta con la
  misma fórmula que `colors()` (estilos Sobria, Vibrante e Intensa; modos
  claro y oscuro) y se la manda a la shell.
- Si "Usar los colores de la shell en" está activado, el núcleo escribe
  plantillas para kitty, GTK 3/4 (`gtk.css`), Qt (`qt6ct`) y los bordes del
  compositor activo.

### Fondos y origen del color (agregado)

- **Carpeta de fondos vigilada:** por defecto `<XDG_PICTURES_DIR>/Wallpapers` (`~/Pictures/Wallpapers` si no hay carpetas XDG) (se puede
  cambiar en Apariencia). Una imagen nueva que aparece ahí (por ejemplo, un
  wallpaper recién bajado) se suma sola a las miniaturas de Ajustes →
  Apariencia → Fondo. También se puede arrastrar una imagen sobre las
  miniaturas, como en el prototipo.
- **Motor de color** (decidido con la persona): cuando el origen es "Del
  fondo", Apariencia ofrece elegir el motor:
  - **Smooty** (por defecto): el cálculo propio del núcleo, con la fórmula
    del prototipo. No necesita nada más instalado.
  - **Matugen:** el núcleo corre `matugen image <fondo> --json hex` y traduce
    los roles de Material You a los 12 colores de Smooty (el mismo mapa que
    usan las plantillas, al revés). "Intensidad" elige el esquema de matugen:
    Sobria → `scheme-neutral`, Vibrante → `scheme-tonal-spot`, Intensa →
    `scheme-vibrant`; "Modo" elige claro u oscuro. Si matugen no está
    instalado, la opción aparece desactivada con una nota.
  - Con cualquiera de los dos motores, la shell, las plantillas (kitty, GTK,
    Qt, bordes, Neovim, Zen) y las transiciones funcionan igual.

### Nombres de carpetas (decidido con la persona)

Las carpetas que crea Smooty van en inglés: `Screenshots`, `Recordings` y
`Wallpapers` (dentro de las carpetas XDG de imágenes y videos del sistema, o
`~/Pictures` y `~/Videos` si no hay), y dentro de `~/.config/smooty/` las
subcarpetas `pinned/` y `themes/`. Los archivos se llaman
`Screenshot <fecha y hora>.png` y `Recording <fecha y hora>.mp4`. Los textos
que ve la persona en la interfaz siguen en español.

### Configuración

- Se guarda en `~/.config/smooty/config.json`, con las **mismas claves que el
  objeto `C` del prototipo** (barra, lugar, abrir, rebote, velocidad, etc.) más
  las del estado `R` que se tienen que conservar (atajos, energía, apps
  predeterminadas...).
- La shell lo vigila (`FileView`) para que un cambio a mano también se vea.
- **Copiar** y **Restablecer** funcionan como en el prototipo.

### Qué hace de verdad cada parte

| Parte | Cómo |
|---|---|
| Espacios y título | núcleo (modelo común) |
| Reloj y fecha | QML |
| Volumen, salida/entrada, volumen por app, micrófono | `Quickshell.Services.Pipewire` |
| Música y controles | `Quickshell.Services.Mpris` |
| Visualizador de la música | `cava` en modo crudo (si no está instalado, se usa la animación del prototipo) |
| Notificaciones, No molestar, respuesta rápida | `NotificationServer` de Quickshell |
| Bluetooth | `Quickshell.Bluetooth` |
| Wi-Fi y Ethernet | núcleo, por D-Bus de NetworkManager |
| CPU, GPU, RAM y temperatura | núcleo (`/proc`, `/sys`; NVIDIA con `nvidia-smi` si está) |
| Brillo del monitor | núcleo: `ddcutil` para monitores externos y `/sys/class/backlight` para notebooks |
| Luz cálida | núcleo: `wlsunset` o `hyprsunset`, según el compositor |
| Lanzador | archivos `.desktop` (`DesktopEntries` de Quickshell) + la calculadora del prototipo |
| Portapapeles | `cliphist` + `wl-paste --watch` |
| Captura de área | la selección la dibuja Smooty (como el prototipo); la captura la hace `grim` |
| Grabar | `wf-recorder` (o `gpu-screen-recorder` si está) |
| Bloqueo | `WlSessionLock` + `PamContext` |
| Bloquear, apagar pantalla y suspender por inactividad | `IdleMonitor` de Quickshell |
| Apagar, reiniciar, suspender | `systemctl` |
| Clima | Open-Meteo, **solo** si hay una ciudad escrita |
| Tapas de discos | solo si el reproductor da una URL y la opción está activa |
| Pantalla (resolución, Hz, escala, rotación, VRR) | núcleo: aplica en vivo por IPC y guarda en el archivo propio, con los 15 s para volver atrás |
| Atajos | núcleo: escribe el archivo propio de atajos del compositor |
| Apps predeterminadas | `xdg-mime` / `xdg-settings` |

### Configuración del compositor

**Smooty es dueño de la configuración del compositor** (decidido con la
persona): reemplaza la que viene por defecto con el paquete oficial.

- Smooty trae una configuración base completa para cada uno de los 4
  compositores: teclado, mouse, ventanas, mover entre espacios, el arranque
  de Smooty (`exec-once`, `spawn-at-startup`, `exec`, `exec_once`) y la regla
  de desenfoque de sus capas. La base de ventanas y espacios se toma de la
  configuración por defecto de cada paquete oficial.
- El núcleo **genera** el archivo principal del compositor
  (`~/.config/hypr/hyprland.conf`, `~/.config/niri/config.kdl`,
  `~/.config/sway/config`, `~/.config/mango/config.conf`) a partir de esa base
  y de los Ajustes de Smooty (pantalla, atajos, energía, colores de bordes).
  Como lo escribe entero, no necesita leer ni interpretar la configuración
  anterior.
- **La primera vez**, guarda una copia del archivo que haya, con la fecha en
  el nombre (por ejemplo `hyprland.conf.bak-2026-12-23`), por si algo falla.
  Si el archivo no es el de fábrica del paquete (alguien lo modificó),
  pregunta antes de reemplazarlo.
- **Archivo personal:** al final del archivo generado se incluye uno que
  Smooty nunca toca (`personal.conf`, o `personal.kdl` en Niri). Ahí la
  persona agrega lo suyo a mano. Si edita directamente el archivo generado,
  se pisa la próxima vez que cambie algo en Ajustes; el archivo generado lo
  dice en un comentario al principio.
- Después de escribir, el núcleo le pide al compositor que recargue
  (`hyprctl reload`, `niri msg action load-config-file` o recarga
  automática, `swaymsg reload`, `mmsg` recarga).
- Formas de incluir el archivo personal: Hyprland `source = ...`, Sway
  `include ...`, Niri `include` (a verificar desde qué versión), Mango
  `source=` (a verificar). Si un compositor no admite incluir, el contenido
  personal se copia al final del archivo generado desde
  `~/.config/smooty/personal/<compositor>`.

- **Atajos** maneja **todos** los atajos del compositor, porque el archivo
  lo genera Smooty. La lista parte de la del prototipo (`KY`) y de los atajos
  de ventanas y espacios del paquete oficial, con estos cambios y agregados
  decididos con la persona:

  | Acción | Atajo por defecto |
  |---|---|
  | Launcher | Super + Espacio |
  | Abrir la terminal (la de Apps predeterminadas) | Super + Enter |
  | Abrir el navegador (el de Apps predeterminadas) | Super + Mayús + B |
  | Abrir el gestor de archivos (el de Apps predeterminadas) | Super + Mayús + F |
  | Elegir fondo de pantalla (abre Ajustes en Apariencia → Fondo) | Super + Mayús + W |
  | Cerrar la ventana activa | Super + Q |
  | Capturar área | Super + Mayús + S |
  | Bloquear | Super + L |
  | Panel de energía (Bloquear, Suspender, Reiniciar, Apagar) | Super + Esc |
  | Centro de control | Super + D |
  | Portapapeles | Super + V |
  | Notificaciones | Super + N |
  | Ajustes | Super + , |
  | Capturar pantalla | Mayús + Impr |
  | Grabar | Super + Impr |

  "Cerrar la ventana activa" y abrir la terminal, el navegador o los archivos son acciones del
  compositor (`killactive`, `close-window`, `kill`, `killclient`, o `exec` de
  la app), no de la shell, y van en el archivo generado. Si dos acciones
  quedan con la misma combinación, la sección Atajos lo avisa con el
  "También la usa…" del prototipo. Lo que la persona agregue en su archivo
  personal no se revisa.
- **Pantalla** muestra los valores que el compositor está usando en ese
  momento (preguntados por IPC), los aplica en vivo y los guarda en el
  archivo generado, con los 15 s para volver atrás.
- **Temas para otras apps** no son del compositor y siguen la regla de no
  pisar: Smooty escribe sus
  archivos en `~/.config/smooty/themes/` y, la primera vez que se activa cada
  uno, ofrece agregar la línea de importación (`@import` en `gtk.css`,
  `include` en kitty, el esquema de colores en `qt6ct`). Si la persona dice
  que no, no toca nada.

### Apps predeterminadas

Las apps por defecto de Smooty son **las mismas que el `os-installer` marca
por defecto** (decidido con la persona), así una instalación nueva queda
coherente sin tocar nada:

| Rol | Por defecto | Otras opciones del instalador |
|---|---|---|
| Terminal | kitty | foot |
| Navegador | Zen Browser | firefox |
| Gestor de archivos | folio | — |
| Editor | neovim | — |

La sección Apps muestra en cada lista solo las apps que están instaladas
(según sus archivos `.desktop`), con las del instalador primero. Si la
predeterminada no está instalada, se usa la primera instalada de la lista.
Los atajos Super + Enter, Super + Mayús + B y Super + Mayús + F abren la app
elegida acá.

### Temas para otras apps (plantillas)

Tomado de lucid (`Sn3akyy1/lucid`, licencia MIT; se conserva su aviso de autor
en las plantillas copiadas), decidido con la persona:

- **El núcleo llena las plantillas con los colores de Smooty.** No se usa
  matugen para calcular colores, así las apps quedan exactamente iguales a la
  shell. El núcleo acepta la sintaxis de plantillas de matugen
  (`{{colors.<rol>.default.hex}}`, `{{mode}}`, `<* if … *>`), y cada rol de
  matugen se traduce a un color de Smooty (por ejemplo `primary` → `pri`,
  `on_primary` → `onpri`, `surface` → `surface`, `surface_container` → `s1`,
  `surface_container_high` → `s2`, `surface_container_highest` → `s3`,
  `on_surface` → `on`, `on_surface_variant` → `dim`). Los roles que Smooty no
  tiene se derivan en OKLCH con la misma fórmula de `colors()`. Así sirven las
  plantillas de lucid y las de la comunidad de matugen sin cambios.
- **Plantillas incluidas:** kitty, GTK 3/4, Qt (qt6ct), bordes del
  compositor, Neovim y Zen (ventana y sitios, con GitHub incluido). Ajustes →
  Apps → "Usar los colores de la shell en" las prende o apaga, y deja sumar
  una plantilla propia desde un archivo.
- **Zen, con colores en vivo** (la persona aceptó el riesgo):
  - Smooty busca el perfil que Zen usa al arrancar, prende la opción que
    deja leer CSS propio (`toolkit.legacyUserProfileCustomizations.stylesheets`)
    y agrega al principio de `userChrome.css` y `userContent.css` el import de
    sus archivos, con copia de respaldo de lo que había.
  - Instala con sudo el cargador de fx-autoconfig en la carpeta de Zen, y un
    script en el perfil que cada 1 s revisa los CSS de Smooty y los cambia
    sin reiniciar el navegador.
  - **Riesgo conocido:** ese cargador corre cualquier script de la carpeta
    `chrome/JS` del perfil con acceso total al navegador. La sección Apps lo
    explica antes de instalarlo y pide la contraseña.
  - Si Zen está instalado como flatpak (sin carpeta accesible), los colores se
    aplican al reabrirlo.

### Neovim

Smooty trae la configuración de Neovim de Omarchy (paquete `omarchy-nvim`
del repo `omacom/omarchy-pkgs`, licencia MIT; se conserva su aviso de autor),
decidido con la persona:

- **Base:** LazyVim (starter en una versión fija) con el extra
  `editor.neo-tree`.
- **Opciones:** `relativenumber = false`, `autoformat = false` y el
  portapapeles del sistema (incluido por SSH y tmux).
- **Ajustes de plugins:** fondo transparente (también lualine y neo-tree), sin
  animación de scroll de snacks, sin aviso de novedades de LazyVim, y recarga
  del tema en vivo.
- **Atajos:** los de LazyVim, sin agregados (tecla líder `Espacio`).
- **Colores: solo los de Smooty.** No se traen los ~20 temas de Omarchy. El
  núcleo genera `lua/plugins/theme.lua` con la paleta actual (con
  `aether.nvim`, como hace Omarchy con sus plantillas) y Neovim lo recarga en
  vivo cuando cambia el fondo. Se activa con "Usar los colores de la shell en
  → Neovim" en Ajustes → Apps.
- Se instala en `~/.config/nvim` con la misma regla que el compositor: copia
  de respaldo con fecha la primera vez, y pregunta si la configuración
  existente no es la de fábrica.

### Varios monitores

El prototipo tiene una sola pantalla. En la shell real:

- hay una barra en cada monitor;
- un panel abierto con clic aparece en el monitor del clic;
- un panel abierto con atajo aparece en el monitor con foco. Por eso el modelo
  común incluye cuál es el monitor con foco;
- la ventana de Ajustes se abre en el monitor con foco y se mueve solo dentro
  de ese monitor.

### Otros programas de fondo de pantalla

Smooty pinta su propio fondo y no apaga otros programas. Si detecta uno
corriendo (`swww`, `hyprpaper`, `swaybg`), la sección Apariencia lo avisa y
explica cómo sacarlo del arranque.

### Desenfoque

El desenfoque de las islas lo hace el compositor. Smooty pide blur para su
capa (`layerrule` en Hyprland y lo equivalente en Mango y Niri, si existe).
En Sway no hay blur: el ajuste "Desenfoque" se muestra desactivado con una
nota.

### Pantalla de inicio de sesión (agregado)

Diseño: la pantalla "Inicio de sesión" del prototipo (botón de la barra de
la demo, o Ajustes → Energía y bloqueo → Inicio de sesión → Vista previa).

- **Qué se ve.** El fondo desenfocado con los colores de la shell; arriba la
  hora y la fecha grandes, como el bloqueo; al medio una tarjeta con el
  avatar (una forma con la inicial, o la foto de AccountsService si existe),
  el nombre (un clic pasa al siguiente usuario) y la contraseña, que dibuja
  una forma por letra; abajo a la izquierda la sesión (Hyprland, Niri,
  MangoWC o Sway, solo las instaladas) y abajo a la derecha el idioma del
  teclado, Suspender, Reiniciar y Apagar. Contraseña mal: la fila tiembla y
  dice "Contraseña incorrecta. Probá de nuevo.". Bien: la tarjeta se achica y
  se desvanece con "Iniciando <sesión>…".
- **Con qué se hace: greetd + Quickshell, no SDDM** (decidido al diseñarlo;
  primero se había pensado en SDDM). Razones:
  - el `os-installer` ya instala y activa `greetd` (hoy con `tuigreet`):
    Smooty solo cambia el programa que muestra, sin cambiar de gestor;
  - Quickshell trae el módulo `Quickshell.Services.Greetd`, así que la
    pantalla de inicio es QML de Smooty: las mismas formas, el mismo resorte
    y los mismos colores, sin copiar nada a la API de temas de SDDM;
  - `tuigreet` queda instalado como **respaldo**: si la pantalla de Smooty no
    puede arrancar, aparece `tuigreet` y se puede entrar igual.
- **Cómo corre.** greetd arranca `smooty-greeter` como el usuario `greeter`.
  Ese guion abre un compositor mínimo (el de la sesión predeterminada si
  está instalado; si no, el primero instalado de los 4) con una
  configuración propia de Smooty (solo el teclado y el arranque), que corre
  la pantalla de inicio de Quickshell. Al iniciar sesión, la pantalla se
  cierra, el compositor mínimo también, y greetd arranca la sesión elegida.
- **Colores y fondo.** La pantalla de inicio corre antes de que exista la
  sesión, así que no puede preguntarle nada a la shell. Cada vez que cambian
  el fondo o los colores (y "Mismo fondo y colores que la shell" está
  prendido), el núcleo copia una versión chica del fondo y los colores a
  `/var/lib/smooty/greeter/`, una carpeta que el instalador le da a la
  persona. Apagado, usa un fondo liso con el tema Jacarandá.
- **Recuerda** el último usuario y la última sesión de cada uno (en
  `/var/cache/smooty-greeter/`, del usuario `greeter`), salvo que se apague
  "Recordar el último usuario". La sesión predeterminada es la de Ajustes.
- **Entrar sin contraseña** escribe la sesión inicial de greetd
  (`initial_session`) en `/etc/greetd/config.toml`; pide la contraseña de la
  persona para `sudo`, con las mismas reglas que Zen (no se guarda, no sale
  en mensajes).
- **Seguridad:** la misma regla que el bloqueo. Solo arranca la sesión si
  greetd dice que la contraseña es correcta; la contraseña no se guarda, no
  sale en logs y se borra después de cada intento.

### Instalación (agregado)

Smooty se instala desde el repo con `./install.sh`, como un usuario común
(usa `sudo` para lo del sistema). Al terminar, **el equipo arranca en la
pantalla de inicio de Smooty** (decidido con la persona). Pasos:

1. Revisa que sea un sistema con `pacman` y que haya al menos uno de los 4
   compositores.
2. Instala lo que falta con `pacman` (y `paru` o `yay` para lo que esté en
   AUR, como `quickshell` si no está en los repos).
3. Compila el núcleo y copia Smooty a `/usr/local/` (`bin/smooty-core`,
   `bin/smooty-greeter`, `share/smooty/`). `~/.config/quickshell/smooty`
   apunta a esa copia.
4. Escribe la configuración de cada compositor instalado con las reglas de
   "Configuración del compositor" (copia fechada; si alguien la modificó,
   pregunta).
5. Pantalla de inicio: guarda una copia fechada de `/etc/greetd/config.toml`
   y lo cambia para usar `smooty-greeter`; crea `/var/lib/smooty/greeter/`
   (de la persona) y `/var/cache/smooty-greeter/` (de `greeter`); copia el
   fondo y los colores iniciales. Si hay otro gestor activo (SDDM, GDM,
   LightDM, ly), avisa, lo desactiva y activa greetd.
6. Al final muestra qué hizo y dónde quedaron las copias, y:
   - desde una consola sin sesión gráfica, arranca greetd enseguida;
   - desde una sesión gráfica, pregunta "¿Reiniciar ahora para entrar con la
     pantalla de inicio de Smooty?" (Sí por defecto); también ofrece cerrar
     la sesión en vez de reiniciar.

Opciones: `--yes` (responde que sí a todo, para el `os-installer`),
`--dry-run` (muestra lo que haría sin hacer nada) y `--no-greeter` (sin la
pantalla de inicio). El README explica cómo volver atrás desde una consola
(la copia de `config.toml`).

## Etapas

1. **Base:** el núcleo con detección y espacios de los 4 compositores; la
   barra de islas en cada monitor; `Spring.qml`; colores del fondo; y
   `config.json`.
2. **Paneles:** la transformación, el Dashboard, la Música, el Centro de
   control, las Notificaciones con sus avisos, el OSD y Apagar.
3. **Herramientas:** el lanzador con calculadora, el portapapeles, la captura,
   la grabación y la pantalla de bloqueo.
4. **Ajustes:** la ventana y las 12 secciones, incluido el editor de la barra
   con arrastre. Pantalla, Atajos y Energía escriben a través del núcleo.
   También la pantalla de inicio de sesión y el instalador (`install.sh`).
5. (Después) Empaquetado y opción en el `os-installer`.

Cada etapa deja algo que se puede usar.

## Cómo se prueba

- Núcleo: `cargo test`, con muestras reales de la salida de cada compositor
  guardadas como archivos de prueba. También se prueban la paleta (comparada
  con lo que calcula el prototipo para la misma imagen) y la escritura de
  cada archivo de configuración.
- Shell: `qmllint` en cada archivo. La prueba visual se hace en la PC de la
  persona, en cada compositor, comparando lado a lado con el prototipo.
- Este contenedor no tiene Wayland, así que la shell no se puede ver acá.

## Dependencias

Quickshell (paquete `quickshell`), Qt 6, Rust estable; en ejecución: `grim`,
`wl-clipboard`, `cliphist`, `ddcutil` (opcional), `cava` (opcional),
`wf-recorder`, `wlsunset`/`hyprsunset`, NetworkManager; para la pantalla de
inicio, `greetd` (y `greetd-tuigreet` como respaldo). Letras: Google Sans
Flex, Nunito, Rubik, JetBrains Mono y Material Symbols Rounded.

## Lo que queda para quien lo construya

- Los nombres internos de archivos y componentes QML.
- Cómo se generan e incluyen los 4 fondos pintados.
- Los detalles de cada adaptador de compositor, dentro del modelo común.
- Las decisiones marcadas como "a verificar".
- (Decidido) La licencia de Smooty es **MIT**.
