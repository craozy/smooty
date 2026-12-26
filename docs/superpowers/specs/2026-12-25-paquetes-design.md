# Paquetes en el lanzador

Aprobado por la persona sobre el prototipo (`docs/prototipo/smooty.html`, pestaña Paquetes del
lanzador; artefacto 1798222828-c7cd). El prototipo es la referencia de aspecto, textos y
movimiento; los resultados y la salida del prototipo son de ejemplo.

## Qué es
- El lanzador tiene dos pestañas arriba, **Apps** y **Paquetes** (Tab cambia). En Apps,
  «instalar <nombre>» ofrece una fila «Buscar «<nombre>» en Paquetes».
- **Buscar:** primero los repos oficiales (al instante, de la base local de pacman), después AUR
  (por internet, con los tres puntos mientras busca). Hasta 5 de cada uno. Cada resultado:
  nombre, versión, descripción, tamaño instalado (oficiales) o votos (AUR), repo, «Instalado».
  Sin texto: sugerencias. Flechas y Enter.
- **Elegir uno:** tarjeta del paquete, comando exacto que se va a correr
  (`sudo pacman -S --needed --noconfirm <p>` o `<paru|yay> -S --needed --noconfirm <p>`),
  campo «Contraseña de sudo» + Instalar, «Volver». En AUR, aviso de que con `--noconfirm` no se
  muestra el PKGBUILD y botón «Ver PKGBUILD» (se baja de aur.archlinux.org/cgit/aur.git/plain/PKGBUILD?h=<p>).
  Ya instalado: «Ya está instalado» con Abrir (si tiene app) y Volver.
- **Instalar:** contraseña incorrecta → el campo se sacude y lo dice; bien → la salida aparece
  embebida (monoespaciada, se va al final sola salvo que la persona suba), con barra de avance y la
  etapa (Resolviendo, Descargando, Bajando el PKGBUILD, Compilando, Verificando, Instalando).
  Se puede cerrar el lanzador: sigue, y al terminar avisa con una notificación si el lanzador no
  está abierto. Al reabrir el lanzador durante la instalación, abre en Paquetes mostrando la salida.
  Terminado: «<p> quedó instalado», «Abrir» si trae una app (.desktop) y «Buscar otro»; si falla,
  «No se pudo instalar» con el motivo.
- Una instalación a la vez. No se cancela (cortar pacman a mitad rompe el sistema).

## Seguridad
- La contraseña nunca va en argv, variables de entorno, la config, logs ni eventos. El núcleo la
  tiene en memoria solo durante esa instalación y la borra (cero) al terminar.
- sudo la pide con `SUDO_ASKPASS` (`sudo -A`; a paru/yay con `--sudoflags -A`): el ayudante es
  `smooty-core askpass`, que la pide al núcleo por un socket 0600 en un directorio privado (0700)
  de `XDG_RUNTIME_DIR`, presentando un token aleatorio de un solo uso por instalación (el token sí
  va en el entorno del proceso hijo; la contraseña no). El núcleo atiende el socket solo mientras
  dura la instalación.
- Antes de instalar se valida con `sudo -k -A -v`: si falla, «Contraseña incorrecta» y no se corre
  nada más.
- El nombre del paquete se valida (`^[a-z0-9@._+-]+$`, máx. 255) y va después de `--`.
- AUR solo por https a `aur.archlinux.org` (curl endurecido como el resto); sin paru ni yay, los
  resultados de AUR se ven pero Instalar dice «Para AUR hace falta paru o yay».
- pacman ocupado (`/var/lib/pacman/db.lck`) → «Otro programa está instalando: probá en un rato».
- Salida sin colores (`--color never`, `LC_ALL=C` para reconocer las etapas) y sin secuencias de
  terminal; líneas largas cortadas a 2000 caracteres; se guardan hasta 2000 líneas.
