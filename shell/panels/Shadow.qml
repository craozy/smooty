import QtQuick
import QtQuick.Effects
import "../core"

// La sombra de un panel, como `box-shadow: 0 1.2rem 3rem #0006` del prototipo. Otros (la ventana
// de Ajustes) le dan sus medidas.
// MultiEffect pide Qt ≥ 6.5: por eso PanelItem la carga con un Loader.
Item {
    id: sombra

    property real radius: 0
    property real offset: 1.2 * Config.em
    property real blur: 3 * Config.em
    property color color: "#66000000"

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
        shadowVerticalOffset: sombra.offset
        shadowBlur: 1
        // El desenfoque del CSS.
        blurMax: sombra.blur
        shadowColor: sombra.color
        // Se recorta la forma con la máscara invertida: queda solo la sombra, como en CSS.
        // Hay que mirarlo a ojo en Qt ≥ 6.7 (los tests corren en 6.4, sin MultiEffect).
        // Plan B si se ve mal: sacar la máscara (maskEnabled y lo que sigue).
        maskEnabled: true
        maskSource: forma
        maskInverted: true
    }
}
