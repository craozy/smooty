# El prompt de Smooty para fish. Smooty lo vuelve a escribir; al apagarlo en
# Ajustes → Terminal, lo borra.
# La consola (Ctrl + Alt + F2) no tiene las letras de los bordes.
if status is-interactive; and not contains -- "$TERM" linux dumb ''; and type -q starship
    set -gx STARSHIP_CONFIG "$HOME/.config/smooty/themes/starship.toml"
    starship init fish | source
end
