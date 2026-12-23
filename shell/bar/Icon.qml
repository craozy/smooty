import QtQuick
import "../core"

// Un ícono de Material Symbols Rounded, relleno, como `.pill .i` del prototipo.
Text {
    property real size: 1.2 * Config.em

    width: size
    height: size
    font.family: "Material Symbols Rounded"
    font.pixelSize: Math.round(size)
    font.variableAxes: ({ "FILL": 1 })
    horizontalAlignment: Text.AlignHCenter
    verticalAlignment: Text.AlignVCenter
    color: Theme.on
    anchors.verticalCenter: parent ? parent.verticalCenter : undefined
}
