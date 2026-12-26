#!/usr/bin/env bash
# Instala Smooty desde este repo y deja el equipo arrancando en su pantalla de inicio.
#
# Uso: ./install.sh [--yes] [--dry-run] [--no-greeter]
#
# Correlo con tu usuario, no como root: pide sudo para lo del sistema. Nunca se pierde
# nada: lo que se reemplaza se copia antes a <nombre>.bak-<fecha>, y si la pantalla de
# Smooty no puede arrancar, se abre tuigreet.
set -Eeuo pipefail

usage() {
    cat <<'FIN'
Uso: ./install.sh [--yes] [--dry-run] [--no-greeter]

  --yes         responde que sí a todo (para instalar sin preguntas)
  --dry-run     muestra lo que haría, sin hacer nada
  --no-greeter  no cambia la pantalla de inicio (greetd queda como está)
FIN
}

REPO=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
# Solo para las pruebas: las rutas del sistema cuelgan de esta carpeta.
ROOT=${SMOOTY_ROOT:-}
BIN=$ROOT/usr/local/bin
SHARE=$ROOT/usr/local/share/smooty
DATA=$ROOT/var/lib/smooty/greeter
CACHE=$ROOT/var/cache/smooty-greeter
GREETD=$ROOT/etc/greetd/config.toml
TARGET=${CARGO_TARGET_DIR:-$REPO/core/target}
LINK=$HOME/.config/quickshell/smooty
# El alias que activa el gestor de inicio, y los gestores que se buscan además.
ALIAS_GESTOR=$ROOT/etc/systemd/system/display-manager.service
GESTORES=(sddm gdm lightdm ly ly@tty2)
# Cómo volver atrás, para leerlo desde una consola.
VUELTA=$DATA/restore.txt
# Lo que greetd arranca: con la ruta entera, no depende del PATH del usuario greeter.
GREETER_CMD=/usr/local/bin/smooty-greeter
# El fondo de fábrica (el primero de los cuatro).
FONDO=cordillera.jpg
TODAY=$(date +%F)

# Paquetes de los repos que hacen falta siempre (diffutils: `cmp`, que usa este guion;
# xdg-desktop-portal-gtk: les dice a las apps si el sistema está en modo claro u oscuro, que
# los portales de Hyprland y de wlroots no dan; libsecret: `secret-tool`, que guarda las
# claves de la IA en el llavero; wtype: escribe lo dictado; qt6-multimedia: reproduce los
# fondos animados; pacman-contrib: `checkupdates`, que revisa las actualizaciones sin tocar
# la base del sistema, y fakeroot, que `checkupdates` necesita y pacman-contrib no trae;
# power-profiles-daemon: el perfil de energía de Ajustes y del modo juego).
PAQUETES=(
    grim wl-clipboard cliphist curl wf-recorder wlsunset xdg-utils
    networkmanager pipewire wireplumber libpulse glib2 diffutils
    xdg-desktop-portal-gtk libsecret wtype qt6-multimedia pacman-contrib fakeroot
    power-profiles-daemon ttf-jetbrains-mono ttf-nunito ttf-material-symbols-variable
)
# Solo con la pantalla de inicio: greetd y su respaldo.
PAQUETES_GREETER=(greetd greetd-tuigreet)
# Solo si está Mango: la pantalla y el apagado de pantalla.
PAQUETES_MANGO=(wlr-randr wlopm)
# Las letras que no están en los repos (se instalan con paru o yay, si hay).
LETRAS_AUR=(ttf-rubik-vf)
# Los opcionales: se ofrecen.
OPCIONALES=(matugen noise-suppression-for-voice cava ddcutil starship ollama gnome-keyring whisper-cpp ffmpeg)

YES=0
DRY=0
GREETER=1
for arg in "$@"; do
    case $arg in
        --yes | -y) YES=1 ;;
        --dry-run) DRY=1 ;;
        --no-greeter) GREETER=0 ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            usage >&2
            exit 2
            ;;
    esac
