# El prompt de Smooty para fish. Smooty lo vuelve a escribir; al apagarlo en
# Ajustes → Terminal, lo borra.
if status is-interactive
    # La ayuda de la IA: «? <lo que querés hacer>» propone un comando y pregunta antes de
    # correrlo. Nunca lo corre sin un sí.
    function _smooty_pregunta --description 'Propone un comando y pregunta antes de correrlo'
        if test (count $argv) -eq 0
            echo 'Escribí: ? <lo que querés hacer>' >&2
            return 2
        end
        # El comando, para fish (no para la shell de inicio de sesión).
        set -l cmd (env SHELL=fish smooty-core ai cmd "$argv"); or return 1
        test -n "$cmd"; or return 1
        echo "  $cmd"
        read -l -P '¿Ejecutar? [s/N] ' si; or return 1
        switch $si
            case s S sí Sí si Si y Y
                eval $cmd
            case '*'
                return 1
        end
    end
    # `?` se reemplaza por la función al escribirlo: así no se toma como comodín. Desde fish 3.6,
    # con la pregunta entre comillas y el cursor adentro.
    set -l v (string split . -- $version)
    if test "$v[1]" -gt 3 2>/dev/null; or begin
            test "$v[1]" -eq 3 2>/dev/null; and test "$v[2]" -ge 6 2>/dev/null
        end
        abbr -a --set-cursor -- '?' "_smooty_pregunta '%'"
    else
        abbr -a -- '?' _smooty_pregunta
    end
end
# La consola (Ctrl + Alt + F2) no tiene las letras de los bordes.
if status is-interactive; and not contains -- "$TERM" linux dumb ''; and type -q starship
    set -gx STARSHIP_CONFIG "$HOME/.config/smooty/themes/starship.toml"
    starship init fish | source
end
