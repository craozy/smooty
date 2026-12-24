# El prompt de Smooty para bash y zsh. Smooty lo vuelve a escribir; al apagarlo en
# Ajustes → Terminal, lo borra.
case $- in *i*) ;; *) return 0 ;; esac
# La consola (Ctrl + Alt + F2) no tiene las letras de los bordes.
case ${TERM:-dumb} in linux | dumb) return 0 ;; esac
command -v starship >/dev/null 2>&1 || return 0

export STARSHIP_CONFIG="$HOME/.config/smooty/themes/starship.toml"
if [ -n "${ZSH_VERSION:-}" ]; then
    eval "$(starship init zsh)"
elif [ -n "${BASH_VERSION:-}" ]; then
    eval "$(starship init bash)"
fi