done

HECHO=()
COPIAS=()
AVISOS=()

paso() { printf '\n==> %s\n' "$*"; }
aviso() {
    printf 'Aviso: %s\n' "$*" >&2
    AVISOS+=("$*")
}
corta() {
    printf 'Error: %s\n' "$*" >&2
    exit 1
}

# Muestra una orden como se escribiría (con comillas solo donde hacen falta).
muestra() {
    local arg linea="  +"
    for arg in "$@"; do
        if [[ $arg =~ ^[[:alnum:]_./:=,+@%-]+$ ]]; then
            linea+=" $arg"
        else
            linea+=" $(printf '%q' "$arg")"
        fi
    done
    printf '%s\n' "$linea"
}

# Corre la orden; con --dry-run solo la muestra.
run() {
    if ((DRY)); then
        muestra "$@"
        return 0
    fi
    "$@"
}

# Pregunta y devuelve 0 si la respuesta es sí. $2 es lo que vale sin respuesta (s o n).
# Con --yes o --dry-run, sí sin preguntar.
pregunta() {
    local respuesta
    if ((YES || DRY)); then
        return 0
    fi
    printf '%s ' "$1"
    read -r respuesta || respuesta=
    respuesta=${respuesta,,}
    [[ -n $respuesta ]] || respuesta=$2
    [[ $respuesta == s || $respuesta == si || $respuesta == sí || $respuesta == y || $respuesta == yes ]]
}

# Dónde va la copia de $1: <nombre>.bak-<fecha> y, si ya existe, -2, -3…
nombre_copia() {
    local nombre="$1.bak-$TODAY" n=1
    while [[ -e $nombre || -L $nombre ]]; do
        n=$((n + 1))
        nombre="$1.bak-$TODAY-$n"
    done
    printf '%s\n' "$nombre"
}

# Si ya hay alguna copia fechada de $1.
tiene_copia() {
    compgen -G "$1.bak-*" >/dev/null
}

# Si $1 está en el PATH.
hay() { command -v "$1" >/dev/null 2>&1; }

# Saca el paquete $1 de PAQUETES.
sin_paquete() {
    local quedan=() p
    for p in "${PAQUETES[@]}"; do
        [[ $p == "$1" ]] || quedan+=("$p")
    done
    PAQUETES=("${quedan[@]}")
}

# La carpeta de los temporales que copia sudo, como `files::private_runtime_dir`, en
# TEMPORALES: `$XDG_RUNTIME_DIR/smooty/install`, solo si nadie más que la persona puede
# tocarla (carpetas de verdad, no enlaces, suyas y sin permisos para los demás). Sin
# XDG_RUNTIME_DIR, una carpeta nueva de mktemp (también 0700).
carpeta_privada() {
    local base=${XDG_RUNTIME_DIR:-} dir
    if [[ -z $base ]]; then
        TEMPORALES=$(mktemp -d)
        return
    fi
    if [[ ! -d $base || -L $base || ! -O $base || $(stat -c %a "$base") != *00 ]]; then
        corta "la carpeta temporal no es segura: $base"
    fi
    for dir in "$base/smooty" "$base/smooty/install"; do
        [[ -e $dir || -L $dir ]] || mkdir -m 700 "$dir"
        if [[ ! -d $dir || -L $dir || ! -O $dir ]]; then
            corta "la carpeta temporal no es segura: $dir"
        fi
        chmod 700 "$dir"
    done
    TEMPORALES=$base/smooty/install
}

# Instala con paru o yay. Falla si no hay ninguno.
aur() {
    local ayudante opciones=(-S --needed)
    ((YES)) && opciones+=(--noconfirm)
    for ayudante in paru yay; do
        if hay "$ayudante"; then
            run "$ayudante" "${opciones[@]}" "$@"
            return
        fi
    done
    return 1
}

# $1 entre comillas simples, para copiar y pegar en una consola.
comillas() {
    printf "'%s'" "${1//\'/\'\\\'\'}"
}

