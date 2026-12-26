import QtQuick
import "../core"

// Una tecla, como `kbd` del prototipo. `size` va en em; con `min`, el ancho mínimo en em (las de
// la chuleta, `.kk kbd`, con su borde de abajo). `bad` la pinta como repetida.
Rectangle {
    id: kbd

    readonly property var th: Theme.of(kbd)

    property string text: ""
    property real size: .8
    property real min: 0
    property bool bad: false

    implicitWidth: Math.max(min * Config.em, tecla.implicitWidth + .8 * Config.em)
    implicitHeight: tecla.implicitHeight + .24 * Config.em
    radius: .4 * Config.em
    color: bad ? Qt.tint(kbd.th.s3, Qt.alpha(Theme.err, .32)) : kbd.th.s3

    // El borde de abajo de las de la chuleta.
    Rectangle {
        visible: kbd.min > 0
        anchors.bottom: parent.bottom
        x: kbd.radius / 2
        width: parent.width - kbd.radius
        height: 2
        color: Qt.alpha(kbd.th.on, .16)
    }

    Text {
        id: tecla
        anchors.centerIn: parent
        text: kbd.text
        color: kbd.th.on
        font.family: "JetBrains Mono"
        font.pixelSize: Math.round(kbd.size * Config.em)
        font.weight: 650
    }
}
