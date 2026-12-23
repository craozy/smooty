import QtQuick
import QtQuick.Effects
import "../core"

// La sombra de un panel, como `box-shadow: 0 1.2rem 3rem #0006` del prototipo.
// MultiEffect pide Qt ≥ 6.5: por eso PanelItem la carga con un Loader.
Item {
    id: sombra

    property real radius: 0

    Rectangle {
        id: forma
        anchors.fill: parent
        radius: sombra.radius
        color: "black"
        visible: false
        layer.enabled: true
    }

    MultiEffect {
        anchors.fill: forma
        source: forma
        autoPaddingEnabled: true
        shadowEnabled: true
        shadowVerticalOffset: 1.2 * Config.em
        shadowBlur: 1
        // El desenfoque de 3rem del CSS.
        blurMax: 3 * Config.em
        shadowColor: "#66000000"
        // Se recorta la forma con la máscara invertida: queda solo la sombra, como en CSS.
        // Hay que mirarlo a ojo en Qt ≥ 6.7 (los tests corren en 6.4, sin MultiEffect).
        // Plan B si se ve mal: sacar la máscara (maskEnabled y lo que sigue).
        maskEnabled: true
        maskSource: forma
        maskInverted: true
    }
}
