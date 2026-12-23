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
        shadowColor: "#66000000"
        // Se recorta la forma: queda solo la sombra, como en CSS.
        maskEnabled: true
        maskSource: forma
        maskInverted: true
    }
}
