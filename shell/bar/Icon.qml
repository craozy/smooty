import QtQuick
import "../core"
import "bar.js" as B

// Un ícono de Material Symbols Rounded, relleno, como `.pill .i` del prototipo.
Text {
    id: icon

    readonly property var th: Theme.of(icon)

    property real size: 1.2 * Config.em

    width: size
    height: size
    font.family: "Material Symbols Rounded"
    font.pixelSize: Math.round(size)
    font.variableAxes: ({ "FILL": 1, "opsz": B.opsz(font.pixelSize) })
    horizontalAlignment: Text.AlignHCenter
    verticalAlignment: Text.AlignVCenter
    color: icon.th.on
    anchors.verticalCenter: parent ? parent.verticalCenter : undefined
}
