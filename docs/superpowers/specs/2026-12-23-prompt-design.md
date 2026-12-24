# Prompt de la terminal

**Para qué:** que la línea donde se escriben los comandos se vea como parte de Smooty, con los colores del fondo, como la barra y los paneles.

```
( ~/Projects/smooty ) ( main ✱2 ) ( 12s ) ❯ cargo test
```

## Qué hace

- En una sola línea, sin renglón en blanco antes. La carpeta muestra hasta 3 niveles.
- Píldoras, como las islas: carpeta (siempre), Git (rama y cambios, solo en un repo) y duración (si el comando tardó más de 2 s). `❯` va con el color principal, o en rojo si el comando falló. Usuario y equipo, solo por SSH (y el usuario, también si es root).
- Usa los 16 colores de la terminal, que en kitty ya pone Smooty: cambia con el fondo, también lo que quedó más arriba en la pantalla.
- Ajustes → Apps → "Prompt de la terminal", apagado de fábrica. Se ofrece solo si está `starship`.
- Al prenderlo pregunta antes de agregar una línea al archivo de la shell (`$SHELL`): `~/.bashrc`, `.zshrc` (en `$ZDOTDIR` o la carpeta personal) o `~/.config/fish/config.fish`. Antes guarda una copia fechada.
- Al apagarlo se borran los archivos de `themes/`: la línea queda, pero no hace nada, y las terminales nuevas vuelven al prompt de antes.

## Límites

- Nada de esto puede romper una terminal: sin `starship`, sin los archivos, en una consola (`TERM=linux`, que no tiene las letras de los bordes) o en una shell no interactiva, la línea no hace nada.
- Los bordes redondeados los dibuja kitty; otra terminal puede necesitar una letra Nerd Font.
- No instala shells ni cambia la shell de nadie.
- En un repo Git *bare*, Starship no corre `git_status`: la píldora de Git queda sin su borde derecho.

## Caminos

- **Starship (elegido):** una sola configuración para bash, zsh y fish. Suma un programa opcional.
- **A mano:** sin dependencias, pero son tres versiones para mantener y Git se vuelve lento o incompleto.

## Archivos

- `core/templates/prompt/{starship.toml,prompt.sh,prompt.fish}` → `~/.config/smooty/themes/`.
- `core/src/themes/apps.rs`: la app `prompt` (salidas, línea, borrado al apagar). `core/src/sys/caps.rs`: `starship`.
- `shell/core/config.js` (`temas.prompt`), `shell/settings/sections/Apps.qml`, `shell/settings/settings.js` (búsqueda).
- `install.sh`: `starship` entre los opcionales. `README.md`.

## Después: la sección Terminal (2026-12-24)

El prompt pasa de Apps a una sección propia, con cinco estilos (`promptEstilo`), la letra (`terLetra`) y el tamaño (`terTam`) de kitty. Cada estilo es un `core/templates/prompt/<estilo>.toml`. La letra y el tamaño van al final del tema de kitty: lo elegido siempre; sin elegir, JetBrains Mono solo si `kitty.conf` no tiene otra, y ningún tamaño.