# El gestor de inicio al que apunta display-manager.service, si no es greetd.
gestor_del_alias() {
    local destino
    destino=$(readlink "$ALIAS_GESTOR" 2>/dev/null) || return 0
    destino=${destino##*/}
    destino=${destino%.service}
    if [[ -n $destino && $destino != greetd ]]; then
        printf '%s\n' "$destino"
    fi
}

# Las sesiones gráficas de personas abiertas en el equipo (sus números), según logind.
# La de la pantalla de inicio de otro gestor (Class=greeter) no cuenta: no es de nadie.
sesiones_graficas() {
    local id tipo clase
    for id in $(loginctl list-sessions --no-legend 2>/dev/null | awk '{print $1}' || true); do
        tipo=$(loginctl show-session "$id" -p Type --value 2>/dev/null || true)
        clase=$(loginctl show-session "$id" -p Class --value 2>/dev/null || true)
        if [[ ($tipo == wayland || $tipo == x11) && $clase == user ]]; then
            printf '%s ' "$id"
        fi
    done
}

# El `Name` del .desktop de cada compositor.
nombre_sesion() {
    case $1 in
        hyprland) echo Hyprland ;;
        niri) echo Niri ;;
        sway) echo Sway ;;
        mango) echo MangoWC ;;
    esac
}

trap 'printf "Error: install.sh se cortó en la línea %s. Lo hecho hasta ahí quedó; greetd solo cambia al final, cuando todo lo demás salió bien.\n" "$LINENO" >&2' ERR

# 1. Revisar.
paso "Revisando el equipo"
[[ $(id -u) != 0 ]] || corta "No corras install.sh como root: correlo con tu usuario (pide sudo cuando hace falta)."
hay pacman || corta "Este instalador es para sistemas con pacman (Arch, CachyOS…)."
COMPOSITORES=()
for par in hyprland:Hyprland niri:niri sway:sway mango:mango; do
    hay "${par#*:}" && COMPOSITORES+=("${par%%:*}")
