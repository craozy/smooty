# Smooty

Una shell de escritorio para Wayland: un núcleo en Rust (`core/`) y una interfaz en Quickshell/QML (`shell/`). Pensada para Hyprland, Niri, Sway y Mango.

## Estado

**Etapa 4 de 4 (Ajustes).** Ya están:

- la barra en cada monitor (islas, continua o notch), el fondo de pantalla con su transición y los colores sacados del fondo (etapa 1);
- los paneles que nacen de su isla: Dashboard, Música, Centro de control, OSD de volumen, Notificaciones con sus avisos en pantalla, y Apagar (etapa 2);
- las herramientas: lanzador con calculadora, portapapeles con historial y fijados, captura de área y de pantalla, grabación y pantalla de bloqueo (etapa 3);
- la ventana de Ajustes con sus 14 secciones, y Smooty genera la configuración del compositor: atajos, monitores, teclado, bordes y desenfoque (etapa 4);
- los temas para otras apps (kitty, GTK, Qt, Neovim, Zen y el prompt de la terminal), la pantalla de inicio de sesión y el instalador (etapa 4).

Lo que queda pendiente o tiene límites conocidos está en "Qué falta".

La referencia visual es el "Prototipo de Smooty", en `docs/prototipo/smooty.html`; la del notch y el selector de fondos, en `docs/prototipo/notch-y-fondos.html`, y la del pronóstico, en `docs/prototipo/pronostico.html`. El diseño está en `docs/superpowers/specs/`.

## Requisitos

