import QtQuick
import "../core"

// El velo detrás de la barra en Notch con los costados sueltos, para que se lean sobre cualquier
// fondo. Va en la capa del fondo: en la de la barra, el desenfoque le marcaría un borde.
Rectangle {
    readonly property bool abajo: Config.c.lugar === "abajo"

    function tint(a) {
        return Qt.rgba(Theme.surface.r, Theme.surface.g, Theme.surface.b, a);
    }

    visible: Config.c.barra === "notch" && Config.c.costados === "sueltos"
    height: 1.9 * Config.c.alto / 16 * Config.em
    rotation: abajo ? 180 : 0
    gradient: Gradient {
        GradientStop { position: 0; color: tint(.78) }
        GradientStop { position: .45; color: tint(.55) }
        GradientStop { position: 1; color: tint(0) }
    }
}