done
((${#COMPOSITORES[@]})) || corta "No hay ningún compositor instalado: instalá Hyprland, Niri, Sway o Mango y volvé a correr install.sh."
echo "Compositores: ${COMPOSITORES[*]}"
run sudo -v || corta "Hace falta sudo para instalar Smooty."

# 2. Paquetes.
paso "Instalando lo que falta"
PACMAN=(sudo pacman -S --needed)
((YES)) && PACMAN+=(--noconfirm)
# Con rustup ya hay cargo: el paquete rust chocaría.
hay cargo || PAQUETES=(rust "${PAQUETES[@]}")
# power-profiles-daemon choca con tlp (pacman cortaría todo) y tuned-ppd ya da lo mismo: con
# cualquiera de los dos no se pide.
if pacman -Q tlp >/dev/null 2>&1; then
    aviso "Está tlp, que choca con power-profiles-daemon: no se instala, y el perfil de energía de Ajustes queda desactivado."
    sin_paquete power-profiles-daemon
elif pacman -T power-profiles-daemon >/dev/null 2>&1; then
    sin_paquete power-profiles-daemon
fi
[[ " ${COMPOSITORES[*]} " == *" mango "* ]] && PAQUETES+=("${PAQUETES_MANGO[@]}")
((GREETER)) && PAQUETES=("${PAQUETES_GREETER[@]}" "${PAQUETES[@]}")
run "${PACMAN[@]}" "${PAQUETES[@]}" || corta "pacman no pudo instalar los paquetes. No se tocó nada más."
# Quickshell: de los repos y, si no está ahí, de AUR. Si ya hay `qs` (de AUR, por
# ejemplo), no se toca.
if ! hay qs; then
    if pacman -Si quickshell >/dev/null 2>&1; then
        run "${PACMAN[@]}" quickshell || corta "pacman no pudo instalar quickshell. No se tocó greetd."
    else
        aur quickshell || corta "No se pudo instalar quickshell: no está en los repos y hace falta paru o yay para traerlo de AUR. Instalalo a mano y volvé a correr install.sh. No se tocó greetd."
    fi
fi
for letra in "${LETRAS_AUR[@]}"; do
    pacman -Q "$letra" >/dev/null 2>&1 || aur "$letra" || aviso "No se pudo instalar $letra (está en AUR): instalalo a mano para tener esa letra."
done
if pregunta "¿Instalar también los opcionales? matugen (colores con Matugen), noise-suppression-for-voice (reducción de ruido del micrófono), cava (visualizador de Música), ddcutil (brillo de monitores externos), starship (el prompt de la terminal), ollama (la IA local), gnome-keyring (el llavero para las claves de la IA en la nube), whisper-cpp (el dictado) y ffmpeg (miniaturas de los fondos animados) [s/N]" n; then
    run "${PACMAN[@]}" "${OPCIONALES[@]}" || aviso "No se pudieron instalar los opcionales: Smooty anda igual, esas opciones quedan desactivadas."
fi
HECHO+=("Paquetes instalados")

# 3. Compilar.
paso "Compilando el núcleo"
run cargo build --release --manifest-path "$REPO/core/Cargo.toml" ||
    corta "No se pudo compilar el núcleo. No se tocó nada del sistema."

# 4. Copiar a /usr/local.
paso "Copiando Smooty a /usr/local"
run sudo install -Dm755 "$TARGET/release/smooty-core" "$BIN/smooty-core"
run sudo install -Dm755 "$REPO/tools/smooty-greeter" "$BIN/smooty-greeter"
# La shell reemplaza la copia anterior entera, sin las pruebas.
run sudo mkdir -p "$SHARE"
run sudo rm -rf "$SHARE/shell.new"
run sudo cp -R "$REPO/shell" "$SHARE/shell.new"
run sudo rm -rf "$SHARE/shell.new/tests"
run sudo chmod -R u=rwX,go=rX "$SHARE/shell.new"
run sudo rm -rf "$SHARE/shell"
run sudo mv "$SHARE/shell.new" "$SHARE/shell"
HECHO+=("smooty-core y smooty-greeter en $BIN; la shell en $SHARE/shell")
if [[ -L $LINK && $(readlink "$LINK") == "$SHARE/shell" ]]; then
    :
else
    if [[ -e $LINK || -L $LINK ]]; then
        copia=$(nombre_copia "$LINK")
        run mv "$LINK" "$copia"
        COPIAS+=("$copia")
    fi
    run mkdir -p "$(dirname "$LINK")"
    run ln -s "$SHARE/shell" "$LINK"
fi
HECHO+=("$LINK apunta a $SHARE/shell")

# 5. La configuración de los compositores.
paso "Configurando los compositores"
SETUP=("$BIN/smooty-core" setup)
((YES)) && SETUP+=(--yes)
if run "${SETUP[@]}"; then
    HECHO+=("Configuración de los compositores (las copias, arriba)")
else
    aviso "Algún compositor no se pudo configurar (mirá arriba). Lo demás sigue."
fi

# 5b. Zen Browser nativo: el cargador de los colores en vivo en su carpeta, y las
# políticas (Bitwarden instalado, sin páginas de bienvenida) en /etc/zen/policies/, que Zen
# lee antes que las de su carpeta y no pisa una actualización. Las dos son de root.
# smooty-core deja los archivos en una carpeta solo de la persona y dice adónde va cada
# uno. Si algo no se puede copiar, es un aviso: lo demás sigue.
paso "Zen Browser"
zen_sistema() {
    local lista errores origen destino copia copiados=()
    if ((DRY)); then
        muestra "$BIN/smooty-core" zen-system
        return 0
    fi
    carpeta_privada
    errores=$TEMPORALES/zen-errores
    if ! lista=$("$BIN/smooty-core" zen-system 2>"$errores"); then
        aviso "No se pudo preparar Zen Browser: $(cat "$errores")"
        rm -f "$errores"
        return 0
    fi
    rm -f "$errores"
    while IFS=$'\t' read -r origen destino; do
        [[ -n $origen ]] || continue
        # Solo de la carpeta privada a una ruta del sistema: sudo nunca escribe en $HOME.
        if [[ $origen != "${XDG_RUNTIME_DIR:-}/smooty/zen/"* || $destino != /* || $destino == "$HOME"/* || $destino == *..* ]]; then
            aviso "Zen Browser: no se copió $destino"
            continue
        fi
        copia=""
        if [[ -e $destino || -L $destino ]]; then
            copia=$(nombre_copia "$destino")
            if ! run sudo cp -p "$destino" "$copia"; then
                aviso "Zen Browser: no se pudo copiar $destino (no se tocó)"
                rm -f "$origen"
                continue
            fi
            COPIAS+=("$copia")
        fi
        if run sudo install -Dm644 "$origen" "$destino"; then
            copiados+=("$destino")
        else
            aviso "Zen Browser: no se pudo copiar $destino"
        fi
        rm -f "$origen"
    done <<<"$lista"
    if ((${#copiados[@]})); then
        HECHO+=("Zen Browser (cargador de los colores, y políticas con Bitwarden y sin bienvenida): ${copiados[*]}")
    fi
}
zen_sistema

if ((!GREETER)); then
    paso "Listo"
    printf -- '- %s\n' "${HECHO[@]}"
    ((${#COPIAS[@]})) && printf 'Copias: %s\n' "${COPIAS[@]}"
    echo "La pantalla de inicio no se tocó (--no-greeter)."
    exit 0
fi

# 6. La pantalla de inicio.
paso "Pantalla de inicio"
QML=$SHARE/shell/greeter.qml
SESION=$(nombre_sesion "${COMPOSITORES[0]}")
if ((!DRY)); then
    # Antes de tocar greetd: tiene que haber respaldo y la pantalla tiene que poder
    # armarse con cada compositor.
    hay greetd || corta "Falta greetd. No se tocó la pantalla de inicio."
    hay tuigreet || corta "Falta tuigreet (greetd-tuigreet), el respaldo de la pantalla de inicio. No se tocó greetd."
    [[ -f $QML ]] || corta "Falta $QML. No se tocó greetd."
    for c in "${COMPOSITORES[@]}"; do
        if ! error=$("$BIN/smooty-core" greeter-config "$c" --qml "$QML" 2>&1 >/dev/null); then
            corta "La pantalla de inicio no se puede armar para $c: ${error:-error desconocido}. No se tocó greetd."
        fi
    done
fi
run sudo install -d -m 0755 "$DATA"
run sudo chown "$(id -un):" "$DATA"
run sudo install -d -m 0700 "$CACHE"
run sudo chown greeter:greeter "$CACHE"
run "$BIN/smooty-core" greeter-sync --wallpaper "$SHARE/shell/assets/fondos/$FONDO" --dir "$DATA" --session "$SESION" ||
    aviso "No se pudieron dejar el fondo y los colores para la pantalla de inicio: usa el tema Jacarandá hasta que abras Smooty."

# config.toml: lo cambia smooty-core (conserva el resto, [initial_session] incluida).
# La copia fechada, solo antes del primer cambio.
cambia_greetd() {
    if [[ -e $GREETD ]] && ! tiene_copia "$GREETD"; then
        copia=$(nombre_copia "$GREETD")
        run sudo cp -p "$GREETD" "$copia"
        COPIAS+=("$copia")
    fi
    # Atómico: un corte a mitad nunca deja un config.toml a medias.
    run sudo install -Dm644 "$1" "$GREETD.smooty-new"
    run sudo mv -f "$GREETD.smooty-new" "$GREETD"
}
if ((DRY)); then
    printf '  + %s\n' "$BIN/smooty-core greetd-config --command $GREETER_CMD --user greeter < $GREETD > TEMPORAL"
    cambia_greetd TEMPORAL
else
    carpeta_privada
    viejo=$TEMPORALES/config.toml.viejo
    nuevo=$TEMPORALES/config.toml
    rm -f "$viejo" "$nuevo"
    if [[ -e $GREETD ]]; then
        # La salida va a la carpeta privada, como la persona: es a propósito.
        # shellcheck disable=SC2024
        sudo cat "$GREETD" >"$viejo" || corta "No se pudo leer $GREETD. No se tocó greetd."
    else
        : >"$viejo"
    fi
    "$BIN/smooty-core" greetd-config --command "$GREETER_CMD" --user greeter <"$viejo" >"$nuevo" ||
        corta "No se pudo armar la configuración de greetd. No se tocó greetd."
    if [[ -e $GREETD ]] && cmp -s "$viejo" "$nuevo"; then
        echo "greetd ya usaba la pantalla de inicio de Smooty."
    else
        cambia_greetd "$nuevo"
    fi
    rm -f "$viejo" "$nuevo"
fi
HECHO+=("greetd arranca $GREETER_CMD (con tuigreet de respaldo)")

# 7. Otro gestor de inicio: el del alias display-manager.service y los conocidos.
CORRIA=""
DESACTIVADOS=()
GREETD_ACTIVO=1
del_alias=$(gestor_del_alias)
candidatos=()
[[ -n $del_alias ]] && candidatos+=("$del_alias")
for gestor in "${GESTORES[@]}"; do
    [[ $gestor == "$del_alias" ]] || candidatos+=("$gestor")
done
for gestor in "${candidatos[@]}"; do
    if [[ $gestor != "$del_alias" && $(systemctl is-enabled "$gestor" 2>/dev/null || true) != enabled ]]; then
        continue
    fi
    systemctl is-active --quiet "$gestor" 2>/dev/null && CORRIA=$gestor
    echo "Smooty va a usar greetd como pantalla de inicio y desactivar $gestor."
    if pregunta "¿Seguir? [S/n]" s; then
        run sudo systemctl disable "$gestor"
        DESACTIVADOS+=("$gestor")
        HECHO+=("$gestor desactivado")
    else
        aviso "Sin desactivar $gestor, greetd no puede arrancar: el equipo sigue entrando con $gestor."
        GREETD_ACTIVO=0
    fi
done
if ((GREETD_ACTIVO)); then
    run sudo systemctl enable greetd
    HECHO+=("greetd activado")
fi

# Cómo volver atrás desde una consola: se muestra y queda en restore.txt. Lo que ya
# decía (de una instalación anterior, por ejemplo el gestor que se desactivó entonces) se
# conserva, menos el arranque de greetd: se decide de nuevo con lo de esta vez.
ENCABEZADO="Cómo volver a la pantalla de inicio de antes, desde una consola (Ctrl + Alt + F2):"
ARRANCA_GREETD="sudo systemctl restart greetd"
primera=$(compgen -G "$GREETD.bak-*" | sort | head -n 1 || true)
vuelta=()
if [[ -f $VUELTA ]]; then
    while IFS= read -r renglon; do
        [[ -n $renglon && $renglon != "$ENCABEZADO" && $renglon != "$ARRANCA_GREETD" ]] && vuelta+=("$renglon")
    done <"$VUELTA"
fi
# Suma $@ a la vuelta, sin repetir.
sumar_vuelta() {
    local renglon visto
    for renglon in "$@"; do
        for visto in "${vuelta[@]}"; do
            [[ $visto == "$renglon" ]] && continue 2
        done
        vuelta+=("$renglon")
    done
}
if [[ -n $primera ]]; then
    sumar_vuelta "# La configuración de greetd de antes:" "sudo cp $(comillas "$primera") $(comillas "$GREETD")"
fi
for gestor in "${DESACTIVADOS[@]}"; do
    sumar_vuelta "# Volver a $gestor:" \
        "sudo systemctl disable greetd && sudo systemctl enable $(comillas "$gestor") && systemctl reboot"
done
# Arrancar greetd solo si es el que quedó activado y no hay que volver a otro gestor
# (eso ya apaga greetd y reinicia).
if ((GREETD_ACTIVO)) && [[ -n $primera && " ${vuelta[*]} " != *"systemctl enable"* ]]; then
    sumar_vuelta "$ARRANCA_GREETD"
fi
if ((${#vuelta[@]})) && ((!DRY)); then
    if ! { printf '%s\n' "$ENCABEZADO" "${vuelta[@]}" >"$VUELTA.tmp" &&
        chmod 644 "$VUELTA.tmp" && mv -f "$VUELTA.tmp" "$VUELTA"; }; then
        rm -f "$VUELTA.tmp"
        aviso "No se pudo escribir $VUELTA."
    fi
fi

# 8. Final.
paso "Listo"
printf -- '- %s\n' "${HECHO[@]}"
if ((${#COPIAS[@]})); then
    echo "Copias de lo que se reemplazó:"
    printf '  %s\n' "${COPIAS[@]}"
fi
if ((${#vuelta[@]})); then
    echo "Para volver a la pantalla de inicio de antes, desde una consola (queda anotado en $VUELTA):"
    printf '  %s\n' "${vuelta[@]}"
fi
((${#AVISOS[@]})) && printf 'Aviso: %s\n' "${AVISOS[@]}"
((GREETD_ACTIVO)) || exit 0

# greetd arranca después de que se cierra el gestor que corría.
ARRANQUE="systemctl restart greetd"
[[ -n $CORRIA ]] && ARRANQUE="systemctl stop $CORRIA; $ARRANQUE"
# Por SSH es como una consola, aunque haya DISPLAY.
if [[ -n ${SSH_CONNECTION:-}${SSH_TTY:-} ]]; then
    GRAFICA=0
elif [[ -n ${WAYLAND_DISPLAY:-}${DISPLAY:-} || ${XDG_SESSION_TYPE:-} == wayland || ${XDG_SESSION_TYPE:-} == x11 ]]; then
    GRAFICA=1
else
    GRAFICA=0
fi
if ((!GRAFICA)); then
    abiertas=$(sesiones_graficas)
    if [[ -n $abiertas ]] && ! pregunta "Hay una sesión gráfica abierta en este equipo (${abiertas% }): arrancar la pantalla de inicio ahora la cierra. ¿Arrancar ahora? [S/n]" s; then
        echo "Cuando quieras, desde una consola: sudo sh -c $(comillas "$ARRANQUE")"
        exit 0
    fi
    echo "Arrancando la pantalla de inicio de Smooty…"
    [[ -n $CORRIA ]] && run sudo systemctl stop "$CORRIA"
    run sudo systemctl restart greetd
    exit 0
fi
if ((YES || DRY)); then
    respuesta=s
else
    printf '¿Reiniciar ahora para entrar con la pantalla de inicio de Smooty? [S/n/c] '
    read -r respuesta || respuesta=
    respuesta=${respuesta,,}
fi
case $respuesta in
    "" | s | si | sí | y | yes)
        run systemctl reboot
        ;;
    c)
        # Cerrar la sesión: la pantalla de inicio arranca 2 s después. Solo si logind
        # conoce esta sesión; si no, nada queda programado.
        if [[ -n ${XDG_SESSION_ID:-} ]] && loginctl show-session "$XDG_SESSION_ID" -p Id --value >/dev/null 2>&1; then
            run sudo systemd-run --on-active=2 /bin/sh -c "$ARRANQUE"
            run loginctl terminate-session "$XDG_SESSION_ID"
        else
            echo "No se pudo cerrar esta sesión desde acá. Cerrala y, desde una consola:"
            echo "  sudo sh -c $(comillas "$ARRANQUE")"
        fi
        ;;
    *)
        echo "La próxima vez que arranque el equipo vas a entrar con la pantalla de inicio de Smooty."
        ;;
esac