- Un sistema con `pacman` (Arch, CachyOS…), para el instalador. A mano anda en cualquier otro.
- Hyprland, Niri, Sway o Mango (al menos uno).
- [Quickshell](https://quickshell.org) sobre Qt 6.7 o más nuevo.
- Rust estable 1.88 o más nuevo, para compilar el núcleo.
- Letras:
  - Material Symbols Rounded (la versión variable), para los íconos.
  - Google Sans Flex. El instalador no la instala: si no está, se usa Nunito.
  - Rubik (el instalador la trae de AUR, con `paru` o `yay`).
  - JetBrains Mono.

### Programas que usa

Smooty llama a estos programas como subprocesos. Si falta uno, esa parte se oculta, se muestra desactivada con una nota o deja un aviso, y lo demás sigue andando. El instalador pone los que no dicen "opcional".

| Programa | Para qué | Si falta |
|---|---|---|
| NetworkManager (`nmcli`) | Wi-Fi del Centro de control y de Ajustes → Red, ícono de red de la isla de estado | el botón de Wi-Fi queda deshabilitado |
| `ddcutil` (opcional) | brillo de monitores externos | sin pantalla de notebook, no aparece el deslizador de brillo |
| `wlsunset` o `hyprsunset` | luz cálida (`hyprsunset` solo en Hyprland) | deja un aviso en el registro de Quickshell y el botón vuelve a apagado |
| `curl` | clima y pronóstico de Open-Meteo, la ubicación de la ciudad para la luz cálida "Del atardecer al amanecer" y los fondos de la web y la búsqueda en AUR | no aparece el clima (el error queda en el registro de Quickshell) y la pestaña Web avisa que no se pudo buscar |
| `cava` (opcional) | visualizador del panel de Música (su configuración va en `$XDG_RUNTIME_DIR/smooty/cava.conf`) | el visualizador usa una animación propia |
| `nvidia-smi` (opcional) | uso de una GPU NVIDIA en el Dashboard (las AMD se leen de `/sys`) | la GPU muestra "–" |
| systemd y logind (`loginctl`, `systemctl`, `busctl`, `systemd-inhibit`, `localectl`) | cerrar sesión, suspender, reiniciar y apagar; brillo de notebook sin permisos especiales; bloquear antes de suspender; la distribución del teclado del sistema | esos botones de Apagar no hacen nada y el brillo se escribe directo en `/sys` (puede pedir permisos); sin `localectl`, el teclado es `us` |
| `gdbus` (de `glib2`) | escuchar a logind: `loginctl lock-session` bloquea, y se bloquea antes de suspender | el núcleo avisa "no está instalado gdbus" y esos dos bloqueos no pasan |
| `gsettings` (de `glib2`) | modo claro u oscuro de GTK (`color-scheme`) y las apps GTK sin botones de ventana (`button-layout`) | las apps GTK no cambian de modo solas; los botones de ventana se sacan solo en `settings.ini` |
| `xdg-desktop-portal-gtk` | que las apps con el tema "como el sistema" (Claude, las páginas en Zen, Electron…) sepan si Smooty está en modo claro u oscuro: leen `color-scheme` por el portal, y los de Hyprland y wlroots no lo dan | esas apps quedan siempre en claro |
| `grim` | captura de área y de pantalla | aparece el aviso "No se pudo hacer la captura" |
| `wl-clipboard` (`wl-copy`, `wl-paste`) | copiar la captura, lo elegido en el portapapeles y las cuentas del lanzador; `wl-paste` llena el historial | la captura se guarda igual, con el aviso "Captura guardada"; no se copia nada más y el historial no se llena |
| `cliphist` | historial del portapapeles | el panel dice "Para tener historial hace falta cliphist." (los fijados se siguen viendo) |
| `gpu-screen-recorder` o `wf-recorder` | grabar la pantalla (si están los dos, se usa `gpu-screen-recorder`) | la isla vuelve a apagado y queda un aviso en el registro de Quickshell |
| PAM, con `/etc/pam.d/login` | comprobar la contraseña de la pantalla de bloqueo | **no uses el bloqueo**: PAM puede rechazar todas las contraseñas y dejar la sesión bloqueada |
| `xdg-mime` y `xdg-settings` (de `xdg-utils`) | apps predeterminadas (Ajustes → Apps) y abrir la carpeta de fondos | la app queda elegida en Smooty, pero no en el sistema |
| `cmp` (de `diffutils`) | no copiar dos veces el mismo fondo a la carpeta de fondos | el fondo se copia igual, pero si ya estaba puede quedar repetido como `nombre-2` |
| `pipewire` y `pactl` (de `libpulse`) | reducción de ruido del micrófono | el núcleo avisa que falta |
| `secret-tool` (de `libsecret`) | guardar y leer las claves de la IA en la nube en el llavero del sistema (nunca en texto plano) | Ajustes → Inteligencia artificial avisa "Falta secret-tool para guardar la clave en el llavero" y el motor Nube no anda: la IA usa solo el motor Local |
| `gnome-keyring` (opcional; o KeePassXC con Secret Service) | el llavero del sistema (Secret Service) donde `secret-tool` guarda las claves. Al arrancar y cuando cambian los ajustes, Smooty solo mira si la clave está, sin desbloquear el llavero (si está bloqueado, Ajustes dice "Guardada en el llavero" sin sus últimos 4); el llavero se desbloquea recién cuando un pedido a la nube necesita la clave | Ajustes → Inteligencia artificial avisa "No hay un llavero del sistema (Secret Service): instalá gnome-keyring (o KeePassXC con Secret Service) y volvé a entrar a la sesión." y el motor Nube no anda |
| `ollama` (opcional) | el motor Local de la IA, en `127.0.0.1:11434` (y bajar un modelo: `ollama pull llama3.2:3b`) | Ajustes → Inteligencia artificial dice que Ollama "No está instalado" y muestra cómo instalarlo; con el motor Automático se usa la nube, y las funciones privadas dicen "Sin motor" con cómo instalarlo |
| `pw-record` (de `pipewire`) | grabar el micrófono para el dictado | el dictado avisa "Falta pw-record para grabar el micrófono" |
| `whisper-cli` (de `whisper-cpp`, opcional) | pasar a texto lo dictado, en la PC (con el modelo de `~/.local/share/smooty/whisper/`) | el dictado avisa "Falta whisper-cli para el dictado" con cómo instalarlo |
| `wtype` | escribir lo dictado y el emoji elegido donde está el foco | lo dictado queda copiado y se avisa "No se pudo escribir con wtype: el texto quedó copiado."; el emoji queda copiado y se avisa "No se pudo escribir: quedó copiado" |
| `noise-suppression-for-voice` (opcional) | el filtro de la reducción de ruido | la opción queda desactivada: "Hace falta noise-suppression-for-voice" |
| `matugen` (opcional) | el motor de color "Matugen" de Apariencia | la opción queda desactivada: "Hace falta instalar matugen" |
| `qt6-multimedia` | reproducir los fondos animados de video (`mp4`, `webm`, `mkv`) | se ven quietos en su primer cuadro y Apariencia avisa "Para que los videos se muevan hace falta qt6-multimedia"; los GIF se mueven igual |
| `ffmpeg` (opcional) | las miniaturas de los fondos animados (su primer cuadro, en `~/.cache/smooty/thumbs/`), y de ahí sus colores | las miniaturas de los videos son un ícono, sus colores son los del tema (los de un GIF salen igual de su primer cuadro) y, sin `qt6-multimedia`, no se ve el primer cuadro |
| `zenity` o `kdialog` (opcional) | elegir una imagen, la carpeta de fondos o una plantilla propia | el "+" de los fondos abre la carpeta con el gestor de archivos; "Cambiar" la carpeta y "Sumar una plantilla propia" dicen "Hace falta zenity o kdialog" |
| `wlr-randr` (Mango) | cambiar la pantalla en vivo en Mango | el núcleo avisa "no está instalado wlr-randr" |
| `wlopm` (Mango) | apagar la pantalla por inactividad en Mango | el núcleo avisa "no está instalado wlopm" |
| `power-profiles-daemon` (o `tuned-ppd`) | el perfil de energía (Ahorro · Equilibrado · Rendimiento) de Ajustes → Energía y del modo juego. El núcleo lo lee y lo cambia con `busctl` y escucha los cambios con un solo `gdbus monitor`: al servicio o, mientras no está (con tlp, por ejemplo), al bus, que avisa si aparece (si se cae, lo vuelve a arrancar esperando cada vez más, hasta un minuto; mientras tanto, y sin `gdbus`, lo vuelve a leer cada 10 s). Al cambiarlo no pregunta la contraseña: si polkit no lo deja, avisa | el perfil no se puede elegir y Ajustes avisa "Falta power-profiles-daemon." |
| `upower` (opcional) | la batería en la barra ("Mostrar la batería", en Ajustes → Módulos) | la batería no aparece; Quickshell avisa una vez que no pudo arrancar UPower |
| `starship` (opcional) | el prompt de Smooty en la terminal | Ajustes → Terminal no ofrece los estilos de prompt |
| `sudo` | instalar el cargador de Zen, "Entrar sin contraseña" y los paquetes del lanzador (Paquetes usa `/usr/bin/sudo` y `/usr/bin/pacman`, con su ruta fija; cómo le llega la contraseña, en "Lanzador → Paquetes → Seguridad") | esas opciones no se pueden aplicar; Paquetes dice "Falta sudo para instalar paquetes." |
| `checkupdates` (de `pacman-contrib`, en `/usr/bin`) y `fakeroot` | revisar las actualizaciones de la barra sin tocar la base del sistema ni pedir contraseña: sincroniza una copia propia de las bases en `$XDG_RUNTIME_DIR/smooty/checkup-db/`; lo de AUR lo revisa `paru -Qua` (o `yay -Qua`) | las actualizaciones dicen "Falta pacman-contrib para revisar actualizaciones." (o "Falta fakeroot para revisar actualizaciones.") |
| `paru` o `yay` (opcional, en `/usr/bin`) | instalar paquetes de AUR desde la pestaña Paquetes del lanzador. **Instalar un paquete de AUR es confiarle root y tu contraseña a su PKGBUILD**: ver "Lanzador → Paquetes → Seguridad" | los resultados de AUR se ven, pero Instalar dice "Para AUR hace falta paru o yay." |
| `nvim` (0.11.2 o más nuevo) y `git` (opcional) | Neovim con los colores de Smooty | sin `nvim`, la fila de Neovim no aparece; sin `git` o sin red, Neovim no puede bajar sus plugins |
| `greetd`, `greetd-tuigreet` y `systemd-run` | la pantalla de inicio de sesión, su respaldo y el final del instalador | sin `tuigreet`, la pantalla de inicio cae a `agreety` |

El audio (Pipewire), la música (Mpris), el Bluetooth (BlueZ), las notificaciones, la inactividad (`IdleMonitor`) y las apps instaladas los da Quickshell.

Mientras la luz cálida está prendida, el núcleo anota el pid de su programa en `$XDG_RUNTIME_DIR/smooty/night.pid`: si el núcleo se cae sin cerrarlo, lo cierra en el próximo arranque.

Mientras corre, el núcleo también anota en esa carpeta los pid del vigía del portapapeles (`clip.pid`), del que sigue los cambios de la red (`net.pid`), del grabador (`rec.pid`) y del filtro de ruido, y lo que dice el grabador al fallar (`rec.log`). No abras dos Smooty a la vez en la misma sesión: los dos núcleos usan los mismos archivos y se pisan los programas hijos (el que arranca cierra el vigía, la grabación y la luz cálida del otro).

### Notificaciones

Smooty es el servidor de notificaciones del escritorio, así que no puede haber otro corriendo: cerrá y sacá del arranque a mako, dunst, swaync o el que uses. Si hay otro, los avisos le llegan a ese.

## Instalación

Desde la raíz del repo, con tu usuario (no como root; pide `sudo` cuando hace falta):

```sh
./install.sh
```

| Opción | Qué hace |
|---|---|
| `--yes` | responde que sí a todo: instala sin preguntas y al final reinicia (desde una consola, arranca la pantalla de inicio) |
| `--dry-run` | muestra lo que haría, sin hacer nada |
| `--no-greeter` | no cambia la pantalla de inicio: greetd queda como está |

Qué hace, en orden:

1. **Revisa el equipo.** Corta si lo corrés como root, si no hay `pacman` o si no hay ningún compositor instalado.
2. **Instala lo que falta** con `pacman`:
   - `grim`, `wl-clipboard`, `cliphist`, `curl`, `wf-recorder`, `wlsunset`, `xdg-utils`, `networkmanager`, `pipewire`, `wireplumber`, `libpulse`, `glib2`, `diffutils`, `xdg-desktop-portal-gtk`, `libsecret`, `wtype`, `qt6-multimedia`, `pacman-contrib`, `fakeroot`, `power-profiles-daemon`, `ttf-jetbrains-mono`, `ttf-nunito` y `ttf-material-symbols-variable`. `power-profiles-daemon` no se pide si está `tlp` (chocan: avisa y el perfil de energía queda desactivado) ni si algo ya lo da (`tuned-ppd`);
   - `rust`, solo si no hay `cargo` (con `rustup` ya está);
   - `greetd` y `greetd-tuigreet`, salvo con `--no-greeter`;
   - `wlr-randr` y `wlopm`, solo si está Mango;
   - Quickshell de los repos o, si no está ahí, de AUR (hace falta `paru` o `yay`). Si ya hay `qs`, no lo toca;
   - `ttf-rubik-vf` de AUR. Si no se puede, sigue con un aviso;
   - pregunta por los opcionales: `matugen`, `noise-suppression-for-voice`, `cava`, `ddcutil`, `starship`, `ollama`, `gnome-keyring`, `whisper-cpp` y `ffmpeg`.
3. **Compila el núcleo** (`cargo build --release`). Si falla, no toca nada del sistema.
4. **Copia Smooty:**
   - `smooty-core` y `smooty-greeter` en `/usr/local/bin/`;
   - la shell (sin `tests/`) en `/usr/local/share/smooty/shell/`. Cada vez la reemplaza entera;
   - `~/.config/quickshell/smooty` pasa a ser un enlace a esa carpeta. Lo que hubiera antes se mueve a `~/.config/quickshell/smooty.bak-<fecha>`.
5. **Configura los compositores** con `smooty-core setup` (ver "Configuración del compositor"). Si un archivo tiene cambios tuyos, pregunta antes de reemplazarlo (con `--yes`, lo reemplaza con copia). El mismo `setup` deja Zen Browser listo para su primer arranque (ver "Zen Browser") y, si Nautilus llegó como dependencia, lo saca del lanzador (ver "Ajustes" → Apps).
   - **Zen Browser nativo:** con `sudo`, pone en su carpeta de instalación el cargador de los colores en vivo, y en `/etc/zen/policies/policies.json` las políticas (Bitwarden instalado, sin páginas de bienvenida), mezcladas con las que ya hubiera. Lo que reemplaza lo copia antes a `<archivo>.bak-<fecha>`. Lo prepara `smooty-core zen-system` en `$XDG_RUNTIME_DIR/smooty/zen/`. Si algo no se puede copiar, avisa y sigue. Sin Zen, nada.
6. **Prepara la pantalla de inicio** (ver "Pantalla de inicio"). Antes de tocar greetd revisa que estén `greetd` y `tuigreet`, y que la pantalla se pueda armar en cada compositor. Si algo falla, corta y greetd queda como estaba.
7. **Desactiva el gestor de inicio anterior** (SDDM, GDM, LightDM, ly o el que apunte `display-manager.service`), preguntando antes, y activa greetd. Si decís que no, greetd no se activa y seguís entrando con el de antes.
8. **Al final** muestra lo hecho, las copias y la receta para volver atrás. Después arranca la pantalla de inicio:
   - desde una sesión gráfica pregunta "¿Reiniciar ahora…? [S/n/c]": `S` reinicia, `c` cierra la sesión (la pantalla de inicio aparece 2 s después) y `n` la deja para el próximo arranque;
   - desde una consola o por SSH la arranca enseguida. Si hay una sesión gráfica abierta, pregunta antes, porque la cierra.

Para actualizar, `git pull` y volvé a correr `./install.sh`.

### Sin el instalador

```sh
# Núcleo
(cd core && cargo build --release)
install -Dm755 core/target/release/smooty-core ~/.local/bin/smooty-core

# Shell
mkdir -p ~/.config/quickshell
ln -s "$PWD/shell" ~/.config/quickshell/smooty

# La configuración de los compositores instalados
smooty-core setup
```

`~/.local/bin` tiene que estar en el `PATH` de la sesión. Si no, se puede indicar la ruta del núcleo en la variable `SMOOTY_CORE`. Así no hay pantalla de inicio de Smooty.

## Pantalla de inicio

La pantalla de inicio de sesión es **greetd** con **`smooty-greeter`** y una configuración aparte de **Quickshell** (`/usr/local/share/smooty/shell/greeter.qml`). Tiene el mismo estilo que el bloqueo.

Cómo funciona:

- greetd corre `/usr/local/bin/smooty-greeter` como el usuario `greeter` (en la `[default_session]` de `/etc/greetd/config.toml`).
- `smooty-greeter` abre un compositor mínimo (sin huecos, bordes, animaciones ni atajos) y adentro la pantalla de Quickshell. Usa el compositor de tu sesión predeterminada; si no está, el primero instalado de Hyprland, Niri, Sway y Mango. La configuración la arma `smooty-core greeter-config` en cada arranque. Hyprland 0.57 o más nuevo la recibe en Lua.
- Antes de abrirlo, el compositor revisa la configuración (`Hyprland --verify-config`, `niri validate`, `sway -C`, `mango -p`).
- Los usuarios salen de `/etc/passwd` (UID de 1000 a 59999, con un shell que no sea `nologin` ni `false`). La foto, de `/var/lib/AccountsService/icons/<usuario>`; si no hay, la inicial.
- Las sesiones salen de `/usr/share/wayland-sessions/`: primero los cuatro compositores, después las demás.
- Solo arranca una sesión si greetd dice que la contraseña es correcta. La contraseña no se guarda ni sale en ningún registro.
- Los colores, el fondo y el compositor los deja Smooty en `/var/lib/smooty/greeter/` (`greeter.json`, `wallpaper.jpg`, `host`). El último usuario y la última sesión quedan en `/var/cache/smooty-greeter/`. Sin `greeter.json`, usa el tema Jacarandá oscuro y un fondo liso.

Se ajusta en Ajustes → Energía y bloqueo → Pantalla de inicio: la sesión predeterminada, el mismo fondo y colores que la shell, recordar el último usuario, "Entrar sin contraseña" y una vista previa. "Entrar sin contraseña" edita la `[initial_session]` de `/etc/greetd/config.toml` con `sudo` y pide tu contraseña. Antes del primer cambio guarda una copia `config.toml.bak-<fecha>`.

### El respaldo: tuigreet

Nunca queda el equipo sin forma de entrar. `smooty-greeter` abre `tuigreet` (o `agreety`, si no está `tuigreet`) cuando:

- falta `qs`, `smooty-core`, el QML de la pantalla o un compositor;
- la configuración del compositor no se puede armar o no pasa su revisión;
- el compositor sale sin que la pantalla de Smooty se haya llegado a ver, cuando sea;
- el compositor sale antes de 10 s sin haber iniciado una sesión;
- la pantalla de Smooty no aparece en 20 s;
- la pantalla de Smooty se cierra sin iniciar una sesión dos veces seguidas (la cuenta queda en `/var/cache/smooty-greeter/fallos` y se borra con cada sesión iniciada).

### Cómo volver atrás

El instalador imprime la receta al final y la deja en `/var/lib/smooty/greeter/restore.txt`. Desde una consola (Ctrl + Alt + F2), entrá con tu usuario y mirala:

```sh
cat /var/lib/smooty/greeter/restore.txt
```

Dice algo así (con tus fechas y tu gestor anterior):

```sh
# La configuración de greetd de antes:
sudo cp '/etc/greetd/config.toml.bak-2026-12-23' '/etc/greetd/config.toml'
# Volver a sddm:
sudo systemctl disable greetd && sudo systemctl enable 'sddm' && systemctl reboot
```

Si antes no había otro gestor, alcanza con devolver la configuración de greetd:

```sh
sudo cp /etc/greetd/config.toml.bak-<fecha> /etc/greetd/config.toml && sudo systemctl restart greetd
```

La receta trae `restart greetd` solo si greetd quedó activado. Si antes entrabas desde la consola, sin ningún gestor (greetd no estaba activado), después de devolver la configuración apagalo en vez de arrancarlo: `sudo systemctl disable greetd` y reiniciá.

## Cómo correrla

Smooty arranca sola con la sesión: la línea va en el archivo que genera para el compositor. Para probarla a mano:

```sh
qs -c smooty
```

Si elegiste que Smooty no maneje la configuración del compositor, agregá vos la línea:

| Compositor | Línea |
|---|---|
| Hyprland (`hyprland.conf`) | `exec-once = qs -c smooty` |
| Hyprland (`hyprland.lua`) | `hl.on("hyprland.start", function() hl.exec_cmd("qs -c smooty") end)` |
| Niri | `spawn-at-startup "qs" "-c" "smooty"` |
| Sway | `exec qs -c smooty` |
| Mango | `exec_once=qs -c smooty` |

## Configuración del compositor

Smooty escribe el archivo principal del compositor: una base con los mismos valores que el de fábrica (huecos, bordes, animaciones, diseño de ventanas, mover y redimensionar con Super y el mouse), más el arranque de Smooty, los monitores, el teclado, los atajos, los bordes y el desenfoque. Lo vuelve a escribir cada vez que cambiás algo de eso en Ajustes, y después le pide al compositor que lo recargue.

| Compositor | Archivo | Archivo personal | Cómo se incluye |
|---|---|---|---|
| Hyprland 0.57 o más nuevo | `~/.config/hypr/hyprland.lua` | `~/.config/hypr/personal.lua` | `require(…)` |
| Hyprland anterior a 0.57 | `~/.config/hypr/hyprland.conf` | `~/.config/hypr/personal.conf` | `source = …` |
| Niri 25.11 o más nuevo | `~/.config/niri/config.kdl` | `~/.config/niri/personal.kdl` | `include "personal.kdl"` |
| Niri anterior a 25.11 | `~/.config/niri/config.kdl` | `~/.config/smooty/personal/niri` | se copia al final |
| Sway | `~/.config/sway/config` | `~/.config/sway/personal.conf` | `include …` |
| Mango | `~/.config/mango/config.conf` | `~/.config/mango/personal.conf` | `source=…` |

- **El formato de Hyprland sale de su versión**: la del que corre o, si no contesta, la del instalado. Si no se puede leer, Lua.
- **La primera línea** es un comentario: "Generado por Smooty. No lo edites…". Así Smooty sabe que el archivo es suyo.
- **Lo tuyo va en el archivo personal.** Smooty lo crea una sola vez (solo con un comentario) y nunca más lo toca. Se incluye al final del archivo principal.
- **Niri sin `include`** (o si no se sabe su versión): el contenido de `~/.config/smooty/personal/niri` se pega al final. Antes de escribir, Smooty lo revisa con `niri validate`; si Niri lo rechazaría, no escribe y avisa.
- **Nunca se pierde nada.** Antes de reemplazar un archivo que no es de Smooty, lo copia a `<nombre>.bak-<AAAA-MM-DD>` (si ya existe, `-2`, `-3`…). Escribe con un temporal y `rename`: un corte a mitad deja el archivo viejo.

### Si ya estaba modificado

Smooty escribe solo si el archivo no existe, es suyo o es el de fábrica del paquete (igual, sin contar los espacios al final de las líneas):

| Compositor | Archivo de fábrica |
|---|---|
| Hyprland | `/usr/share/hypr/hyprland.conf` (en Lua, `/usr/share/hypr/hyprland.lua`, o el que Hyprland crea solo) |
| Niri | `/usr/share/doc/niri/default-config.kdl` |
| Sway | `/etc/sway/config` |
| Mango | `/etc/mango/config.conf` |

Si tiene cambios tuyos, no lo toca y pregunta. La shell avisa una vez por sesión ("Smooty quiere manejar la configuración de <Compositor>") y Ajustes → Atajos muestra la tarjeta con "Reemplazar" y "Ahora no". "Reemplazar" guarda la copia fechada y escribe. Pasá lo tuyo de la copia al archivo personal.

Un Hyprland anterior a 0.57 con un `hyprland.lua` no se toca: Smooty avisa que hay que actualizar Hyprland.

**Si pasás de Hyprland 0.56 a 0.57:** 0.57 ya no lee `hyprland.conf`. Si no encuentra `hyprland.lua`, crea uno de ejemplo y arranca **sin Smooty**, así que abrir Ajustes después no alcanza: hay que correr `smooty-core setup` para que escriba `hyprland.lua` antes de volver a entrar. Dos formas:

- justo después de actualizar, sin cerrar la sesión: `env -u HYPRLAND_INSTANCE_SIGNATURE smooty-core setup` (sin el `env -u`, le pregunta la versión al Hyprland 0.56 que sigue corriendo y escribe otra vez `hyprland.conf`);
- desde otra consola (Ctrl + Alt + F2), entrando con tu usuario: `smooty-core setup`. También sirve si ya entraste a 0.57 sin Smooty; después cerrá esa sesión y volvé a entrar.

El `hyprland.lua` de ejemplo que creó Hyprland se reconoce como de fábrica y se reemplaza sin preguntar. Lo que tenías en `personal.conf` no se traduce solo: pasalo a mano a `personal.lua`.

### La clave `generar`

En `~/.config/smooty/config.json`:

| Valor | Qué hace |
|---|---|
| `""` (de fábrica) | escribe si el archivo no existe, es de Smooty o es el de fábrica; si no, pregunta |
| `"si"` | lo mismo; queda así después de aceptar |
| `"no"` | nunca escribe. Pantalla aplica los cambios en vivo, pero no los guarda, y Atajos dice "Smooty no maneja la configuración de <Compositor>." con "Dejar que la maneje" |

`smooty-core setup` también respeta `"no"`.

### Revisar lo que escribiría

```sh
smooty-core config <compositor> < ajustes.json
```

Imprime el archivo sin escribirlo (`<compositor>` es `hyprland`, `niri`, `sway` o `mango`). Los atajos que no se pudieron armar van a la salida de errores. Sin nada en la entrada (`printf '{}' | smooty-core config niri`) usa los ajustes de fábrica. `ajustes.json` es lo que manda la shell:

```json
{
  "binds": { "ctl": "Super + D" },
  "apps": { "terminal": "kitty", "browser": "firefox", "files": "folio" },
  "outputs": { "DP-1": { "width": 2560, "height": 1440, "hz": 144, "scale": 1.25, "transform": 0, "vrr": "juego" } },
  "keyboard": "latam,us",
  "blur": true,
  "borders": { "active": "#aabbcc", "inactive": "#112233", "text": "#ffffff" }
}
```

### Teclado, bordes y desenfoque

- **Teclado:** Ajustes → Atajos → "Distribución", como en XKB (`latam`, `us,es`). Vacía, la `X11 Layout` de `localectl status` o, si no hay, `us`. Con dos o más, Alt + Mayús cambia. La isla del idioma muestra la actual y, con un clic, pasa a la siguiente (se esconde si el compositor no la informa).
- **Bordes de ventanas** (Ajustes → Apps → "Usar los colores de la shell en"): el activo con el color principal, el inactivo con un tono de la superficie y el texto con el color de encima. Siguen a la paleta.
- **Desenfoque:** la superficie de la barra ocupa toda la pantalla, así que se le pide al compositor que no desenfoque lo casi transparente (`ignore_alpha 0.2`). En Hyprland 0.53 o más nuevo, `layerrule = blur on, ignore_alpha 0.2, match:namespace smooty-barra` (antes, las dos reglas viejas; en Lua, `hl.layer_rule`). En Mango, `blur=1`, `blur_layer=1` y `layer_rule=no_blur:0,layer_name:smooty-barra`. En Sway y Niri el ajuste aparece desactivado: Sway no desenfoca, y Smooty todavía no usa el desenfoque de capas de Niri (existe desde la 26.04).

### La terminal flotante

En los cuatro compositores, la terminal elegida en Ajustes → Apps se abre flotando, en el medio de la pantalla y de 900 × 560. Con Super + Mayús + Espacio pasa a ocupar su lugar entre las demás ventanas. La regla sale del `app-id` de esa terminal, así que vale para todas sus ventanas, también las de las apps de terminal que abre el lanzador. Para que no flote, poné tu propia regla en el archivo personal, que va después y gana. En Hyprland, por ejemplo:

```lua
hl.window_rule({ match = { class = "^kitty$" }, float = false })
```

### Notas de cada compositor

- **Sway:** la base incluye `/etc/sway/config.d/*`, como el archivo de fábrica. Fedora usa `/usr/share/sway/config.d`: poné `include /usr/share/sway/config.d/*` en tu archivo personal.
- **Mango:** la base no trae los `gesturebind` ni los `axisbind` del archivo de fábrica. Si los usás, van en tu archivo personal.
- **Niri:** `include` existe desde la 25.11. Antes, todo va en un solo archivo y lo tuyo vive en `~/.config/smooty/personal/niri`.
- **Niri y Alt + Tab:** desde la 25.11 Niri trae su propio selector de ventanas (Alt + Tab, Mod + Tab, Alt + `…). Smooty lo apaga (`recent-windows { off }`) porque Alt + Tab es el suyo; en las versiones anteriores no existe y no se escribe.
- **Niri sin barras de título:** la base trae `prefer-no-csd`, así las ventanas que lo admiten no dibujan su barra (cerrar, minimizar…). Si tu archivo personal ya lo tiene y Niri es anterior a la 25.11, va solo una vez. Las apps GTK4/libadwaita igual dibujan su barra: ver "Temas para otras apps".
- **Otro programa de fondo** (swaybg, hyprpaper…): Smooty pinta su propio fondo. Si ve otro corriendo, avisa; sacalo del arranque en tu archivo personal.

## Atajos

Smooty los escribe en el archivo del compositor. Se cambian en Ajustes → Atajos: tocá la fila y presioná la combinación nueva. Los de fábrica:

| Atajo | Qué hace | Llamada (`qs -c smooty ipc call …`) |
|---|---|---|
| Super + Espacio | lanzador y calculadora | `panel toggle run` |
| Super + Enter | abrir la terminal | — |
| Super + Mayús + B | abrir el navegador | — |
| Super + Mayús + F | abrir el gestor de archivos | — |
| Super + Mayús + W | selector de fondos | `panel toggle fondos` |
| Super + Mayús + S | capturar un área | `shot area` |
| Mayús + Impr | capturar el monitor con el foco | `shot screen` |
| Super + Impr | empezar o parar la grabación | `rec toggle` |
| Super + L | bloquear | `lock lock` |
| Super + Esc | panel de energía (Apagar) | `panel toggle pow` |
| Super + D | Centro de control | `panel toggle ctl` |
| Super + V | portapapeles | `panel toggle clip` |
| Super + N | Notificaciones | `panel toggle notes` |
| Super + A | asistente de IA en la isla | `panel toggle ai` |
| Super + H | dictado: empieza a escuchar y otra vez termina | `dictate toggle` |
| Super + coma | abrir o cerrar Ajustes | `settings toggle` |
| Super + punto | selector de emojis | `emojis toggle` |
| Super + / (y Super + F1) | chuleta de atajos | `atajos toggle` |
| Super + G | modo juego | `juego toggle` |
| Alt + Tab | cambiar de ventana | `alttab next` |
| Alt + Mayús + Tab | cambiar de ventana, hacia atrás | `alttab prev` |
| Super + Q | cerrar la ventana | — |
| Super + F | pantalla completa | — |
| Super + Mayús + Espacio | ventana flotante | — |
| Super + flechas | mover el foco | — |
| Super + Mayús + flechas | mover la ventana | — |
| Super + 1…9 | ir a un espacio | — |
| Super + Mayús + 1…9 | llevar la ventana a un espacio | — |
| Super + Mayús + E | salir de la sesión | — |

- La terminal, el navegador y el gestor de archivos son los de Ajustes → Apps. Si no hay ninguno elegido ni instalado, esa fila no se escribe.
- Las filas de foco, ventana y espacios cambian solo los modificadores.
- Un atajo necesita Super, Ctrl o Alt (salvo F1 a F12 e Impr). Las teclas del teclado numérico no se usan.
- Al capturar en Ajustes, los números se toman por la tecla física (Mayús + número anda en cualquier distribución) y las letras, por la distribución activa. El archivo generado ata el nombre de la tecla (`1`, `2`…): en distribuciones sin los números en el nivel de base (AZERTY, por ejemplo), los atajos de los espacios pueden no andar.
- Si dos filas usan la misma combinación, gana la primera de la tabla: la otra no se escribe y Atajos lo avisa. Las filas nuevas (Alt + Tab, emojis, chuleta y modo juego) pierden siempre contra las de antes: si ya usabas Super + G para otra cosa, queda la tuya.
- La chuleta también abre con Super + F1, que no se cambia: en las distribuciones latinas la `/` va con Mayús (Super + Mayús + 7), y el compositor no la ve como Super + /. Nunca le gana a una fila: si le ponés Super + F1 a otra, queda esa (sin aviso) y la chuleta sigue con Super + /.
- Alt + Tab abre el selector de ventanas. Mientras está abierto, la shell toma el teclado para saber cuándo se suelta Alt, pero el compositor igual ataja Alt + Tab: cada vez llama a `alttab next`, que pasa a la siguiente; con Mayús, `alttab prev`. Las dos siguen a la combinación de la fila (con Super + Tab, volver es Super + Mayús + Tab) y, como Super + F1, nunca le ganan a otra fila.
- Soltar Alt: si se suelta antes de que la shell tome el teclado (un Alt + Tab muy rápido), solo el compositor lo ve. En Hyprland, Smooty escribe además `bindrni = , Alt_L, exec, … alttab release` (y lo mismo con `Alt_R`, y con cada modificador si la combinación tiene más de uno): al soltar, sin quitarle la tecla a las apps (`n`) y aunque siga apretado otro modificador, como Mayús (`i`). Se llama en cada Alt que se suelta: con el selector cerrado solo vale para un `alttab next` que llegue hasta 300 ms después, salvo que la shell acabe de ir a una ventana con Alt + Tab (es el aviso de ese, y el siguiente abre como siempre). En Sway y Mango no se puede: descartan el atajo al soltar si en el medio se tocó otra tecla (Tab); Niri no tiene atajos al soltar.
- **Capturar una combinación que el compositor ya usa:** en Hyprland y Sway, mientras se captura, el compositor pasa a un modo vacío (`smooty-captura`) que sale solo con Esc, a los 15 s o al cerrarse la shell. En Niri y Mango no hay: primero cambiá la otra.

Llamadas por IPC:

- `panel toggle <nombre>` abre el panel en el monitor con el foco, o lo cierra. Los nombres: `run` (o `lanzador`), `clip` (o `portapapeles`), `pow` (o `energia`), `ai` (o `asistente` o `ia`), `ctl`, `notes`, `dash`, `clima`, `fondos`, `music`, `osd`, `toast`, `keys` (o `chuleta` o `atajos`: la chuleta de atajos) y `alt` (o `ventanas`: Alt + Tab sin esperar que se suelte Alt). `panel close` cierra el que esté abierto.
- `alttab next` es Alt + Tab: abre el selector de ventanas o, si ya está abierto, pasa a la siguiente; `alttab prev` (Alt + Mayús + Tab), a la anterior. Al soltar Alt va a la elegida. `alttab release` es soltar Alt avisado por el compositor (en Hyprland, un `bindrni` de Alt), por si Alt se suelta antes de que la shell tome el teclado.
- `settings toggle` abre Ajustes en el monitor con el foco, o la cierra.
- `emojis toggle`, `atajos toggle` y `juego toggle` abren o cierran el selector de emojis y la chuleta, y prenden o apagan el modo juego.
- `dictate toggle` empieza a escuchar, o termina y escribe lo dictado. `dictate start` y `dictate stop` sirven para mantener apretada la tecla en un compositor que avisa al soltar (en Hyprland, un `bindr` para `stop`).
- `settings open <sección>` abre Ajustes en esa sección: `pantalla`, `sonido`, `barra`, `modulos`, `apariencia`, `movimiento`, `ventanas`, `red`, `bluetooth`, `avisos`, `atajos`, `mouse`, `energia`, `ia`, `apps`, `terminal`, `sistema`, o `fondo` (la parte del fondo de Apariencia).

## Ajustes

Se abre con Super + coma, con el botón de Ajustes de la barra o con el botón `tune` del Centro de control. Tiene 17 secciones y una búsqueda. Lo que se cambia se guarda en `~/.config/smooty/config.json`. Ese archivo también se puede editar a mano: un valor que no corresponde vuelve al de fábrica, y un número fuera de rango se lleva al borde. "Restablecer" (en Sistema) apaga el modo juego (devuelve lo que había cambiado) y vuelve a fábrica solo la apariencia, la barra, el movimiento, Alt + Tab, los emojis (escribir o copiar y el tono de piel) y las opciones del modo juego (prenderse solo y esconder la barra; tu lista de juegos queda).

Algunas cosas que conviene saber:

- **Pantalla:** los cambios se aplican en vivo (Hyprland 0.57 o más nuevo `eval hl.monitor(…)`, y antes `keyword monitor`; Niri la acción `Output`; Sway `output`; Mango `wlr-randr`). Si no tocás "Conservar" en 15 s, vuelve sola a lo de antes, también si se cierra la shell. Se guarda en el archivo del compositor solo lo que se conservó. "Frecuencia variable" → "Pantalla completa" se guarda tal como la elegiste y se recuerda al volver a entrar (aunque el compositor la dé apagada mientras no haya nada en pantalla completa); vale en Hyprland y Niri, y en Sway y Mango equivale a "Siempre".
- **Luz cálida "Del atardecer al amanecer":** calcula la salida y la puesta del sol con la ciudad del clima (Sistema). Sin ciudad, queda desactivada.
- **Sonido → Reducción de ruido:** un `pipewire` propio (`$XDG_RUNTIME_DIR/smooty/ruido.conf`) con el filtro de `noise-suppression-for-voice`. Crea la entrada "Micrófono sin ruido" y la pone como predeterminada.
- **Red:** si falla la conexión a un Wi-Fi, el error se ve en su fila. Una red con usuario y contraseña (802.1X, la de muchas oficinas) no se conecta desde Smooty: hay que hacerlo desde la configuración de la red.
- **Errores del núcleo:** cada sección muestra el último error de lo suyo, aunque haya llegado con la sección cerrada: Atajos (la captura de teclas y el cambio de teclado), Pantalla, Apariencia (la carpeta de fondos y los colores), Sonido (la reducción de ruido) y Energía (logind y la pantalla de inicio). Se va con "Cerrar" o cuando se vuelve a pedir lo mismo.
- **Barra superior → Notch:** en Forma → Estilo, "Notch" pega la barra al borde de la pantalla como el de un celular: lo del centro va en una forma que sale del borde, con las esquinas curvadas hacia afuera, y los paneles cuelgan de ella.
  - "A los costados" deja lo de cada lado en una pestaña por esquina (de fábrica) o suelto sobre el fondo, con un velo suave atrás para que se lea.
  - "Color del notch" es negro (con los colores del modo oscuro, también con la shell en claro) o el del tema.
  - Las curvas usan el radio de las ventanas de Hyprland. Los otros compositores no lo dicen: ahí sale de "Redondez".
  - "Cámara y parlante" es un dibujo, sin función.
  - En `config.json`: `barra` (`islas`, `continua` o `notch`), `costados` (`pestanas` o `sueltos`), `ncolor` (`negro` o `tema`), `nancho` (de 160 a 420) y `lente` (`si` o `no`).
- **Barra superior → islas compartidas:** con la barra en "Islas", módulos vecinos de una misma zona pueden compartir una isla: un solo fondo, cada módulo con su estilo y, con "Divisor en las islas compartidas" (en Forma, prendido de fábrica), una línea finita entre ellos. Se agrupan soltando un módulo encima de otro (mientras se arrastra, el de destino se resalta), o con "Unir al anterior / siguiente" en la fila "Isla compartida" de sus opciones; se separan con el botón `link_off` de cada divisor entre módulos agrupados, o con "Separar del anterior / siguiente". Soltar un módulo entre otros dos lo reordena y lo saca de su grupo, salvo que esos dos compartan isla: entonces entra con ellos. En `config.json` son `grupos` (listas de claves de módulos, de fábrica ninguna) y `divisor` (`si` o `no`). Los grupos se rehacen desde el orden de las zonas: un módulo que se mueve a otro lugar, se esconde o se quita sale de su grupo, y un grupo de uno desaparece. Si falta lugar, la isla cubre solo los módulos que quedan a la vista. Con la barra "Continua" o "Notch" se ve como siempre, y los grupos vuelven al pasar a "Islas".
- **Bluetooth:** vincula antes de conectar. Los aparatos que piden un PIN pueden no vincularse (ver "Qué falta").
- **Apariencia:**
  - el selector de fondos (Super + Mayús + W, o "Abrir") muestra los incluidos y los de tu carpeta. Las flechas o la rueda los recorren y toda la shell toma sus colores para que veas cómo queda; Enter (o tocar el elegido) lo pone y Esc deja todo como estaba. Se filtra por origen o por color, se ve también en cuadrícula, elige uno al azar y suma imágenes. Con un tema fijo, los colores no cambian al recorrerlos;
  - la carpeta de fondos es `Wallpapers` dentro de tu carpeta de imágenes (`XDG_PICTURES_DIR`, o `~/Pictures`), y se cambia con "Cambiar";
  - para sumar un fondo, arrastrá la imagen sobre las miniaturas o usá el "+". Smooty la **copia** a la carpeta (si ya hay otra con el mismo nombre, como `nombre-2`) y la elige;
  - **fondos de la web:** en el selector de fondos (Super + Mayús + W), la opción "Web", y en Fondo, la pestaña "Web" (o "Fondos de la web" en la búsqueda de Ajustes), buscan en Wallhaven (por ahora es la única fuente), solo fondos aptos para todo público; las dos comparten la búsqueda y las bajadas. En el selector, las flechas marcan un resultado y Enter lo pone; los resultados tienen un alto fijo y se desplazan adentro, así el panel no crece. Al llegar cerca del final (con la rueda o con las flechas) se piden más solos, con esqueletos al final mientras llegan; si esa página falla, al final queda "Reintentar", y si tres páginas seguidas no suman nada deja de pedir solo y ofrece "Seguir buscando". Busca 350 ms después de dejar de escribir o con Enter; sin texto muestra los populares. Se elige la resolución mínima: 4K (3840 × 2160), 1440p (2560 × 1440) o 1080p (1920 × 1080); de fábrica, la de tu monitor redondeada para abajo. Lo escrito y la resolución quedan mientras dure la sesión. Si la búsqueda falla, avisa con "Reintentar". Nada se baja hasta tocar un resultado: se baja con `curl` a la carpeta de fondos como `wallhaven-<id>.<ext>`, se pone de fondo (si es el último que tocaste, aunque hayas cerrado Ajustes) y aparece en "Mis fondos" con "Nuevo" (hasta cerrar la shell). Uno que ya está en la carpeta tiene una tilde y se pone sin bajarlo de nuevo; uno que no se pudo bajar lo dice sobre su miniatura, y tocarlo lo vuelve a pedir. Las miniaturas se cargan de la web solo mientras se ve la pestaña;
  - **favoritos de la web:** el corazón de arriba a la izquierda de cada resultado lo guarda en tus favoritos sin bajarlo (la tilde de "ya está en la carpeta" va abajo a la derecha); tocarlo de nuevo lo saca. El chip "Favoritos", junto a la resolución, dice cuántos hay y muestra solo esos, de cualquier búsqueda: lo escrito los filtra (por nombre, por lo que se buscó o por su id) en vez de buscar, y se bajan y se ponen tocándolos, como cualquier resultado. Quedan guardados en `config.json` como `favoritos` (hasta 200, con el id, la miniatura, la dirección completa, la resolución y la extensión);
  - **rotación automática:** en Fondo → Mis fondos, el grupo "Rotación automática" (o "Rotación de fondos" en la búsqueda de Ajustes) cambia el fondo solo: cada 15 min, 30 min, 1 h, 3 h o una vez por día (24 h desde el último cambio); al azar (no repite ninguno hasta mostrarlos todos, y nunca el que está puesto) o en orden. Recorre Mis fondos como se ven: primero los incluidos en Smooty y después los de tu carpeta de fondos (también los bajados de la web, que se suman solos). "Siguiente" cambia ya. El botón "Rotación" del encabezado de Fondo (también en la pestaña Web) y el del selector de fondos la prenden o la apagan. Cada cambio crece desde el centro de cada monitor y los colores siguen al fondo nuevo. Con la sesión bloqueada no cambia: si tocaba, la pantalla de bloqueo lo dice y cambia al desbloquear. Tampoco cambia con el selector de fondos abierto ni mientras baja un fondo de la web que tocaste (ese gana). Elegir un fondo a mano, tocar "Siguiente" o cambiar "Cada" empieza la cuenta de nuevo. Con un fondo por escritorio, cambia solo el del espacio en el que estás. En `config.json`: `rotar` (`si` o `no`, de fábrica `no`), `cada` (`15`, `30`, `60`, `180` o `dia`), `orden` (`azar` u `orden`) y `rotado`, la hora del último cambio (así al arrancar no cambia de golpe ni pierde la cuenta; si ya pasó el plazo, cambia una vez). "Restablecer" la apaga;
  - **un fondo distinto por escritorio:** en Fondo → Mis fondos, "Un fondo distinto por escritorio" (apagado de fábrica). Al prenderlo, cada espacio de la barra que no tenía uno recibe uno de Mis fondos, siguiendo desde el de ahora. Arriba de las miniaturas aparecen los espacios, cada uno con su fondo en un círculo: se elige uno y el fondo que se toca es para él (si es el espacio en el que estás, se pone enseguida); cada miniatura dice con números a qué espacios va. Al pasar de espacio, el fondo nuevo crece desde su botón en la barra (sin la isla de espacios, desde el borde de la barra) y los colores siguen al fondo del espacio en el que estás; cada monitor muestra el de su espacio activo. Un fondo elegido desde el selector o desde la Web, o puesto por la rotación, va al espacio actual. En `config.json`: `porEspacio` (`si` o `no`) y `fondosEspacio`, el número de cada espacio con su fondo (el nombre de uno incluido, como `salar`, o la ruta de una imagen). Apagarlo conserva lo de cada espacio para la próxima vez;
  - **fondos animados:** la carpeta de fondos acepta videos cortos y GIF (`mp4`, `webm`, `mkv`, `gif`); en Mis fondos y en el selector llevan el ícono de reproducir sobre su primer cuadro (lo saca el núcleo con `ffmpeg`, en `~/.cache/smooty/thumbs/`; sin `ffmpeg`, un ícono). Puesto de fondo, se mueve en bucle y sin sonido: entra con el círculo como su primer cuadro y después se mueve. Los videos se reproducen con QtMultimedia (`qt6-multimedia`), sin salida de audio (no aparecen en Sonido), y QtMultimedia se carga de a poco al arrancar, sin trabar la shell: sin él la shell anda igual, los videos quedan quietos en su primer cuadro y Apariencia lo avisa (si tampoco hay `ffmpeg`, avisa que no se pueden mostrar); los GIF no lo necesitan. Cada monitor que muestra un video lo decodifica por su cuenta (un video en tres monitores son tres reproductores). Con la sesión bloqueada se pausan; si un video no se puede reproducir, la línea de estado lo dice. El grupo "Fondos animados" → "Pausar los fondos animados": "Con ventanas en pantalla completa" (de fábrica; una ventana en pantalla completa en el espacio activo de ese monitor), "Siempre que haya una ventana" (cualquier ventana en ese espacio) o "Nunca"; con Movimiento reducido quedan en el primer cuadro. Abajo, una línea dice si el de ahora se mueve, está en pausa (y por qué) o es una imagen fija. Los colores salen del primer cuadro. Entran en la rotación y en los fondos por escritorio. En `config.json`: `pausaAnimados` (`completa`, `ventana` o `nunca`); "Restablecer" vuelve a `completa`;
  - con el motor "Matugen", los colores los calcula `matugen` y se esconde "Color principal". Si `matugen` falla, avisa "matugen: <motivo>" y vuelve a los colores de Smooty.
- **Mouse:** el cursor. De fábrica no se toca el que ya tengas.
  - "Smooty" es Bibata Modern con los colores del tema (oscuro, claro o acento), con o sin sombra. La primera vez baja sus dibujos de GitHub con `curl`, en una versión fija que se verifica, a `~/.cache/smooty/`. El tema queda en `~/.local/share/icons/Smooty-…` y se vuelve a dibujar cuando cambian los colores.
  - "Otro instalado" usa un tema de cursor de tu carpeta de íconos o del sistema.
  - Se pone en el compositor (en Hyprland, con `hyprctl setcursor`) y en GTK (`gsettings`). Las apps abiertas pueden seguir con el de antes hasta reabrirlas.
- **Energía y bloqueo:** bloquear, apagar la pantalla y suspender por inactividad, salvo con "Sin suspender" prendido. Antes de suspender siempre se bloquea (por inactividad, suspende recién cuando el compositor confirma que el bloqueo cubre todas las pantallas, o a los 300 ms), y `loginctl lock-session` también bloquea.
- **Apps:** las apps predeterminadas. La terminal se guarda solo en Smooty (no hay un estándar) y la usan el atajo, el lanzador y las apps de terminal. El navegador, los archivos y el editor se cambian también en el sistema (`xdg-mime`, `xdg-settings`).
  - **Nautilus** llega como dependencia de `xdg-desktop-portal-gnome` (el portal que usa Niri) y no se puede desinstalar sin romperlo: si lo trajo una dependencia y está Folio, `smooty-core setup` lo saca del lanzador (una copia de su entrada con `NoDisplay=true` en `~/.local/share/applications/`) y deja Folio para abrir carpetas, si no había otra app elegida. Si instalaste Nautilus vos, queda.

### Inteligencia artificial

Ajustes → Inteligencia artificial (en Sistema, antes de Apps). Smooty usa dos motores: **Local**, con [Ollama](https://ollama.com) en tu equipo (`http://127.0.0.1:11434`), y **Nube**, con el proveedor que elijas (Anthropic, OpenAI, Google Gemini u OpenRouter) y su clave de API. Lo que sale de la PC lo hace el núcleo; la shell solo dibuja y decide.

- **Motor:** Local, Nube o Automático (de fábrica). Automático manda lo rápido y lo privado al local y lo pesado (textos largos, explicaciones, crear fondos) a la nube, y si ese no está, contesta el otro (salvo lo privado). Local o Nube elegidos a mano son el único motor: si no está, no contesta el otro. Sin motor, cada función dice "Sin motor" y por qué. "Así queda repartido" muestra qué motor contesta cada cosa con lo que hay ahora.
- **Local:** si falta Ollama, "Instalar" muestra los comandos para pegar en una terminal (`sudo pacman -S ollama`, `sudo systemctl enable --now ollama` y `ollama pull <modelo>`) con "Copiar" y "Ya lo instalé". El modelo es uno de los sugeridos (Llama 3.2 3B, Gemma 3 4B o Qwen 2.5 7B, con lo que ocupan) o uno que ya bajaste. "Probar" hace una pregunta corta y dice cuánto tardó. "Whisper (dictado)": `base` o `small`.
- **Nube:** el proveedor, la clave y el modelo. La clave va al llavero del sistema (`secret-tool`): no se guarda en `config.json`, el campo se vacía al tocar "Guardar" y después solo se ve cómo termina (`•••• abcd`). "Borrar" la saca del llavero.
- **Nunca mandar a la nube:** capturas, portapapeles y avisos (prendidos de fábrica) van siempre al motor local, aunque no haya. El dictado es siempre local.
- **Funciones:** un interruptor por función: el asistente, el lanzador que entiende frases, preguntar sobre la pantalla, el portapapeles, el dictado, el resumen de avisos, los fondos generados, la paleta por descripción y la ayuda en la terminal.
- Cada respuesta lleva la etiqueta del motor que la dio: Local, Nube o Sin motor.
- En `config.json` es `ia`: `motor` (`auto`, `local` o `nube`), `modeloLocal`, `proveedor` (`anthropic`, `openai`, `gemini` u `openrouter`), `modeloNube` (vacío, de fábrica: el modelo de fábrica del núcleo para ese proveedor; en OpenRouter, ids como `anthropic/claude-sonnet-5.6` u `openrouter/auto`), `privCaptura`, `privClip` y `privAvisos` (`1` o `0`), `whisper` (`base` o `small`) y `funciones` (cada una `1` o `0`).

**El asistente en la isla.** Super + A, o el módulo ✦ de la barra (se suma una vez a la derecha de una barra ya guardada; se saca en Barra superior como cualquiera), transforma la isla en un chat con sugerencias. La conversación queda en memoria mientras dure la sesión: cerrar el panel no la borra y "Conversación nueva" la empieza de cero (y corta la respuesta que estaba llegando). Las respuestas aparecen de a poco, con la etiqueta del motor; mientras llegan, "Parar" deja de esperarlas. Si no hay motor, dice el motivo que da el núcleo y ofrece "Abrir ajustes"; si la respuesta se corta, queda lo que llegó con el error abajo.

- Las órdenes comunes en castellano las entiende la shell sin modelo: "poné el modo claro/oscuro", "bajá el brillo al 40" (o "un 10", para bajarlo 10), "subí el volumen", "activá no molestar", "prendé la luz cálida", "cambiá el fondo" (el siguiente de Mis fondos), "fondos con montañas" (abre Fondos → Web con esa búsqueda), "abrí Zen en el escritorio 2" (la app instalada; navegador, terminal, archivos y editor son los de Ajustes → Apps), "apagá en 30 minutos", "cancelá el apagado" y "armame el escritorio para programar" (editor, terminal y navegador en el primer espacio libre).
- Las preguntas ("¿cómo bajo el brillo?", "explicame…") y lo demás van al modelo, que contesta texto o una de esas acciones en JSON (`{"accion":"modo","valor":"claro"}`, sola o dentro del texto; el esquema está en `shell/core/ia.js`). La shell revisa la acción y nunca corre un comando libre: lo que no es de la lista se contesta con "Eso no lo sé hacer".
- Cada acción muestra "Hecho: …" con "Deshacer" cuando se puede (el modo, el brillo, el volumen, no molestar, la luz cálida, el fondo y el apagado; abrir apps no se deshace). Apagar y armar el escritorio piden confirmación antes.
- El apagado se programa con `shutdown -h +<minutos>` (logind) y se cancela con `shutdown -c`. Queda programado solo si `shutdown` termina bien; si falla, el asistente (o un aviso) dice por qué. El panel Apagar dice a qué hora se apaga y tiene "Cancelar"; al arrancar, la shell lee el apagado que ya tenga logind (`busctl get-property … ScheduledShutdown`).
- En el lanzador (con el asistente prendido), una orden que se entiende aparece arriba (las que piden confirmación se confirman ahí mismo, con Esc para cancelar, y después el asistente muestra "Hecho") y cualquier otra frase de dos palabras o más ofrece "Preguntar a la IA: «…»", que abre el asistente.

**Las demás funciones.** Lo privado va con su tipo de pedido (`clip`, `avisos`, `captura`) y el núcleo lo deja en el motor local mientras su casilla de "Nunca mandar a la nube" esté prendida, aunque no haya Ollama: en ese caso dice que falta el motor local.

- **Preguntar sobre la pantalla:** después de capturar un área (Super + Mayús + S) aparece una tarjeta con la captura y "Preguntar a la IA" (se va sola a los 10 segundos). Abre el asistente con la captura adjunta y pregunta qué se ve; lo que sigue de esa charla también va como captura. Hace falta un modelo que vea imágenes.
- **Portapapeles:** cada texto tiene un ✦ con Traducir, Resumir, Corregir y Más formal. El resultado queda copiado (`wl-copy`) y se ve debajo de la entrada con el motor que lo hizo.
- **Resumen de avisos:** con tres avisos o más, una tarjeta "Resumen" arriba en el panel de notificaciones. Se pide al abrirlo y cuando cambian los avisos; con los mismos avisos queda el de antes, y el botón ↻ lo vuelve a pedir.
- **Dictado:** Super + H empieza a escuchar y otra vez termina (no todos los compositores avisan al soltar una tecla: Niri no). Si usás Super + H para mover el foco a la izquierda, como en vim, cambiá uno de los dos en Ajustes → Atajos. Un OSD debajo de la barra muestra la onda del micrófono. El núcleo graba con `pw-record` y pasa a texto con `whisper-cli` (whisper.cpp), siempre en el equipo; lo dictado se escribe donde está el foco con `wtype`. Sin `wtype`, queda copiado. El modelo de whisper.cpp va en `~/.local/share/smooty/whisper/ggml-<modelo>.bin`; si falta, el OSD dice cómo bajarlo.
- **Fondos generados:** Apariencia → Fondo → pestaña "Crear": una descripción, la resolución y "Generar" dan cuatro opciones, que el núcleo guarda en la carpeta de fondos (`ia-<fecha>-<n>.png`); tocar una la pone de fondo. Solo en la nube, con OpenAI o Google Gemini; si no, la pestaña dice qué falta.
- **Paleta por descripción:** Apariencia → Color → "Describí tus colores". El modelo devuelve tono y croma, y la paleta se aplica al instante como un tema fijo más (en `config.json`, `tema: "ia"` e `iaPal: [nombre, tono, croma]`), con "Deshacer".
- **Ayuda en la terminal:** con el prompt de Smooty prendido (Ajustes → Terminal; si no, la fila de la función en Ajustes → Inteligencia artificial lo avisa), en bash, zsh o fish, `? <lo que querés hacer>` le pide un comando a `smooty-core ai cmd` para la shell que corre, lo muestra y pregunta "¿Ejecutar? [s/N]". Solo lo corre con un sí; con cualquier otra cosa, o si no hay motor, no corre nada. Conviene escribir la pregunta entre comillas, `? "buscá los archivos de más de 1 GB"`: bash y zsh expanden `$( )`, los comodines y los apóstrofos antes de que llegue la pregunta. En fish 3.6 o más nuevo, `?` ya se escribe con las comillas puestas.

### Idiomas

La shell está en español, inglés y portugués de Brasil: la barra, los paneles, Ajustes, los avisos de Smooty, el bloqueo y la pantalla de inicio de sesión. Se elige en Ajustes → Sistema → "Idioma" y cambia en el momento. De fábrica va "El del sistema": sale de `LC_ALL`, `LC_MESSAGES` o `LANG`, y si es un idioma que no está, inglés. En `config.json` es `lengua` (`auto`, `es`, `en` o `pt`; `idioma` es el estilo del módulo del teclado).

El instalador, `smooty-core` y este README siguen en español. En `config.json` las teclas de los atajos van siempre con su nombre en español (`Super + Mayús + Espacio`).

En el código los textos están en español, y cada idioma es un diccionario del español a ese idioma en `shell/i18n/`. Para sumar uno: su archivo, `DICT` y `NAMES` en `shell/i18n/i18n.js`, y su código en `lengua` de `shell/core/config.js`. En QML un texto va con `I18n.t("…")`, con `{0}`, `{1}`… en lo que cambia; `shell/tests/i18n.test.mjs` y `tst_idiomas.qml` avisan si falta alguno.

### Módulos

En Ajustes → Módulos se elige cómo se ve cada módulo de la barra. Cada tarjeta muestra el módulo con cada uno de sus estilos, en vivo y sobre tu fondo de pantalla (con movimiento reducido, quietos); tocás uno y la barra cambia en el momento. Las tarjetas van en el orden de la barra y al final las de los módulos que no están, con "Sumar" para ponerlos a la derecha. El orden se cambia en Barra superior, donde "Ver en Módulos" lleva a la tarjeta del módulo elegido; la búsqueda también ("Estilo del reloj", "Campanita animada"…).

- **Espacios:** Formas, Píldoras (el activo se estira), Números y Rastro (una línea que va al activo).
- **Reloj:** Clásico, Píldora e Insignia (la hora y una burbuja con el día). Debajo, la fecha, los segundos y 24 o 12 h.
- **Música:** Clásico, Mini (la portada en un anillo con el avance) y Ambiente (un tinte con los colores de la portada). "Mostrar el nombre de la canción", salvo en Mini.
- **Estado (red, volumen y batería):** la rueda del mouse sobre el volumen lo sube o lo baja de a 5 % y muestra el OSD (subirlo quita el silencio). Íconos, Texto (cada ícono con su porcentaje) y Anillo. El número del volumen, solo en Íconos, y "Mostrar la batería": el ícono con el porcentaje según el estilo, solo si hay una batería (la da UPower). En una PC de escritorio no aparece nada. Con auriculares Bluetooth conectados que informan batería, van al lado del volumen ("Auriculares": Ícono y porcentaje, Solo ícono u Ocultar); con varios, el de menor batería, y en rojo con 15 % o menos, cuando además avisa con una notificación (una vez: vuelve a avisar después de pasar el 20 %). También se ven en el Centro de control y en Ajustes → Bluetooth. La batería la da BlueZ por el módulo Bluetooth de Quickshell: un solo porcentaje, sin el de cada lado ni el del estuche.
- **Actualizaciones** (de fábrica, antes del estado): cuántas hay, en Ícono con número, Solo número o Punto; sin pendientes se esconde ("Ocultar si no hay actualizaciones"). El panel muestra la lista de los repos oficiales y de AUR (`nombre viejo → nuevo`, el repo y «kernel» en el kernel), cuándo se revisó y cuándo toca, ↻ para revisar ya y cuánto hay para bajar. Se revisa con `checkupdates` (de `pacman-contrib`, que no toca la base del sistema) y `paru -Qua` o `yay -Qua`, cada "Revisar cada" (1 h, 6 h o 1 día) y al tocar ↻; "Incluir AUR" suma lo de AUR. **Actualizar todo** es como instalar desde Paquetes: muestra el comando exacto (`sudo pacman -Syu --noconfirm` y, con AUR incluido y pendientes de AUR, `paru -Sua --noconfirm` o `yay`) y corre eso mismo, pide la contraseña de sudo (con las mismas reglas: va directo al núcleo y no se guarda), y la salida se ve en el panel con la etapa y el avance. Se puede cerrar el panel: la actualización sigue y avisa al terminar ("Sistema actualizado"; si se actualizó el kernel, "conviene reiniciar", con un botón que abre Apagar). Una instalación o actualización a la vez.
- **Velocidad de internet** (para sumar): la bajada y la subida en vivo, en Bajada y subida, Solo bajada o Gráfico, en MB/s o Mbit/s. El panel muestra la interfaz y la red, la bajada y la subida del último minuto con lo de ahora y el pico, y lo de hoy (desde la medianoche). El núcleo lee `/proc/net/dev` de la interfaz de la ruta por defecto, una vez por segundo, solo mientras el módulo está en la barra o su panel abierto.
- **Temporizador y Pomodoro** (para sumar): quieto es un ícono; corriendo, lo que falta en Anillo, Texto o Píldora con barra (en otro color durante un descanso). El panel tiene un Pomodoro (concentración, descanso y descanso largo cada tantos ciclos, con Iniciar o Pausar, Saltar y Reiniciar; la etapa siguiente queda en pausa) y un temporizador (1, 5, 10, 15 o 30 min, o mm:ss a mano, con +1 min). Al terminar avisa y la isla late (no con movimiento reducido). Con "No molestar durante la concentración", No molestar se prende mientras te concentrás y después vuelve a como estaba. Sigue con el panel cerrado y, como uno de cocina, durante la suspensión (al despertar, si ya terminó, avisa), pero no después de reiniciar la shell.
- **Sistema (CPU y GPU):** Texto, Anillo y Onda (un gráfico chico de lo último).
- **Bandeja:** los íconos de las apps van con el color de los demás de la barra. Los de varios tonos conservan el dibujo: el tono que más ocupa va pleno y los otros, más transparentes.
- **Clima:** al tocarlo se abre el pronóstico: el tiempo de ahora con un aviso de lluvia, la humedad, el viento, el índice UV y el próximo amanecer o atardecer, la temperatura y la lluvia de las próximas 24 horas, y siete días contando hoy. Tocar un día muestra lo de ese día arriba; tocarlo de nuevo vuelve a hoy. Se actualiza cada media hora.
- **Los demás:** Launcher (Ícono, Texto, Puntos), Título de ventana (Texto, Con ícono, Píldora), Clima (Clásico, Píldora, Detalle), Notificaciones (Insignia, Punto, Contador), Apagar (Ícono, Acento, Texto), Bandeja (Íconos, Recuadros, Plegada), Idioma del teclado (Texto, Con ícono, Píldora) y Ajustes (Ícono, Giro, Texto). En Notificaciones, "Animar la campanita": se mece un poquito cuando llega un aviso y, mientras haya avisos, cada tanto.

En `config.json` son `tags`, `reloj`, `musica`, `estado`, `sistema`, `lanzador`, `titulo`, `clima`, `avisos`, `apagar`, `bandeja`, `idioma`, `ajustes`, `actualiz`, `trafico` y `tempo` (de fábrica, el primero de cada lista, que es como se veía antes), y `bateria`, `campana`, `ocultarAct`, `incAur` y `pdnd` (`si` o `no`). También `revisar` (`1`, `6` o `24` horas), `unidad` (`mb` o `mbit`), `auris` (`ambos`, `icono` u `ocultar`) y los minutos `foco`, `corto` y `largo` y los `ciclos` del Pomodoro. `pdndAntes` lo escribe el Pomodoro: cómo estaba No molestar antes de la concentración que lo prendió, para devolverlo aunque la shell se cierre en medio. Un valor desconocido vuelve al de fábrica, así que una configuración vieja se ve igual que antes. A una barra guardada de antes, las Actualizaciones se le suman una vez, antes del estado (o de la isla que comparte).

## Temas para otras apps

En Ajustes → Apps → "Usar los colores de la shell en". Smooty llena plantillas con su paleta (la sintaxis es la de matugen) y las escribe en `~/.config/smooty/themes/` cada vez que cambian los colores.

| App | Archivo del tema | La línea que se agrega | Cómo toma los colores |
|---|---|---|---|
| kitty | `themes/kitty.conf` | `include …/themes/kitty.conf` en `~/.config/kitty/kitty.conf` | al momento (`pkill -USR1 -x kitty`) |
| GTK | `themes/gtk-3.0.css` y `themes/gtk-4.0.css` | `@import url("file://…");` al principio de `~/.config/gtk-3.0/gtk.css` y `~/.config/gtk-4.0/gtk.css` | al reabrir la app; el modo claro u oscuro, con `gsettings` |
| Qt | `themes/qt6ct.conf` | `color_scheme_path` y `custom_palette=true` en `[Appearance]` de `~/.config/qt6ct/qt6ct.conf` | al reabrir la app |

- **La letra y el tamaño de kitty** se eligen en Ajustes → Terminal y van en el mismo archivo del tema. Sin elegir, la letra es JetBrains Mono, salvo que ya tengas una con `font_family` en tu `kitty.conf` o en un archivo que incluya, y el tamaño es el de tu `kitty.conf`.
- **El margen y la estela del cursor de kitty** también van en el archivo del tema: 12 puntos de aire entre el texto y el borde (`window_padding_width`) y un cursor que deja estela al moverse, como smear-cursor en Neovim (`cursor_trail`, kitty 0.37 o más nuevo). Si en tu `kitty.conf` ya elegiste una de las dos, queda la tuya; `cursor_trail 0` apaga la estela.
- **La línea se agrega sola** al prender el tema, sin preguntar. Antes del primer cambio se guarda una copia fechada del archivo. Si no se puede agregar, el error sale en la fila de la app. Para que no esté, apagá el tema. Si antes habías contestado "No" a "¿Agregar la línea en …?", ya no vale: con el tema prendido, la línea se agrega (con la copia).
- **Las apps GTK sin botones de ventana:** con el tema de GTK prendido, en todos los compositores, las apps GTK no muestran cerrar, minimizar ni maximizar. Smooty vacía `button-layout` de `org.gnome.desktop.wm.preferences` (con `gsettings`; libadwaita lo lee por el portal) y `gtk-decoration-layout` en `[Settings]` de `~/.config/gtk-3.0/settings.ini` y `~/.config/gtk-4.0/settings.ini` (con copia fechada si cambia lo tuyo). La barra de las apps GTK4/libadwaita queda: tiene los controles de la app (volver, buscar, la ruta). Lo de antes queda en `~/.config/smooty/gtk-botones.json` y vuelve al apagar el tema.
- **Bordes de ventanas** usa los colores en el archivo del compositor (ver "Configuración del compositor").
- **Plantilla propia** (hasta 20): elegís un archivo con la sintaxis de matugen y dónde va el resultado. Si el archivo de salida no es de Smooty, se copia antes de reemplazarlo.

### Prompt de la terminal

En Ajustes → Terminal se elige entre el prompt de tu shell y cinco estilos de una línea. Los dibuja [Starship](https://starship.rs) y andan en bash, zsh y fish.

| Estilo | Cómo es |
|---|---|
| Píldoras | un dato por píldora, como las islas de la barra |
| Texto simple | los mismos datos, solo con colores |
| Bloques | bloques pegados, con punta |
| Corchetes | `[~/proyecto main]$`, como el clásico |
| Mínimo | la última carpeta y nada más |

Todos menos Mínimo muestran la carpeta, la rama de Git con sus cambios y cuánto tardó el último comando, si pasó los 2 segundos. El final se pone rojo si el comando falló. Por SSH suman el usuario y el equipo.

- Usan los colores de la terminal: en kitty son los de Smooty y siguen al fondo.
- Al elegir uno, Smooty agrega sola una línea en el archivo de tu shell (`~/.bashrc`, `.zshrc` o `~/.config/fish/config.fish`). Al volver a "El de mi shell", la línea queda sin efecto y las terminales nuevas usan tu prompt de antes.
- La configuración es `~/.config/smooty/themes/starship.toml` y Smooty la vuelve a escribir. Para usar la tuya, elegí "El de mi shell".
- En la consola (Ctrl + Alt + F2) queda el prompt de siempre: no tiene las letras de los bordes. Kitty los dibuja solo; otra terminal puede necesitar una letra Nerd Font.

### Neovim

Prenderlo instala una configuración de Neovim (LazyVim, de omarchy-nvim) en `~/.config/nvim`, con el tema de Smooty en `lua/plugins/theme.lua`. Neovim cambia de colores en vivo.

- Si ya tenés una configuración, pregunta: "Ya tenés una configuración de Neovim. Smooty guarda una copia y pone la suya." Lo tuyo queda en `~/.config/nvim.bak-<fecha>`.
- El primer arranque de `nvim` baja los plugins: necesita red, `git` y Neovim 0.11.2 o más nuevo.
- Reinstalar vuelve a escribir todos los archivos de la configuración de Smooty como vienen (`init.lua`, `lazyvim.json`, `stylua.toml`, lo de `lua/config/` y `lua/plugins/`, `plugin/after/transparency.lua` y los demás), menos el tema (`lua/plugins/theme.lua`). Si cambiaste alguno, antes lo copia a `<archivo>.bak-<fecha>`. Los archivos que sumaste vos no se tocan.

### Zen Browser

Viene prendido (también en un `config.json` de antes, una sola vez: después vale lo que elijas). Para que Zen cambie de colores sin reiniciar, Smooty prepara su perfil y le instala **fx-autoconfig**:

- en el perfil: en `user.js`, la opción que deja leer CSS propio y las del primer arranque (sin la bienvenida de Zen, sin la página de novedades y sin sus botones de ventana, `zen.view.experimental-no-window-controls`); el import de los colores al principio de `chrome/userChrome.css` y `chrome/userContent.css`, la parte de fx-autoconfig en `chrome/utils/` y el script que recarga los colores en `chrome/JS/`. Si ya elegiste alguna de esas opciones en `user.js`, queda la tuya;
- con `sudo`, desde el instalador: `config.js` y `defaults/pref/config-prefs.js` en la carpeta de instalación de Zen, y `/etc/zen/policies/policies.json`, que deja **Bitwarden** instalado (lo podés desactivar) y saca las páginas de bienvenida. Zen lee las políticas de `/etc/zen/policies/` antes que las de su carpeta (`distribution/policies.json`), y una actualización del paquete no las pisa. Lo que ya tuviera ese archivo (otras políticas, otras extensiones, lo que ya dijera de Bitwarden) se conserva. Como Zen deja de leer las del paquete, cada vez que corre el instalador se suman las del paquete que falten (en `ExtensionSettings`, cada extensión que falte); si dicen distinto, gana lo de `/etc/zen`. Las que el paquete agregue después llegan la próxima vez que corras `./install.sh`.

Sin pasos a mano:

- **Zen instalado antes que Smooty, y nunca abierto:** `smooty-core setup` le crea el perfil (`$XDG_CONFIG_HOME/zen/profiles.ini`, o sea `~/.config/zen/` si no la cambiaste, o en `~/.zen` si esa carpeta existe), con las carpetas solo tuyas (0700), y lo prepara. Zen lo toma como suyo en el primer arranque.
- **Ya tenías perfil:** `setup` lo prepara.
- **Zen que aparece después** (instalado más tarde, o un perfil que crea Zen): con Smooty abierto se vuelve a mirar cada 10 s y, cuando aparece el perfil, se prepara solo. Si falta el cargador (porque Zen se instaló después que Smooty o una actualización lo borró), Apps lo dice y lo pone con tu contraseña ("Instalar de nuevo"). Las políticas de Bitwarden, en ese caso, llegan la próxima vez que corras `./install.sh`.
- **Zen en flatpak:** no hace falta `sudo` ni hay recarga. Los colores van en `chrome/smooty/` del perfil y se aplican al reabrir Zen. Sin políticas: el flatpak no deja escribir en su carpeta, así que Bitwarden se instala a mano.
- **Si apagaste los colores de Zen** en Apps, `setup` no toca el perfil.

**El riesgo:** el cargador corre cualquier script de la carpeta `chrome/JS` de tu perfil con acceso total al navegador. Si no te cierra, apagá Zen en Apps (el cargador queda; lo sacás borrando `config.js` y `defaults/pref/config-prefs.js` de la carpeta de Zen).

- **Después de actualizar Smooty**, Zen puede seguir corriendo una copia vieja del script guardada en su caché de arranque. Con Zen cerrado, borrá `startupCache` en `~/.cache/zen/<perfil>/` (o en `about:support`, "Borrar caché de inicio").
- **Con lector de huellas** (`pam_fprintd`), `sudo` puede quedarse esperando la huella antes de leer la contraseña: tocá el lector, o la instalación falla por tiempo.

La contraseña va a `sudo` por la entrada. No se guarda ni sale en ningún mensaje.

## Herramientas

### Lanzador

Se escribe apenas se abre. Muestra hasta 6 apps; con `=` al principio hace una cuenta, y Enter copia el resultado. Con "Lanzador que entiende frases" (Ajustes → Inteligencia artificial) también entiende órdenes y preguntas: ver "Inteligencia artificial". Las apps de terminal se abren con `<terminal> -e`, donde la terminal es la de Ajustes → Apps (o `kitty`). La variable `$TERMINAL` no se mira.

Arriba tiene dos pestañas, **Apps** y **Paquetes**; Tab cambia de una a la otra. En Apps, «instalar btop» (o «instalá», «install») ofrece "Buscar «btop» en Paquetes".

- **Buscar:** primero en los repos oficiales (al instante, de la base local de pacman) y después en AUR (por internet, con los tres puntos mientras busca), hasta 5 de cada uno. Cada resultado muestra la versión, la descripción, el tamaño instalado (oficiales) o los votos (AUR), el repo y si ya está instalado. Flechas y Enter eligen.
- **Instalar:** la tarjeta del paquete muestra el comando exacto (`sudo pacman -S --needed --noconfirm <paquete>` o `paru`/`yay -S --needed --noconfirm <paquete>`) y pide la contraseña de sudo. La contraseña va directo al núcleo y el campo se vacía enseguida: no se guarda ni queda en ningún registro. Si no es, el campo se sacude y dice "Contraseña incorrecta.". En AUR avisa que con `--noconfirm` no se muestra el PKGBUILD y deja verlo antes ("Ver PKGBUILD"); sin `paru` ni `yay`, los resultados de AUR se ven pero no se instalan.
- **La salida** se ve en el lanzador, con la etapa (Resolviendo, Descargando, Bajando el PKGBUILD, Compilando, Verificando, Instalando) y una barra de avance; se va al final sola salvo que subas, y guarda las últimas 2000 líneas. Se puede cerrar el lanzador: la instalación sigue, al volver a abrirlo se ve en Paquetes y, si al terminar está cerrado, avisa con una notificación. Terminada, "Abrir" abre la app que trajo (si trae una). Una instalación a la vez, y no se cancela (cortar pacman a mitad rompe el sistema). Si el núcleo se reinicia en medio, la instalación queda con error, porque no se sabe cómo terminó. Si Smooty se actualizó mientras corre, para instalar hay que reiniciarlo ("Smooty se actualizó: reinicialo para instalar paquetes.").
- **Seguridad:** **instalar un paquete de AUR es confiarle root y tu contraseña a su PKGBUILD**: su `build()` (y la configuración propia de paru o de makepkg) corre adentro de la instalación y puede llegar a root, y con root, a la contraseña. Smooty la cuida de los programas de afuera de la instalación, no de lo que corre adentro. La contraseña se le da a sudo con `sudo -A` (askpass): `sudo` corre el ayudante `smooty-askpass`, que se la pide al núcleo por un socket privado de `$XDG_RUNTIME_DIR/smooty/pkg-<pid>/`. El socket existe solo mientras dura la instalación y solo le contesta al ayudante que lanzó un `sudo` de esa instalación (uno que lanzó el núcleo, o paru o yay lanzados por él): un programa de afuera no la consigue aunque tenga el token. Mientras se valida la da una sola vez, así una contraseña mal cuenta como un solo intento fallido. Nunca va en argumentos, variables de entorno ni archivos. paru y yay se corren con `--sudoflags -A` y `--makepkg` apuntando a un guion que corre `/usr/bin/makepkg` sin las variables del ayudante (a paru también con `--skipreview`). La salida de la instalación va a un archivo de esa carpeta, así pacman no se corta si el núcleo se cae.
- **Actualizar todo** (el módulo de actualizaciones de la barra) es una instalación más: el mismo camino de la contraseña, la misma salida y una instalación a la vez con Paquetes. Corre `sudo -A /usr/bin/pacman -Syu --noconfirm` y, si la tarjeta que se confirmó incluía lo de AUR (con "Incluir AUR", `paru` o `yay` y pendientes de AUR), `paru -Sua --noconfirm` (o `yay`), con `--sudoflags -A` y el mismo guion de makepkg. Si pacman está ocupado, no hay red, las bases de paquetes están viejas (un espejo contesta 404), falla la firma de un paquete (hay que actualizar `archlinux-keyring` primero), hay archivos en conflicto o dependencias imposibles (`--noconfirm` no los resuelve), termina con un error que lo dice y no corre lo de AUR; si el kernel ya se había actualizado y falla lo de AUR, el error también avisa que conviene reiniciar. Lo que hay para actualizar se revisa con `checkupdates` y `paru -Qua` (o `yay -Qua`), sin contraseña, al arrancar si ya tocaba, cada "Revisar cada" (1 h, 6 h o 1 día) y con ↻; si falla, queda la lista anterior y se prueba de nuevo en 15 minutos (si solo falla AUR, la de los repos se actualiza igual y la de AUR queda la anterior). Una revisión que tarda demasiado se corta con todo lo que lanzó. Lo último que se sabe se guarda en `~/.config/smooty/actualizaciones.json`.
- **La velocidad de internet** (el módulo de la barra) la mide el núcleo solo mientras la shell la pide: una vez por segundo lee de `/proc/net/dev` los bytes de la interfaz por la que sale la ruta por defecto (al cambiar de Wi-Fi a cable, sigue con la nueva). Lo bajado y subido en el día se cuenta desde la medianoche (hora local) y se guarda en `~/.config/smooty/trafico.json` (cada minuto mientras mide, al dejar de medir y al cerrar), así sobrevive a reiniciar la shell; un contador que vuelve a empezar (una interfaz que se reconecta, otro arranque de la PC) no descuenta nada.

### Alt + Tab

Alt + Tab abre en el medio de la pantalla las ventanas abiertas, primero las de este escritorio y después las de los otros (con el número de su escritorio; las de un espacio especial de Hyprland o del scratchpad, sin número: "Fuera de los espacios"), de la más reciente a la más vieja, empezando por la anterior. Manteniendo Alt, Tab pasa a la siguiente, Mayús + Tab (o las flechas) a la anterior, y al soltar Alt vas a esa ventana, cambiando de escritorio si hace falta; Esc cancela. Supr o Q cierran la elegida (también el botón del medio del mouse) y el selector sigue con las demás. El mouse elige y un clic va.

- **Estilos:** en Ajustes → Ventanas, "Vista previa" (de fábrica), "Íconos" o "Lista", y "Solo este escritorio". "Probar" lo abre sin esperar a Alt: Enter o un clic van a la ventana. En `config.json` son `altab` (`vista`, `iconos` o `lista`) y `atSolo` (`si` o `no`).
- **Vista previa:** la ventana en vivo, sobre el fondo de su escritorio. La imagen la da el compositor con `hyprland-toplevel-export-v1`, así que por ahora solo en Hyprland (y con un Quickshell que traiga `ScreencopyView`); en los demás, o mientras no llega la imagen, va el ícono grande de la app.
- **El teclado:** mientras está abierto, la shell tiene todo el teclado (como con cualquier panel) para ver cuándo se suelta Alt. Lo suelta al ir a una ventana, con Esc, si otra cosa se queda con el foco, si se cierra la última ventana y, si se abrió con Alt + Tab, a los 4 segundos sin ninguna tecla (cancela, sin hacer nada).
- **Alt + Tab rápido:** si Alt se suelta antes de que la shell tome el teclado, la shell no se entera. Por eso, abierto con Alt + Tab, la primera tecla sin Alt cuenta como soltar Alt: va a la elegida y esa tecla no hace lo suyo (Q o Supr no cierran nada; Esc sí cancela). En Hyprland, que avisa al soltar una tecla, el compositor llama a `alttab release`, que va a la elegida aunque llegue antes que `alttab next` (hasta 300 ms antes).
- **Alt + Tab rápido sin aviso al soltar Alt:** Niri, Sway y MangoWC no avisan, y en Hyprland no se da por hecho hasta verlo. Mientras tanto, si a los 450 ms de abrirlo con el atajo no llegó ninguna tecla (ni apretada ni soltada), ni otro Alt + Tab, ni se movió el puntero encima, va a la elegida (la anterior). El límite: si mantenés Alt apretado ese rato sin tocar nada, también va. Tocando Tab otra vez o moviendo el puntero sigue abierto como siempre. No pasa una vez que el compositor llamó a `alttab release` durante un Alt + Tab (desde ahí, por el resto de la sesión), ni abierto desde Ajustes o con `panel toggle alt`.
- **Muchas ventanas:** se ven tres filas (ocho en Lista) y se desliza hasta la elegida; solo las que se ven tienen la imagen en vivo. Una lista nueva del núcleo no vuelve a crear las miniaturas que siguen.
- **Qué imagen es de qué ventana:** en Hyprland, por la dirección de la ventana (con `Quickshell.Hyprland`). En los demás, por la app y el título, solo si no hay dudas: con dos ventanas iguales va el ícono.
- Las ventanas, su escritorio y cuál se usó último los manda el núcleo (`windows`); enfocar y cerrar también pasan por él. Si el núcleo no manda la lista, van las ventanas que ve Quickshell, sin escritorio ni orden de uso (la activa primero), y se enfocan y cierran por Quickshell.

### Chuleta de atajos

Muestra todos los atajos, en grupos (Ventanas, Escritorios, Apps, Capturas, Sistema, Inteligencia artificial y Otros), con un buscador (por nombre, tecla o grupo, sin tildes) y las teclas como en el teclado. Sale de la misma lista que Ajustes → Atajos, con tus cambios: si dos usan la misma combinación, las dos dicen "Repetido con…". Arriba, una nota de dónde los guarda Smooty en el compositor de la sesión; "Cambiar atajos" abre Ajustes → Atajos. Se abre con Super + / o Super + F1 (`atajos toggle`) o con el botón "Ver la chuleta" de Ajustes → Atajos, y se cierra con Esc.

### Portapapeles

- Smooty arranca su propio `wl-paste --watch cliphist store`. Si ya tenés uno en la configuración del compositor no molesta: `cliphist` descarta los repetidos.
- Con las flechas se elige, Enter o un clic copian y cierran, Supr borra la entrada elegida y el botón de la derecha la fija. Se ven hasta 7 filas, con los fijados primero.
- Los fijados son un archivo cada uno en `~/.config/smooty/pinned/`. Las miniaturas van en `$XDG_RUNTIME_DIR/smooty/clip/`.

### Capturas y grabaciones

- Las capturas van a `Screenshots` dentro de tu carpeta de imágenes, y las grabaciones a `Recordings` dentro de la de videos. Las dos carpetas salen de `~/.config/user-dirs.dirs` (`XDG_PICTURES_DIR` y `XDG_VIDEOS_DIR`); si no dice nada, `~/Pictures` y `~/Videos`.
- La captura también queda copiada. Para capturar un área se arrastra dentro de un monitor; Esc cancela.
- Se graba el monitor con el foco, sin audio. Al parar, el grabador recibe `INT` para que cierre bien el archivo. Al cerrar o recargar la shell, Quickshell mata con `KILL` a `sh`, el intermediario con que lanzó el núcleo: el núcleo ve que se cerró su entrada y para igual la grabación con `INT` (y el vigía del portapapeles). Si al que matan es el núcleo mismo (un `kill -9`, un cuelgue), el grabador sigue hasta el próximo arranque del núcleo, que lo para con `INT` y avisa "Grabación guardada".

### Emojis

Super + . abre el selector debajo del reloj (también desde Ajustes → Atajos → Selector de emojis → Probar). Busca por nombre y palabras en castellano y, si la shell está en otro idioma, también en ese; sin buscar, muestra Recientes y las categorías (caras, gestos, corazones, animales, comida, viajes, objetos, símbolos, banderas y kaomoji). Desde el campo: las flechas mueven, Enter elige, Tab y Mayús + Tab cambian de categoría y Esc cierra. Los seis círculos de abajo eligen el tono de piel de las manos y las personas.

- **Al elegir:** con "Escribir" (de fábrica) el panel se cierra, el teclado vuelve a la ventana y `wtype` lo escribe donde está el foco; el emoji va por la entrada estándar de `wtype` (`wtype -`), nunca en sus argumentos. Si no hay una ventana con el foco, si se eligió "Copiar" o si `wtype` falla, queda copiado con `wl-copy` y lo avisa un cartelito debajo del reloj.
- **Recientes:** los últimos 24, en `~/.config/smooty/emojis.json`. Se borran en Ajustes → Atajos.
- **Los datos:** `shell/data/emojis.json`, con los nombres y las palabras de CLDR en castellano (con las de Latinoamérica), inglés y portugués, en el orden de Unicode. Lo arma `node tools/emojis.mjs`, que baja `emoji-test.txt` y las anotaciones de CLDR (cambiando `EMOJI` y `CLDR` en el guion se pasa a otra versión). Son datos de Unicode, Inc., con la licencia de `shell/data/LICENSE-UNICODE.txt`.

### Modo juego

Super + G, el mosaico ancho del Centro de control o Ajustes → Energía → Rendimiento y juegos lo prenden y lo apagan. Mientras está prendido, una píldora "Modo juego" al lado del reloj abre un panel con lo que cambió y un botón para apagarlo.

- **Qué hace:** prende No molestar, pausa los fondos animados donde están, apaga las animaciones y el desenfoque de la shell, pide a `power-profiles-daemon` el perfil Rendimiento y pone la frecuencia variable en Siempre en cada monitor (como Ajustes → Pantalla, ya confirmado). Con "Ocultar la barra en juegos de pantalla completa" (de fábrica), la barra se va por el borde mientras haya cualquier ventana en pantalla completa a la vista (no solo las que cuentan como juego: un juego nativo de Steam no siempre trae `steam_app_`) y vuelve al salir.
- **Al apagarlo** vuelve todo como estaba, salvo lo que cambiaste a mano mientras tanto (si pasaste a Ahorro, queda Ahorro). Lo de antes se guarda en `gmPrev` de `config.json`: si la shell se cierra con el modo prendido, al volver a arrancar se devuelve todo (el perfil y la frecuencia variable, cuando el núcleo dice cómo están). No molestar lo comparte con el Pomodoro: el que termina primero no lo apaga.
- **Prender solo** ("Encender solo al abrir un juego", apagado de fábrica): se prende con una ventana en pantalla completa de Steam (app id `steam_app_…`), de `gamescope` o de una app de la lista `juegos` de `config.json` (por su app id), y se apaga al cerrarla. Si lo apagás a mano con el juego abierto, no se vuelve a prender hasta el próximo juego.
- **El perfil de energía** también se elige en Ajustes → Energía (Ahorro · Equilibrado · Rendimiento). Sin `power-profiles-daemon` la fila lo dice y el modo juego no toca el perfil.

### Bloqueo

Se bloquea con el atajo, con Bloquear en Apagar, con el botón del Centro de control, por inactividad, con `loginctl lock-session` o antes de suspender. Solo la contraseña correcta desbloquea (se comprueba con PAM, configuración `login`); Esc borra lo escrito. La primera vez probalo teniendo a mano otra consola (Ctrl+Alt+F3): si la shell se cae con la sesión bloqueada, el compositor deja la pantalla bloqueada.

Si quedás afuera (la shell se cayó con la sesión bloqueada, o no te deja escribir la contraseña), entrá con tu usuario en otra consola (Ctrl+Alt+F3) y:

- en Hyprland, dejá que otro programa retome el bloqueo y volvé a lanzar la shell desde el compositor (si la shell sigue corriendo, primero `qs kill -c smooty`):

  Hyprland 0.57 o más nuevo (configuración en Lua):

  ```sh
  hyprctl --instance 0 eval 'hl.config({ misc = { allow_session_lock_restore = true } })'
  hyprctl --instance 0 dispatch 'hl.dsp.exec_cmd("qs -c smooty")'
  # esperá unos segundos a que arranque
  qs -c smooty ipc call lock lock
  ```

  Hyprland anterior a 0.57:

  ```sh
  hyprctl --instance 0 'keyword misc:allow_session_lock_restore 1'
  hyprctl --instance 0 'dispatch exec qs -c smooty'
  # esperá unos segundos a que arranque
  qs -c smooty ipc call lock lock
  ```

  Volvé a la consola de la sesión (Ctrl+Alt+F1 o la que use tu sistema) y desbloqueá con la contraseña;
- si no se puede (u otro compositor no deja retomar el bloqueo), cerrá el compositor (por ejemplo `pkill -x Hyprland`): se pierde lo que estaba abierto.

## Qué mirar en la PC

Los tests corren sin Wayland ni Quickshell, así que esto queda para probar a mano en una PC real (con Qt 6.7 o más nuevo):

- **Sombra de los paneles:** se ve suave alrededor del panel abierto y sigue su forma mientras crece desde la isla.
- **Recorte redondeado:** el contenido de cada panel (tapas de discos, imágenes de los avisos, el contenido que se desplaza) no se sale de las esquinas redondeadas.
- **Máscara de entrada:** sin un panel abierto, los clics fuera de la barra llegan a las ventanas de abajo, también mientras se ve el OSD o un aviso. Con un panel abierto, un clic en cualquier parte de cualquier monitor lo cierra.
- **Foco del teclado:** con un panel abierto con un clic o con un atajo, Esc lo cierra sin hacer clic antes (mientras está abierto, la barra de ese monitor se queda con todo el teclado), y se puede escribir en el campo para responder un aviso. Al cerrar el panel, el foco vuelve a la ventana que lo tenía. Con el OSD o un aviso en pantalla, el teclado sigue en la ventana donde estabas escribiendo.
- **Pronóstico:** con una ciudad en Ajustes → Sistema y el módulo Clima en la barra, tocarlo abre el panel; los datos son los de la ciudad, y las horas, las de allá.
- **OSD de volumen:** las teclas de volumen del teclado y la rueda sobre el volumen de la barra muestran el OSD en el monitor con el foco, y se va solo. También con un panel táctil.
- **Centro de control:** los deslizadores de volumen, brillo y micrófono cambian el valor de verdad (y siguen los cambios hechos desde afuera); el botón de Bluetooth prende y apaga el adaptador.
- **Sin suspender:** con el botón prendido, la pantalla no se apaga ni la sesión se suspende por inactividad.
- **Auriculares:** con unos auriculares Bluetooth que informan batería, el porcentaje aparece al lado del volumen y en el Centro de control, y avisa al bajar a 15 %.
- **Actualizar todo:** con actualizaciones pendientes, la contraseña de sudo llega a pacman (y a paru o yay con AUR), la salida se ve en el panel, y con pacman ocupado o sin red termina con un error claro.
- **Varios monitores:** cada monitor tiene su barra; un panel abierto por atajo sale en el monitor con el foco, y abrir y volver a tocar la misma isla lo cierra.

Las herramientas, en cada compositor:

- **Lanzador y portapapeles:** reciben el teclado enseguida al abrirlos con el atajo, y al cerrarlos el foco vuelve a la ventana que lo tenía.
- **Bloqueo:**
  - se escriben bien en la contraseña las tildes con tecla muerta y los caracteres de AltGr;
  - el fondo se ve desenfocado y los números del reloj no bailan (Qt 6.5 o más nuevo);
  - bloqueá y forzá una recarga de la shell: tiene que seguir bloqueada;
  - bloqueá con otro bloqueador activo (hyprlock, por ejemplo): Smooty no se tiene que trabar, y después se tiene que poder volver a bloquear;
  - en Mango, que bloquee y desbloquee;
  - las órdenes de `hyprctl` de "Si quedás afuera", con Hyprland 0.57 o más nuevo y con uno anterior.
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

Lo de la etapa 4, en cada compositor:

- **El archivo generado arranca bien:** la base, los monitores, el teclado (con una y con dos distribuciones), los bordes, el desenfoque y el modo de captura (que salga con Esc, a los 15 s y al cerrar la shell). Para revisarlo sin abrirlo:
  - Hyprland 0.57 o más nuevo: `Hyprland --verify-config -c ~/.config/hypr/hyprland.lua`; antes, lo mismo con `hyprland.conf`;
  - Niri: `niri validate -c ~/.config/niri/config.kdl`;
  - Sway: `sway -C -c ~/.config/sway/config`;
  - Mango: `mango -c ~/.config/mango/config.conf -p` (desde Mango 0.19.20).
- **Las rutas de fábrica** de la tabla de "Si ya estaba modificado": que un archivo recién instalado se reconozca como de fábrica y no pregunte. En Hyprland 0.57, también el `hyprland.lua` que crea solo.
- **Niri y `include`:** que la 25.11 lo admita, y que antes el personal pegado al final funcione.
- **Wi-Fi con clave:** la clave le llega a `nmcli --ask` por su entrada, no en la línea de órdenes. Que conecte a una red nueva con clave, que una clave mala dé el error en la fila, que con la contraseña mal la primera vez y después la correcta conecte (antes de probar una clave nueva se borra la guardada de esa red), y que mientras conecta `ps aux | grep nmcli` no muestre la clave.
- **Hyprland 0.56 → 0.57:** que después de actualizar, `smooty-core setup` (con `env -u HYPRLAND_INSTANCE_SIGNATURE` en la sesión de 0.56, o desde otra consola) escriba `hyprland.lua` y la sesión siguiente arranque con Smooty.
- **La sintaxis de Mango:** `exec_once`, `monitor_rule`, `source=`, el desenfoque (`blur`, `blur_layer`, `layer_rule=no_blur:0,layer_name:smooty-barra`) y la recarga (`dispatch reload_config` por su socket).
- **Atajos:** las combinaciones de la tabla en cada compositor, Mayús + número en un teclado latino, los atajos de los espacios en una distribución sin los números en el nivel de base (AZERTY), y que `XF86Launch9` (con que se sale del modo de captura) no choque con una tecla real.
- **Pantalla en vivo:** las órdenes de cada compositor (sobre todo la acción `Output` de Niri y `wlr-randr` en Mango), que vuelva atrás sola a los 15 s y también al cerrar la shell (`qs kill -c smooty`), y el sentido de la rotación de 90° en Sway y en Hyprland.
- **Apagar la pantalla por inactividad:** `wlopm` en Mango.
- **logind:** el formato de `gdbus monitor` en el bus del sistema (se usa en vez de `busctl monitor`, que pide ser root), que `loginctl lock-session` bloquee y que se bloquee antes de suspender.
- **Reducción de ruido:** que el `pipewire` propio arranque con su configuración y que "Micrófono sin ruido" quede como entrada predeterminada.
- **Matugen:** que `matugen image … --json hex --dry-run` responda con el JSON que espera Smooty (y, desde matugen 4, con `--source-color-index 0`).
- **Zen:** que encuentre el perfil y la carpeta de instalación, y que el script de recarga cambie los colores sin reiniciar. Con un Zen recién instalado y nunca abierto: que tome el perfil que crea `setup` (sin crear otro), que arranque sin la bienvenida ni sus botones de ventana, con Bitwarden instalado y los colores de Smooty.
- **Sin barras de título:** en Niri, que las ventanas no dibujen su barra; en las apps GTK (GTK 3 y GTK4/libadwaita), que no estén los botones de ventana y que vuelvan al apagar el tema de GTK.
- **Nautilus:** que no aparezca en el lanzador y que las carpetas se abran con Folio.
- **Neovim:** que el tema se recargue solo al cambiar los colores.
- **La ventana de Ajustes** recibe el teclado al hacer clic en un campo.
- **Islas compartidas:** que el fondo de un grupo se estire con el resorte al juntar, separar o mover módulos, que con el desenfoque se vea igual que una isla sola, y que un panel abierto desde un módulo agrupado salga de ese módulo sin que el fondo salte.
- **Ajustes → Módulos:** las vistas previas con sus íconos (en los tests no cargan), que se achiquen si no entran en el tile, y que al tocar uno la barra cambie con el resorte.
- **La terminal flotante** en Niri, Sway y Mango: que se abra en el medio, de 900 × 560, también si kitty se cerró maximizada.
- **Tema "como el sistema":** con `xdg-desktop-portal-gtk` instalado, que una app con esa opción (o `gdbus call --session --dest org.freedesktop.portal.Desktop --object-path /org/freedesktop/portal/desktop --method org.freedesktop.portal.Settings.ReadOne org.freedesktop.appearance color-scheme`, que da 1 en oscuro y 2 en claro) siga el modo de Smooty.
- **Fondos de la web:** buscar y bajar de Wallhaven de verdad (en los tests, los resultados son de mentira), las miniaturas remotas, el aro mientras baja y el círculo del fondo nuevo desde la miniatura.
- **Fondos:** arrastrar imágenes desde el gestor de archivos a las miniaturas. En el selector, recorrer una carpeta con muchas imágenes grandes, la rueda del mouse y el panel táctil, y agregar una imagen con zenity y con kdialog.
- **Fondos animados:** que un video y un GIF se muevan en bucle y sin sonido, que se pausen con una ventana en pantalla completa (o con cualquier ventana, según la opción) solo en ese monitor, que sin `qt6-multimedia` se vean quietos con el aviso, y las miniaturas con y sin `ffmpeg`. En los tests el reproductor es de mentira.
- **Un fondo por escritorio:** en cada compositor, que al pasar de espacio (con el teclado o desde la barra) el círculo salga del botón del espacio, también con la barra abajo y con el notch, y con varios monitores, cada uno con el de su espacio activo.
- **Notch:** en Niri, Sway y Mango, que quede pegado al borde y que los paneles cuelguen de él; en todos, con varios monitores y con el desenfoque.
- **La pantalla de inicio:**
  - que aparezca en cada compositor mínimo y que el compositor salga solo al iniciar la sesión;
  - el respaldo con `tuigreet` cuando la de Smooty falla;
  - "Entrar sin contraseña";
  - el final del instalador: reiniciar, y cerrar la sesión con `c`.
- **Sway en Fedora:** la ruta de `config.d` (ver "Notas de cada compositor").

Lo de la tanda 4, en cada compositor:

- **La lista de ventanas:** que estén todas (también las de XWayland), con el número de su escritorio y su monitor; que la del scratchpad (o de un espacio especial de Hyprland) no tenga número; que el orden de uso siga al foco; y que al hacer foco o cerrar desde Alt + Tab vaya a la ventana correcta, cambiando de escritorio. En Hyprland 0.57 con Lua, que tomen `hl.dsp.focus({ window = … })` y `hl.dsp.window.close({ window = … })`; en Mango, `dispatch focusid client,<id>` y `dispatch killclient client,<id>` por su socket (y que `watch all-clients` traiga `tags` y `monitor`).
- **Pantalla completa:** que un juego en pantalla completa figure así en los cuatro. En Niri se deduce de que la tesela ocupe todo el monitor (Niri no lo informa; hace falta la 25.08 o más nueva): probalo con escala fraccionaria y con el monitor girado. Una ventana maximizada hasta los bordes no cuenta mientras se ve la barra (ocupa solo el área libre), pero con la barra escondida no se distingue y cuenta. Niri no avisa cuando cambia un monitor: el tamaño se vuelve a leer al cambiar los espacios.
- **Los atajos nuevos:** Alt + Tab, Alt + Mayús + Tab, Super + punto, Super + /, Super + F1 y Super + G, también con un teclado latino. En Hyprland, que `bindrni = , Alt_L` llegue al soltar Alt después de Alt + Tab (y de Alt + Mayús + Tab, soltando Alt antes que Mayús) y que Alt siga andando en las apps.
- **Sobre pantalla completa:** con un video o un juego en pantalla completa, que Alt + Tab, la chuleta y los emojis se vean encima (mientras están abiertos la barra pasa a la capa Overlay de ese monitor), que al cerrarlos la barra vuelva debajo de la ventana (a Top) y que el teclado vuelva al juego.
- **Perfil de energía:** con `power-profiles-daemon` (y con `tuned-ppd`), que `busctl` lea y cambie el perfil sin pedir contraseña desde la sesión, que un cambio hecho con `powerprofilesctl set` se vea enseguida, y que al parar el servicio Ajustes diga que falta. Sin el servicio (con tlp), que corra un solo `gdbus monitor --system --dest org.freedesktop.DBus` y que al arrancar `power-profiles-daemon` Ajustes lo muestre enseguida.

## Qué falta

- **Bluetooth con PIN:** Smooty no tiene un agente propio, así que los aparatos que piden un PIN pueden no vincularse. Vinculalos una vez con `bluetoothctl`.
- **Audio al grabar:** no está.
- **Desenfoque en Niri:** Niri desenfoca capas desde la 26.04, pero Smooty todavía no lo usa.
- **Hyprland 0.56 → 0.57:** lo de `personal.conf` no pasa solo a `personal.lua`.
- **La isla del idioma** se esconde si el compositor no informa la distribución (Mango, a verificar).
- **La terminal** tiene que aceptar `-e` para abrir apps de terminal (kitty y foot sí; gnome-terminal no).
- **Barras de las apps GTK4/libadwaita:** se van los botones de ventana, pero la barra queda (es de la app).
- **Desinstalar:** no hay un desinstalador. Para volver a la pantalla de inicio de antes, usá la receta de "Cómo volver atrás"; las copias `.bak-<fecha>` tienen lo que Smooty reemplazó.

## Tests

Desde la raíz del repo. Hacen falta Rust, Node 22 y las herramientas de Qt 6 (`qmltestrunner` y `qmllint`). No hace falta Wayland ni Quickshell: los tests de QML usan los de mentira de `shell/tests/stubs`, y los del instalador, programas de mentira en `tests/install/fake/`.

```sh
(cd core && cargo test && cargo clippy --all-targets -- -D warnings)
node --test shell/tests/*.test.mjs
XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-$(mktemp -d)} QT_QPA_PLATFORM=offscreen /usr/lib/qt6/bin/qmltestrunner -import shell -import shell/tests/stubs -input shell/tests/
bash shell/tests/lint.sh
bash tests/install/run.sh
```

`XDG_RUNTIME_DIR` hace falta solo donde no hay sesión (un contenedor, por ejemplo): sin esa variable Qt escribe `QStandardPaths: XDG_RUNTIME_DIR not set` en la salida.

Para correr un solo archivo de QML, cambiá `-input shell/tests/` por el archivo, por ejemplo `-input shell/tests/tst_music.qml`. La salida tiene que quedar sin avisos (`QWARN`): los esperados se declaran en cada test. Si después de cambiar un stub un test falla con un error de tipos que ya no corresponde, es la caché de QML: corré con `QML_DISABLE_DISK_CACHE=1` o borrá `~/.cache/qmltestrunner`.

## Créditos

Smooty incluye, con cambios donde se indica, partes de estos proyectos. Cada licencia va junto a lo que se usó.

| Proyecto | Qué se usa | Licencia |
|---|---|---|
| [lucid](https://github.com/Sn3akyy1/lucid) | las plantillas de kitty, GTK, Qt y Zen (`core/templates/`); cómo se pinta el cursor (`core/src/cursor/`) | MIT |
| [Bibata Cursor](https://github.com/ful1e5/Bibata_Cursor) | los dibujos del cursor. No vienen con Smooty: se bajan si elegís ese cursor | GPL-3.0 |
| [omarchy-nvim](https://github.com/omacom-io/omarchy-pkgs) | la configuración de Neovim (`core/assets/nvim/`) | MIT |
| [Omarchy](https://github.com/basecamp/omarchy) | cómo se arma el tema de Neovim (`core/templates/nvim-theme.lua`) | MIT |
| [LazyVim starter](https://github.com/LazyVim/starter) | la base de la configuración de Neovim | Apache-2.0 |
| [fx-autoconfig](https://github.com/MrOtherGuy/fx-autoconfig) | el cargador de scripts de Zen, sin cambios (`core/assets/zen/`) | MPL-2.0 |
| [Unicode](https://www.unicode.org/) (emoji-test.txt y CLDR) | los emojis, su orden y sus nombres y palabras en castellano, inglés y portugués (`shell/data/emojis.json`, armado con `tools/emojis.mjs`) | Unicode License v3 (`shell/data/LICENSE-UNICODE.txt`) |

## Licencia

MIT. Ver `LICENSE`.
