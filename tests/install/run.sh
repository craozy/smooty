#!/usr/bin/env bash
# Pruebas de install.sh y de tools/smooty-greeter, sin red, sin sudo y sin tocar el
# sistema: los programas de `fake/` anotan lo que se les pide en un registro, y HOME,
# /etc, /usr/local y /var cuelgan de una carpeta temporal (SMOOTY_ROOT).
#
# Uso: bash tests/install/run.sh [nombre de prueba…]
set -uo pipefail

AQUI=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO=$(cd -- "$AQUI/../.." && pwd)
FAKE=$AQUI/fake

# Los programas de verdad que usan install.sh y smooty-greeter. El PATH de las pruebas
# tiene solo estos y los de mentira: lo que esté instalado en el equipo no cuenta.
HERRAMIENTAS=(bash sh env cat date dirname basename mkdir cp rm mv ln chmod install cmp
    grep sed readlink mktemp stat tr head sort touch printf ls wc sleep timeout awk)
# Los programas de mentira que están siempre.
DE_MENTIRA=(pacman sudo systemctl cargo smooty-core paru yay loginctl systemd-run qs
    greetd tuigreet agreety localectl id)

PASAN=0
FALLAN=0
FALLA_ACTUAL=0

# Arma un caso nuevo en $T: bin/ y siguiente/ (PATH), root/ (SMOOTY_ROOT), home/, run/ y
# el registro.
nuevo_caso() {
    T=$(mktemp -d)
    mkdir -p "$T/bin" "$T/siguiente" "$T/root/etc/greetd" "$T/home" "$T/run" "$T/tmp"
    chmod 700 "$T/run"
    local h rutas
    for h in "${HERRAMIENTAS[@]}"; do
        mapfile -t rutas < <(type -ap "$h")
        ln -s "${rutas[0]}" "$T/bin/$h"
        # Si el primero envuelve a otro con el mismo nombre (un guardián de `rm`, por
        # ejemplo), el siguiente del PATH también tiene que estar.
        if ((${#rutas[@]} > 1)); then
            ln -s "${rutas[1]}" "$T/siguiente/$h"
        fi
    done
    for h in "${DE_MENTIRA[@]}"; do
        ln -s "$FAKE/$h" "$T/bin/$h"
    done
    compositor niri
    printf '[terminal]\nvt = 1\n\n[default_session]\ncommand = "agreety --cmd /bin/sh"\nuser = "greeter"\n' \
        >"$T/root/etc/greetd/config.toml"
    : >"$T/log"
}

# Instala un compositor de mentira: hyprland, niri, sway o mango.
compositor() {
    local programa=$1
    [[ $programa == hyprland ]] && programa=Hyprland
    ln -sf "$FAKE/compositor" "$T/bin/$programa"
}

# Saca un programa del PATH.
sin() { rm -f "$T/bin/$1"; }

# Corre install.sh: `instalar [VAR=valor…] -- [opciones]`. Deja la salida en $T/salida
# y el código en $CODIGO.
instalar() {
    local vars=()
    while (($#)) && [[ $1 != -- ]]; do
        vars+=("$1")
        shift
    done
    shift
    env -i PATH="$T/bin:$T/siguiente" HOME="$T/home" SMOOTY_ROOT="$T/root" CARGO_TARGET_DIR="$T/target" \
        XDG_RUNTIME_DIR="$T/run" TMPDIR="$T/tmp" FAKE_LOG="$T/log" XDG_SESSION_TYPE=tty \
        "${vars[@]}" bash "$REPO/install.sh" "$@" <"${ENTRADA:-/dev/null}" >"$T/salida" 2>&1
    CODIGO=$?
    # Ningún corte inesperado (la trampa de ERR), ni siquiera dentro de una función.
    if grep -qF "install.sh se cortó" "$T/salida"; then
        falla "se cortó: $(grep -F "install.sh se cortó" "$T/salida")"
    fi
}

# Corre smooty-greeter como lo haría greetd: `saludar [VAR=valor…]`.
saludar() {
    env -i PATH="$T/bin:$T/siguiente" SMOOTY_ROOT="$T/root" XDG_RUNTIME_DIR="$T/run" TMPDIR="$T/tmp" \
        FAKE_LOG="$T/log" "$@" sh "$REPO/tools/smooty-greeter" >"$T/salida" 2>&1
    CODIGO=$?
}

# La pantalla de inicio instalada, como la dejaría install.sh.
pantalla_instalada() {
    mkdir -p "$T/root/usr/local/share/smooty/shell" "$T/root/var/lib/smooty/greeter" \
        "$T/root/var/cache/smooty-greeter"
    : >"$T/root/usr/local/share/smooty/shell/greeter.qml"
}

falla() {
    printf '    FALLA: %s\n' "$*"
    FALLA_ACTUAL=1
}

# Que $1 (texto) esté en el registro, como línea entera.
anotado() { grep -qxF -- "$1" "$T/log" || falla "falta en el registro: $1"; }
# Que ninguna línea del registro coincida con la expresión $1.
no_anotado() {
    if grep -qE -- "$1" "$T/log"; then
        falla "no debía estar en el registro: $(grep -E -- "$1" "$T/log" | head -n 3 | tr '\n' '|')"
    fi
}
codigo() { [[ $CODIGO == "$1" ]] || falla "salió con $CODIGO y se esperaba $1"; }
dice() { grep -qF -- "$1" "$T/salida" || falla "la salida no dice: $1"; }
existe() { [[ -e $1 || -L $1 ]] || falla "no existe $1"; }
no_existe() { [[ ! -e $1 && ! -L $1 ]] || falla "no debía existir $1"; }

# Una foto de las carpetas del caso (rutas, tipos y contenido), sin el registro.
foto() {
    (cd "$T" && find root home run tmp -printf '%p %y %m\n' | sort && find root home run tmp -type f -exec sha1sum {} + | sort)
}

copias_greetd() { compgen -G "$T/root/etc/greetd/config.toml.bak-*" | wc -l; }

# --- Instalador ------------------------------------------------------------------

t_dry_run_changes_nothing() {
    local antes
    antes=$(foto)
    instalar FAKE_DM=sddm WAYLAND_DISPLAY=wayland-1 XDG_SESSION_TYPE=wayland -- --dry-run
    codigo 0
    [[ $(foto) == "$antes" ]] || falla "cambió algo en las carpetas"
    # Solo se leyó: nada de instalar, compilar, copiar ni activar.
    no_anotado '^(sudo|cargo|paru|yay|systemd-run|smooty-core) '
    no_anotado '^loginctl (terminate|kill)'
    no_anotado '^pacman -S '
    no_anotado '^systemctl (enable|disable|restart|reboot|stop)'
    no_existe "$T/root/var/lib/smooty/greeter/restore.txt"
    # Pero muestra lo que haría.
    dice "+ sudo pacman -S --needed"
    dice "+ cargo build --release"
    dice "+ sudo systemctl disable sddm"
    dice "+ sudo systemctl enable greetd"
    dice "+ systemctl reboot"
    dice "+ $T/root/usr/local/bin/smooty-core zen-system"
}

t_installs_and_switches_greetd() {
    compositor sway
    instalar -- --yes
    codigo 0
    local r=$T/root
    existe "$r/usr/local/bin/smooty-core"
    existe "$r/usr/local/bin/smooty-greeter"
    existe "$r/usr/local/share/smooty/shell/greeter.qml"
    existe "$r/usr/local/share/smooty/shell/shell.qml"
    no_existe "$r/usr/local/share/smooty/shell/tests"
    no_existe "$r/usr/local/share/smooty/shell.new"
    [[ $(readlink "$T/home/.config/quickshell/smooty") == "$r/usr/local/share/smooty/shell" ]] ||
        falla "el enlace de quickshell no apunta a la copia"
    existe "$r/var/lib/smooty/greeter"
    existe "$r/var/cache/smooty-greeter"
    [[ $(stat -c %a "$r/var/cache/smooty-greeter") == 700 ]] || falla "la carpeta de greeter no es 0700"
    anotado "sudo chown greeter:greeter $r/var/cache/smooty-greeter"
    anotado "sudo chown persona: $r/var/lib/smooty/greeter"
    # Los paquetes, con libpulse y glib2; sin rust (ya hay cargo) ni los de Mango.
    grep -q '^sudo pacman -S --needed --noconfirm .* libpulse glib2 ' "$T/log" || falla "faltan libpulse y glib2"
    # El portal que les dice a las apps si el sistema está en modo claro u oscuro.
    grep -q '^sudo pacman -S --needed --noconfirm .* xdg-desktop-portal-gtk ' "$T/log" || falla "falta xdg-desktop-portal-gtk"
    # Los fondos animados: QtMultimedia para reproducirlos (ffmpeg, para sus miniaturas, es opcional).
    grep -q '^sudo pacman -S --needed --noconfirm .* qt6-multimedia ' "$T/log" || falla "falta qt6-multimedia"
    # Las actualizaciones de la barra: `checkupdates` y el fakeroot que usa.
    grep -q '^sudo pacman -S --needed --noconfirm .* pacman-contrib fakeroot ' "$T/log" || falla "faltan pacman-contrib y fakeroot"
    no_anotado '^sudo pacman -S .* (rust|wlr-randr) '
    grep -q '^sudo pacman -S --needed --noconfirm greetd greetd-tuigreet .* diffutils ' "$T/log" || falla "faltan greetd y diffutils"
    anotado "sudo pacman -S --needed --noconfirm matugen noise-suppression-for-voice cava ddcutil starship ollama gnome-keyring whisper-cpp ffmpeg"
    # El llavero para las claves de la IA y `wtype` para escribir lo dictado.
    grep -q '^sudo pacman -S --needed --noconfirm .* libsecret wtype ' "$T/log" || falla "faltan libsecret y wtype"
    anotado "cargo build --release --manifest-path $REPO/core/Cargo.toml"
    anotado "smooty-core setup --yes"
    # La pantalla se puede armar con cada compositor instalado (no se escribe nada).
    anotado "smooty-core greeter-config niri --qml $r/usr/local/share/smooty/shell/greeter.qml"
    anotado "smooty-core greeter-config sway --qml $r/usr/local/share/smooty/shell/greeter.qml"
    no_existe "$r/usr/local/share/smooty/greeter"
    anotado "smooty-core greeter-sync --wallpaper $r/usr/local/share/smooty/shell/assets/fondos/cordillera.jpg --dir $r/var/lib/smooty/greeter --session Niri"
    grep -qxF 'command = "/usr/local/bin/smooty-greeter"' "$r/etc/greetd/config.toml" || falla "greetd no arranca smooty-greeter"
    grep -qxF 'vt = 1' "$r/etc/greetd/config.toml" || falla "se perdió el vt"
    anotado "sudo systemctl enable greetd"
    # El temporal que copió sudo estaba en la carpeta privada y no quedó.
    anotado "sudo install -Dm644 $T/run/smooty/install/config.toml $r/etc/greetd/config.toml.smooty-new"
    anotado "sudo mv -f $r/etc/greetd/config.toml.smooty-new $r/etc/greetd/config.toml"
    no_existe "$r/etc/greetd/config.toml.smooty-new"
    # Nada con sudo toca la carpeta de la persona.
    no_anotado "^sudo .*$T/home"
    no_existe "$T/run/smooty/install/config.toml"
    [[ $(stat -c %a "$T/run/smooty/install") == 700 ]] || falla "la carpeta privada no es 0700"
    dice "Para volver a la pantalla de inicio de antes, desde una consola"
    local copia
    copia="$r/etc/greetd/config.toml.bak-$(date +%F)"
    dice "sudo cp '$copia' '$r/etc/greetd/config.toml'"
    grep -qxF "sudo cp '$copia' '$r/etc/greetd/config.toml'" "$r/var/lib/smooty/greeter/restore.txt" ||
        falla "restore.txt no dice cómo volver"
    [[ $(stat -c %a "$r/var/lib/smooty/greeter/restore.txt") == 644 ]] || falla "restore.txt no se puede leer"
}

# El README nombra en el paso 2 cada paquete que instala o que ofrece install.sh, y la
# pregunta por los opcionales los nombra a todos.
t_readme_and_question_name_every_package() {
    : >"$T/salida"
    local PAQUETES=() OPCIONALES=() paquete paso2 pregunta
    eval "$(awk '/^(PAQUETES|OPCIONALES)=\(/,/\)/' "$REPO/install.sh")"
    ((${#PAQUETES[@]} > 10 && ${#OPCIONALES[@]} > 3)) || falla "no se leyeron los paquetes de install.sh"
    paso2=$(awk '/^2\. \*\*Instala lo que falta\*\*/,/^3\. /' "$REPO/README.md")
    for paquete in "${PAQUETES[@]}" "${OPCIONALES[@]}"; do
        grep -qF -- "\`$paquete\`" <<<"$paso2" || falla "el paso 2 del README no nombra $paquete"
    done
    pregunta=$(grep -F '¿Instalar también los opcionales?' "$REPO/install.sh")
    for paquete in "${OPCIONALES[@]}"; do
        grep -qF -- " $paquete (" <<<"$pregunta" || falla "la pregunta por los opcionales no nombra $paquete"
    done
}

t_zen_gets_loader_and_policies() {
    local zen=$T/root/opt/zen-browser-bin etc=$T/root/etc/zen/policies hoy
    hoy=$(date +%F)
    mkdir -p "$zen" "$etc"
    echo viejo >"$etc/policies.json"
    instalar FAKE_ZEN_DIR="$zen" -- --yes
    codigo 0
    anotado "smooty-core zen-system"
    # Lo que había se copia antes, con sudo (la carpeta es de root).
    anotado "sudo cp -p $etc/policies.json $etc/policies.json.bak-$hoy"
    [[ $(cat "$etc/policies.json.bak-$hoy") == viejo ]] || falla "la copia no tiene lo de antes"
    local tmp=$T/run/smooty/zen
    anotado "sudo install -Dm644 $tmp/config.js $zen/config.js"
    anotado "sudo install -Dm644 $tmp/config-prefs.js $zen/defaults/pref/config-prefs.js"
    anotado "sudo install -Dm644 $tmp/policies.json $etc/policies.json"
    [[ $(cat "$etc/policies.json") == "nuevo policies.json" ]] || falla "no quedó policies.json"
    [[ $(cat "$zen/defaults/pref/config-prefs.js") == "nuevo config-prefs.js" ]] || falla "no quedó config-prefs.js"
    # Sin copia de lo que no existía, y sin temporales.
    no_anotado "^sudo cp -p $zen/config.js "
    no_existe "$tmp/policies.json"
    no_anotado "^sudo .*$T/home"
    dice "Zen Browser (cargador de los colores, y políticas con Bitwarden y sin bienvenida): $zen/config.js $zen/defaults/pref/config-prefs.js $etc/policies.json"
}

t_zen_nothing_without_zen() {
    instalar -- --yes
    codigo 0
    anotado "smooty-core zen-system"
    no_anotado '^sudo (install|cp) .*(config\.js|policies\.json)'
}

t_zen_failure_is_a_warning() {
    instalar FAKE_ZEN_FAIL=1 -- --yes
    codigo 0
    dice "Aviso: No se pudo preparar Zen Browser: No se tocaron las políticas de Zen (policies.json): no se entiende"
    anotado "sudo systemctl enable greetd"
}

# Si sudo no puede copiar un archivo, es un aviso: lo demás sigue.
t_zen_copy_failure_is_a_warning() {
    local zen=$T/root/opt/zen-browser-bin
    mkdir -p "$zen"
    echo viejo >"$zen/config.js"
    instalar FAKE_ZEN_DIR="$zen" FAKE_SUDO_FAIL='^(cp -p|install -Dm644) .*/config\.js' -- --yes
    codigo 0
    dice "Aviso: Zen Browser: no se pudo copiar $zen/config.js"
    [[ $(cat "$zen/config.js") == viejo ]] || falla "se tocó config.js"
    anotado "sudo install -Dm644 $T/run/smooty/zen/policies.json $T/root/etc/zen/policies/policies.json"
    no_existe "$T/run/smooty/zen/config.js"
    anotado "sudo systemctl enable greetd"
}

# Los temporales de este paso van en la carpeta privada, no en la temporal compartida.
t_zen_does_not_use_the_shared_tmp() {
    # Una TMPDIR que no sirve: si el paso la usara, mktemp fallaría.
    rm -rf "$T/tmp"
    : >"$T/tmp"
    instalar FAKE_ZEN_FAIL=1 -- --yes
    rm -f "$T/tmp"
    mkdir "$T/tmp"
    codigo 0
    dice "Aviso: No se pudo preparar Zen Browser"
}

t_zen_never_copies_into_home() {
    local zen=$T/root/opt/zen-browser-bin
    mkdir -p "$zen"
    instalar FAKE_ZEN_DIR="$zen" FAKE_ZEN_DEST="$T/home/.zen" -- --yes
    codigo 0
    no_anotado "^sudo .*$T/home"
    no_existe "$T/home/.zen/config.js"
    dice "Aviso: Zen Browser: no se copió $T/home/.zen/config.js"
    # Lo demás sí.
    anotado "sudo install -Dm644 $T/run/smooty/zen/policies.json $T/root/etc/zen/policies/policies.json"
}

# El perfil de energía: power-profiles-daemon va con los necesarios, salvo que esté tlp (chocan
# y pacman cortaría todo) o algo que ya lo da (tuned-ppd).
t_power_profiles_daemon() {
    instalar -- --yes
    codigo 0
    grep -q '^sudo pacman -S --needed --noconfirm .* fakeroot power-profiles-daemon ' "$T/log" ||
        falla "falta power-profiles-daemon"
}

t_power_profiles_daemon_not_with_tlp() {
    instalar FAKE_INSTALLED=tlp -- --yes
    codigo 0
    no_anotado '^sudo pacman -S .*power-profiles-daemon'
    grep -q '^sudo pacman -S --needed --noconfirm .* fakeroot ttf-jetbrains-mono ' "$T/log" ||
        falla "faltan los demás paquetes"
    dice "Aviso: Está tlp, que choca con power-profiles-daemon: no se instala"
}

t_power_profiles_daemon_already_provided() {
    instalar FAKE_PROVIDED=power-profiles-daemon -- --yes
    codigo 0
    no_anotado '^sudo pacman -S .*power-profiles-daemon'
    if grep -qF "power-profiles-daemon" "$T/salida"; then
        falla "avisó sin motivo: $(grep -F power-profiles-daemon "$T/salida")"
    fi
}

t_mango_brings_its_packages() {
    sin niri
    compositor mango
    instalar -- --yes
    codigo 0
    grep -q '^sudo pacman -S --needed --noconfirm .* wlr-randr wlopm$' "$T/log" || falla "faltan wlr-randr y wlopm"
    anotado "smooty-core greeter-sync --wallpaper $T/root/usr/local/share/smooty/shell/assets/fondos/cordillera.jpg --dir $T/root/var/lib/smooty/greeter --session MangoWC"
}

t_refuses_root() {
    sin id
    cat >"$T/bin/id" <<'FIN'
#!/bin/sh
echo 0
FIN
    chmod +x "$T/bin/id"
    instalar -- --yes
    codigo 1
    dice "No corras install.sh como root"
    no_anotado '^(sudo|pacman|cargo) '
}

t_needs_a_compositor() {
    sin niri
    instalar -- --yes
    codigo 1
    dice "No hay ningún compositor instalado"
    no_anotado '^(sudo|pacman|cargo) '
}

t_stops_before_greetd_if_build_fails() {
    local antes
    antes=$(cat "$T/root/etc/greetd/config.toml")
    instalar FAKE_CARGO_FAIL=1 -- --yes
    codigo 1
    dice "No se pudo compilar el núcleo. No se tocó nada del sistema."
    [[ $(cat "$T/root/etc/greetd/config.toml") == "$antes" ]] || falla "cambió config.toml"
    [[ $(copias_greetd) == 0 ]] || falla "hizo una copia de config.toml"
    no_existe "$T/root/usr/local/bin/smooty-core"
    no_existe "$T/home/.config/quickshell/smooty"
    no_anotado '^smooty-core '
    no_anotado '^(sudo )?systemctl (enable|disable|restart|reboot)'
}

t_quickshell_from_aur_when_not_in_repos() {
    sin qs
    instalar FAKE_NOT_IN_REPOS=quickshell -- --yes
    codigo 0
    anotado "pacman -Si quickshell"
    anotado "paru -S --needed --noconfirm quickshell"
    no_anotado '^sudo pacman -S .*quickshell'
}

t_quickshell_from_repos() {
    sin qs
    instalar -- --yes
    codigo 0
    anotado "sudo pacman -S --needed --noconfirm quickshell"
    no_anotado '^(paru|yay) .*quickshell'
}

t_stops_without_quickshell() {
    sin qs
    sin paru
    sin yay
    instalar FAKE_NOT_IN_REPOS=quickshell -- --yes
    codigo 1
    dice "No se pudo instalar quickshell"
    dice "No se tocó greetd."
    grep -qxF 'command = "agreety --cmd /bin/sh"' "$T/root/etc/greetd/config.toml" || falla "cambió config.toml"
    no_anotado '^cargo '
    no_anotado '^(sudo )?systemctl (enable|disable|restart|reboot)'
}

t_stops_when_greeter_config_fails() {
    instalar FAKE_GREETER_CONFIG_FAIL=1 -- --yes
    codigo 1
    dice "La pantalla de inicio no se puede armar para niri: La ruta del QML tiene que ser absoluta. No se tocó greetd."
    grep -qxF 'command = "agreety --cmd /bin/sh"' "$T/root/etc/greetd/config.toml" || falla "cambió config.toml"
    no_anotado '^(sudo )?systemctl (enable|disable|restart|reboot)'
}

t_stops_without_tuigreet() {
    sin tuigreet
    instalar -- --yes
    codigo 1
    dice "Falta tuigreet"
    grep -qxF 'command = "agreety --cmd /bin/sh"' "$T/root/etc/greetd/config.toml" || falla "cambió config.toml"
}

t_greetd_config_backed_up_once() {
    local antes
    antes=$(cat "$T/root/etc/greetd/config.toml")
    instalar -- --yes
    codigo 0
    instalar -- --yes
    codigo 0
    dice "greetd ya usaba la pantalla de inicio de Smooty."
    # Alguien lo cambió después: se vuelve a escribir, pero la copia es la del principio.
    echo "# un cambio" >>"$T/root/etc/greetd/config.toml"
    instalar -- --yes
    codigo 0
    [[ $(copias_greetd) == 1 ]] || falla "hay $(copias_greetd) copias de config.toml"
    local copia
    copia=$(compgen -G "$T/root/etc/greetd/config.toml.bak-*")
    [[ $copia == "$T/root/etc/greetd/config.toml.bak-$(date +%F)" ]] || falla "la copia se llama $copia"
    [[ $(cat "$copia") == "$antes" ]] || falla "la copia no tiene lo de antes"
    [[ $(grep -c '^sudo mv -f .*config.toml.smooty-new' "$T/log") == 2 ]] || falla "no escribió config.toml dos veces"
}

t_quickshell_link_is_backed_up() {
    mkdir -p "$T/home/.config/quickshell/smooty"
    echo mío >"$T/home/.config/quickshell/smooty/shell.qml"
    instalar -- --yes
    codigo 0
    local copia
    copia=$T/home/.config/quickshell/smooty.bak-$(date +%F)
    [[ $(cat "$copia/shell.qml") == mío ]] || falla "no quedó la copia de lo que había"
    [[ -L $T/home/.config/quickshell/smooty ]] || falla "no quedó el enlace"
    dice "$copia"
}

# El número de la primera línea del registro igual a $1.
linea() { grep -nxF -- "$1" "$T/log" | head -n 1 | cut -d: -f1; }

t_other_dm_is_disabled() {
    instalar FAKE_DM=sddm -- --yes
    codigo 0
    dice "Smooty va a usar greetd como pantalla de inicio y desactivar sddm."
    anotado "sudo systemctl disable sddm"
    anotado "sudo systemctl enable greetd"
    (($(linea "sudo systemctl disable sddm") < $(linea "sudo systemctl enable greetd"))) ||
        falla "activó greetd antes de desactivar sddm"
    # Cómo volver a sddm, en la salida y en restore.txt.
    local vuelta="sudo systemctl disable greetd && sudo systemctl enable 'sddm' && systemctl reboot"
    dice "$vuelta"
    dice "sudo cp '$T/root/etc/greetd/config.toml.bak-$(date +%F)' '$T/root/etc/greetd/config.toml'"
    grep -qxF "$vuelta" "$T/root/var/lib/smooty/greeter/restore.txt" || falla "restore.txt no dice cómo volver a sddm"
    # Otra instalación después (sddm ya desactivado): no se olvida cómo volver a sddm.
    instalar -- --yes
    codigo 0
    dice "$vuelta"
    grep -qxF "$vuelta" "$T/root/var/lib/smooty/greeter/restore.txt" || falla "restore.txt se olvidó de sddm"
    [[ $(grep -cxF "$vuelta" "$T/root/var/lib/smooty/greeter/restore.txt") == 1 ]] || falla "restore.txt repite líneas"
    # Desde la consola: se cierra sddm y arranca greetd.
    anotado "sudo systemctl stop sddm"
    anotado "sudo systemctl restart greetd"
}

t_dm_from_the_alias() {
    # Un gestor que no está en la lista, pero es el que activa display-manager.service.
    mkdir -p "$T/root/etc/systemd/system"
    ln -s /usr/lib/systemd/system/lxdm.service "$T/root/etc/systemd/system/display-manager.service"
    instalar -- --yes
    codigo 0
    anotado "sudo systemctl disable lxdm"
    anotado "sudo systemctl enable greetd"
    dice "sudo systemctl enable 'lxdm'"
}

t_ly_instance_is_found() {
    instalar FAKE_DM=ly@tty2 -- --yes
    codigo 0
    anotado "sudo systemctl disable ly@tty2"
}

t_greetd_alias_is_not_disabled() {
    mkdir -p "$T/root/etc/systemd/system"
    ln -s /usr/lib/systemd/system/greetd.service "$T/root/etc/systemd/system/display-manager.service"
    instalar -- --yes
    codigo 0
    no_anotado '^sudo systemctl disable'
    anotado "sudo systemctl enable greetd"
}

t_other_dm_kept_when_the_answer_is_no() {
    printf 'n\nn\n' >"$T/respuestas"
    ENTRADA=$T/respuestas instalar FAKE_DM=sddm --
    codigo 0
    no_anotado '^sudo systemctl (disable|enable|restart)'
    dice "el equipo sigue entrando con sddm"
}

t_restore_has_no_restart_when_greetd_is_not_active() {
    printf 'n\nn\n' >"$T/respuestas"
    ENTRADA=$T/respuestas instalar FAKE_DM=sddm --
    codigo 0
    local vuelta=$T/root/var/lib/smooty/greeter/restore.txt
    # greetd no quedó activado: arrancarlo correría al lado de sddm.
    grep -qxF "sudo cp '$T/root/etc/greetd/config.toml.bak-$(date +%F)' '$T/root/etc/greetd/config.toml'" "$vuelta" ||
        falla "restore.txt no dice cómo volver a la configuración de greetd"
    if grep -qF "restart greetd" "$vuelta"; then falla "restore.txt dice que se arranque greetd"; fi
}

t_restore_drops_old_restart_lines() {
    local vuelta=$T/root/var/lib/smooty/greeter/restore.txt
    # Primero sin otro gestor: volver es devolver la configuración y arrancar greetd.
    instalar -- --yes
    codigo 0
    grep -qxF "sudo systemctl restart greetd" "$vuelta" || falla "restore.txt no arranca greetd"
    # Después aparece sddm y se desactiva: volver es a sddm, no arrancar greetd.
    instalar FAKE_DM=sddm -- --yes
    codigo 0
    grep -qxF "sudo systemctl disable greetd && sudo systemctl enable 'sddm' && systemctl reboot" "$vuelta" ||
        falla "restore.txt no dice cómo volver a sddm"
    if grep -qF "restart greetd" "$vuelta"; then falla "restore.txt se contradice: $(tr '\n' '|' <"$vuelta")"; fi
    if grep -qF "restart greetd" <(sed -n '/^Para volver/,$p' "$T/salida"); then
        falla "la salida se contradice"
    fi
}

t_restore_drops_restart_when_greetd_stays_off() {
    local vuelta=$T/root/var/lib/smooty/greeter/restore.txt
    instalar -- --yes
    codigo 0
    printf 'n\nn\n' >"$T/respuestas"
    ENTRADA=$T/respuestas instalar FAKE_DM=sddm --
    codigo 0
    if grep -qF "restart greetd" "$vuelta"; then falla "restore.txt dice que se arranque greetd"; fi
}

t_console_ignores_the_greeter_session_of_a_dm() {
    # La sesión de la pantalla de inicio de sddm (Class=greeter) no es de nadie: no se
    # pregunta, se arranca enseguida (la tercera respuesta, "n", no se llega a leer).
    printf 'n\ns\nn\n' >"$T/respuestas"
    ENTRADA=$T/respuestas instalar FAKE_DM=sddm FAKE_SESSIONS="c1:x11:greeter" --
    codigo 0
    if grep -qF "Hay una sesión gráfica abierta" "$T/salida"; then falla "contó la sesión de la pantalla de inicio"; fi
    anotado "sudo systemctl restart greetd"
}

t_tty_starts_greetd_now() {
    instalar -- --yes
    codigo 0
    anotado "sudo systemctl restart greetd"
    no_anotado '^systemctl reboot'
    no_anotado '^sudo systemctl stop'
    dice "Arrancando la pantalla de inicio de Smooty…"
}

t_console_asks_when_a_graphical_session_is_open() {
    # Opcionales: no; sddm: sí; arrancar ahora (hay una sesión gráfica): no.
    printf 'n\ns\nn\n' >"$T/respuestas"
    ENTRADA=$T/respuestas instalar FAKE_DM=sddm FAKE_SESSIONS="2:tty 3:wayland" --
    codigo 0
    dice "Hay una sesión gráfica abierta en este equipo (3): arrancar la pantalla de inicio ahora la cierra. ¿Arrancar ahora? [S/n]"
    dice "Cuando quieras, desde una consola: sudo sh -c 'systemctl stop sddm; systemctl restart greetd'"
    no_anotado '^sudo systemctl (stop|restart)'
    # Sin responder (Enter), sí.
    printf 'n\ns\n\n' >"$T/respuestas"
    : >"$T/log"
    ENTRADA=$T/respuestas instalar FAKE_DM=sddm FAKE_SESSIONS="3:x11" --
    codigo 0
    anotado "sudo systemctl stop sddm"
    anotado "sudo systemctl restart greetd"
}

t_ssh_is_a_console() {
    instalar SSH_CONNECTION="10.0.0.2 5555 10.0.0.1 22" DISPLAY=localhost:10.0 XDG_SESSION_TYPE=tty -- --yes
    codigo 0
    anotado "sudo systemctl restart greetd"
    no_anotado '^systemctl reboot'
}

t_x11_is_graphical() {
    instalar DISPLAY=:0 XDG_SESSION_TYPE=x11 -- --yes
    codigo 0
    anotado "systemctl reboot"
    no_anotado '^sudo systemctl restart'
}

t_graphical_session_asks_and_reboots_with_yes() {
    instalar WAYLAND_DISPLAY=wayland-1 XDG_SESSION_TYPE=wayland -- --yes
    codigo 0
    anotado "systemctl reboot"
    no_anotado '^sudo systemctl restart greetd'
    # Sin --yes, pregunta: "s" reinicia.
    : >"$T/log"
    printf 'n\ns\n' >"$T/respuestas"
    ENTRADA=$T/respuestas instalar WAYLAND_DISPLAY=wayland-1 XDG_SESSION_TYPE=wayland --
    codigo 0
    dice "¿Reiniciar ahora para entrar con la pantalla de inicio de Smooty? [S/n/c]"
    anotado "systemctl reboot"
}

t_graphical_session_can_log_out() {
    # Opcionales: no; desactivar sddm: sí; reiniciar: cerrar la sesión.
    printf 'n\ns\nc\n' >"$T/respuestas"
    ENTRADA=$T/respuestas instalar FAKE_DM=sddm FAKE_SESSIONS=7:wayland WAYLAND_DISPLAY=wayland-1 XDG_SESSION_TYPE=wayland XDG_SESSION_ID=7 --
    codigo 0
    anotado "sudo systemd-run --on-active=2 /bin/sh -c systemctl stop sddm; systemctl restart greetd"
    anotado "loginctl terminate-session 7"
    no_anotado '^systemctl reboot'
}

t_log_out_without_a_known_session_only_explains() {
    printf 'n\nc\n' >"$T/respuestas"
    ENTRADA=$T/respuestas instalar WAYLAND_DISPLAY=wayland-1 XDG_SESSION_TYPE=wayland XDG_SESSION_ID=9 --
    codigo 0
    no_anotado '^sudo systemd-run'
    no_anotado '^loginctl terminate'
    dice "No se pudo cerrar esta sesión desde acá. Cerrala y, desde una consola:"
    dice "  sudo sh -c 'systemctl restart greetd'"
}

t_no_greeter_leaves_greetd() {
    instalar FAKE_DM=sddm -- --yes --no-greeter
    codigo 0
    grep -qxF 'command = "agreety --cmd /bin/sh"' "$T/root/etc/greetd/config.toml" || falla "cambió config.toml"
    [[ $(copias_greetd) == 0 ]] || falla "hizo una copia de config.toml"
    no_anotado '^smooty-core greeter'
    no_anotado 'systemctl (enable|disable|restart|reboot)'
    no_anotado '^sudo pacman -S .*greetd'
    anotado "smooty-core setup --yes"
}

# --- smooty-greeter --------------------------------------------------------------

t_greeter_falls_back_to_tuigreet() {
    pantalla_instalada
    sin qs
    saludar
    anotado "tuigreet --time --remember --remember-session"
    dice "falta qs"
    no_anotado '^niri '
}

t_greeter_falls_back_when_host_dies_fast() {
    pantalla_instalada
    saludar FAKE_EXIT=1
    anotado "niri -c $T/run/smooty-greeter.kdl"
    anotado "tuigreet --time --remember --remember-session"
    dice "niri salió enseguida (código 1)"
}

t_greeter_falls_back_when_qs_fails() {
    pantalla_instalada
    # Si qs no arranca, la línea de arranque cierra el compositor, que sale bien
    # enseguida pero sin que se haya iniciado una sesión.
    saludar FAKE_EXIT=0
    anotado "niri -c $T/run/smooty-greeter.kdl"
    anotado "tuigreet --time --remember --remember-session"
    dice "niri salió enseguida (código 0)"
}

t_greeter_exits_after_a_session_starts() {
    pantalla_instalada
    # Lo que quedó de antes no cuenta: se borra al empezar.
    : >"$T/root/var/cache/smooty-greeter/launched"
    saludar FAKE_EXIT=1
    anotado "tuigreet --time --remember --remember-session"
    : >"$T/log"
    saludar FAKE_LAUNCH=1 FAKE_EXIT=0
    codigo 0
    no_anotado '^tuigreet'
}

t_greeter_uses_host_and_layout() {
    pantalla_instalada
    compositor sway
    echo sway >"$T/root/var/lib/smooty/greeter/host"
    printf '{\n  "version": 1,\n  "layout": "us,es"\n}\n' >"$T/root/var/lib/smooty/greeter/greeter.json"
    saludar FAKE_LAUNCH=1
    anotado "smooty-core greeter-config sway --layout us,es --qml $T/root/usr/local/share/smooty/shell/greeter.qml"
    anotado "sway -c $T/run/smooty-greeter.conf"
    [[ $(cat "$T/log.config") == $'# Generado por Smooty.\nhost sway' ]] || falla "la configuración no es la de smooty-core"
}

t_greeter_tries_the_others_in_order() {
    pantalla_instalada
    compositor mango
    echo hyprland >"$T/root/var/lib/smooty/greeter/host"
    printf '{\n  "layout": ""\n}\n' >"$T/root/var/lib/smooty/greeter/greeter.json"
    saludar FAKE_LAUNCH=1
    # Sin Hyprland, el primero de los demás; sin layout, el del sistema.
    anotado "smooty-core greeter-config niri --layout latam --qml $T/root/usr/local/share/smooty/shell/greeter.qml"
    anotado "niri -c $T/run/smooty-greeter.kdl"
}

t_greeter_ignores_an_unset_layout() {
    pantalla_instalada
    # Sin teclado de X11, localectl dice "(unset)" o "n/a": no es un teclado.
    local nada
    for nada in "(unset)" n/a; do
        : >"$T/log"
        saludar FAKE_LAUNCH=1 "FAKE_LAYOUT=$nada"
        no_anotado '^smooty-core greeter-config .*(unset|n/a)'
        anotado "niri -c $T/run/smooty-greeter.kdl"
    done
}

t_greeter_mango_config_is_never_toml() {
    pantalla_instalada
    sin niri
    compositor mango
    saludar FAKE_LAUNCH=1
    anotado "mango -c $T/run/smooty-greeter.conf"
}

t_greeter_lua_for_hyprland_lua() {
    pantalla_instalada
    compositor hyprland
    saludar FAKE_LAUNCH=1 FAKE_HOST_LUA=1
    anotado "Hyprland -c $T/run/smooty-greeter.lua"
}

t_greeter_checks_the_config_first() {
    pantalla_instalada
    local c conf
    for c in hyprland niri sway mango; do
        compositor "$c"
    done
    for c in hyprland niri sway mango; do
        : >"$T/log"
        echo "$c" >"$T/root/var/lib/smooty/greeter/host"
        saludar FAKE_LAUNCH=1
        codigo 0
        case $c in
            hyprland) conf=$T/run/smooty-greeter.conf ;;
            niri) conf=$T/run/smooty-greeter.kdl ;;
            *) conf=$T/run/smooty-greeter.conf ;;
        esac
        local revision lanza
        case $c in
            hyprland) revision="Hyprland --verify-config -c $conf" lanza="Hyprland -c $conf" ;;
            niri) revision="niri validate -c $conf" lanza="niri -c $conf" ;;
            sway) revision="sway -C -c $conf" lanza="sway -c $conf" ;;
            mango) revision="mango -c $conf -p" lanza="mango -c $conf" ;;
        esac
        # Primero la revisión y después el compositor.
        [[ $(grep -vF -e smooty-core "$T/log") == "$revision"$'\n'"$lanza" ]] ||
            falla "$c: $(tr '\n' '|' <"$T/log")"
    done
}

t_greeter_falls_back_when_config_is_rejected() {
    pantalla_instalada
    saludar FAKE_CHECK_EXIT=1
    anotado "niri validate -c $T/run/smooty-greeter.kdl"
    no_anotado "^niri -c "
    anotado "tuigreet --time --remember --remember-session"
    dice "niri rechaza la configuración de la pantalla de inicio; se abre tuigreet."
}

t_greeter_falls_back_when_greeter_never_shows() {
    pantalla_instalada
    local antes
    antes=$(date +%s)
    saludar FAKE_NO_READY=1 FAKE_HANG=1 SMOOTY_GREETER_ESPERA=2
    anotado "niri -c $T/run/smooty-greeter.kdl"
    anotado "tuigreet --time --remember --remember-session"
    dice "niri arrancó pero la pantalla de inicio no apareció en 2 s"
    (($(date +%s) - antes < 10)) || falla "no cerró el compositor a tiempo"
}

t_greeter_waits_once_ready() {
    pantalla_instalada
    # La pantalla apareció: aunque nadie entre durante un rato, no se la cierra.
    saludar SMOOTY_GREETER_ESPERA=1 FAKE_SLEEP=3 FAKE_LAUNCH=1 FAKE_EXIT=0
    codigo 0
    no_anotado '^tuigreet'
}

t_greeter_falls_back_when_host_exits_late_without_ready() {
    pantalla_instalada
    # qs tarda en fallar (más que el plazo de "salió enseguida") y la pantalla nunca
    # apareció: no se vuelve a abrir lo mismo, se abre tuigreet.
    saludar SMOOTY_GREETER_RAPIDO=1 SMOOTY_GREETER_ESPERA=10 FAKE_NO_READY=1 FAKE_SLEEP=2 FAKE_EXIT=0
    anotado "niri -c $T/run/smooty-greeter.kdl"
    anotado "tuigreet --time --remember --remember-session"
    dice "niri salió sin mostrar la pantalla de inicio (código 0)"
}

t_greeter_falls_back_after_repeated_failures() {
    pantalla_instalada
    local fallos=$T/root/var/cache/smooty-greeter/fallos
    # La pantalla aparece pero se cae: la primera vez greetd la vuelve a abrir.
    saludar SMOOTY_GREETER_RAPIDO=0 FAKE_EXIT=0
    codigo 0
    no_anotado '^tuigreet'
    [[ $(cat "$fallos" 2>/dev/null) == 1 ]] || falla "no anotó la primera falla"
    # La segunda seguida: tuigreet, y la cuenta vuelve a empezar.
    saludar SMOOTY_GREETER_RAPIDO=0 FAKE_EXIT=0
    anotado "tuigreet --time --remember --remember-session"
    dice "la pantalla de inicio se cerró 2 veces seguidas"
    no_existe "$fallos"
}

t_greeter_launch_resets_the_failures() {
    pantalla_instalada
    local fallos=$T/root/var/cache/smooty-greeter/fallos
    saludar SMOOTY_GREETER_RAPIDO=0 FAKE_EXIT=0
    saludar SMOOTY_GREETER_RAPIDO=0 FAKE_LAUNCH=1 FAKE_EXIT=0
    codigo 0
    no_existe "$fallos"
    # Una falla después de una sesión iniciada es la primera, no la segunda.
    saludar SMOOTY_GREETER_RAPIDO=0 FAKE_EXIT=0
    codigo 0
    no_anotado '^tuigreet'
}

t_greeter_falls_back_when_failures_cannot_be_counted() {
    pantalla_instalada
    # Sin poder anotar la falla, no hay cómo cortar un bucle: tuigreet.
    mkdir "$T/root/var/cache/smooty-greeter/fallos"
    saludar SMOOTY_GREETER_RAPIDO=0 FAKE_EXIT=0
    anotado "tuigreet --time --remember --remember-session"
}

t_greeter_falls_back_when_config_fails() {
    pantalla_instalada
    saludar FAKE_GREETER_CONFIG_FAIL=1
    anotado "tuigreet --time --remember --remember-session"
    no_anotado '^niri '
}

t_greeter_falls_back_without_compositor() {
    pantalla_instalada
    sin niri
    saludar
    anotado "tuigreet --time --remember --remember-session"
    dice "no hay ningún compositor instalado"
}

t_greeter_uses_agreety_without_tuigreet() {
    pantalla_instalada
    sin qs
    sin tuigreet
    saludar
    anotado "agreety --cmd /bin/sh"
    dice "falta qs (Quickshell); no está tuigreet: se abre agreety."
}

# --- Correr ---------------------------------------------------------------------

pruebas=("$@")
if ((${#pruebas[@]} == 0)); then
    mapfile -t pruebas < <(declare -F | awk '{print $3}' | grep '^t_' | sed 's/^t_//')
fi
for prueba in "${pruebas[@]}"; do
    nuevo_caso
    FALLA_ACTUAL=0
    "t_$prueba"
    if ((FALLA_ACTUAL)); then
        printf 'FALLA %s\n' "$prueba"
        sed 's/^/    | /' "$T/salida" | tail -n 15
        FALLAN=$((FALLAN + 1))
    else
        printf 'ok    %s\n' "$prueba"
        PASAN=$((PASAN + 1))
    fi
    # Con GUARDAR=1, el caso queda para mirarlo.
    if [[ -n ${GUARDAR:-} ]]; then
        echo "    caso en $T"
    else
        rm -rf "$T"
    fi
done
printf '\n%d pasan, %d fallan\n' "$PASAN" "$FALLAN"
((FALLAN == 0))
