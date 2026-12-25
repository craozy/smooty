# El prompt de Smooty para bash y zsh. Smooty lo vuelve a escribir; al apagarlo en
# Ajustes → Terminal, lo borra.
case $- in *i*) ;; *) return 0 ;; esac

# La ayuda de la IA: «? <lo que querés hacer>» propone un comando y pregunta antes de
# correrlo. Nunca lo corre sin un sí.
_smooty_pregunta() {
    if [ $# -eq 0 ]; then
        printf '%s\n' 'Escribí: ? <lo que querés hacer>' >&2
        return 2
    fi
    local _smooty_cmd _smooty_si _smooty_sh=bash
    [ -n "${ZSH_VERSION:-}" ] && _smooty_sh=zsh
    # El comando, para la shell que corre (no la de inicio de sesión).
    _smooty_cmd=$(SHELL=$_smooty_sh smooty-core ai cmd "$*") || return 1
    [ -n "$_smooty_cmd" ] || return 1
    printf '  %s\n' "$_smooty_cmd"
    printf '%s' '¿Ejecutar? [s/N] '
    IFS= read -r _smooty_si || { printf '\n'; return 1; }
    case $_smooty_si in
        s | S | sí | Sí | si | Si | y | Y) eval "$_smooty_cmd" ;;
        *) return 1 ;;
    esac
}
# Un alias y no una función: así `?` no se toma como comodín de archivos. En zsh, lo que
# sigue tampoco (puede tener «?»). Igual conviene escribir la pregunta entre comillas: la
# shell expande `$( )`, los comodines y los apóstrofos antes de llamar a la función.
if [ -n "${ZSH_VERSION:-}" ]; then
    alias '?'='noglob _smooty_pregunta'
else
    alias '?'='_smooty_pregunta'
fi

# La consola (Ctrl + Alt + F2) no tiene las letras de los bordes.
case ${TERM:-dumb} in linux | dumb) return 0 ;; esac
command -v starship >/dev/null 2>&1 || return 0

export STARSHIP_CONFIG="$HOME/.config/smooty/themes/starship.toml"
if [ -n "${ZSH_VERSION:-}" ]; then
    eval "$(starship init zsh)"
elif [ -n "${BASH_VERSION:-}" ]; then
    eval "$(starship init bash)"
fi
