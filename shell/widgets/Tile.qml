import QtQuick
import "../core"

// Un interruptor grande del Centro de control, como `.tile`: el ícono arriba y el nombre abajo.
Item {
    id: tile

    readonly property var th: Theme.of(tile)

    property string icon: ""
    property string text: ""
    property bool checked: false

    readonly property bool pressed: area.pressed
    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    property color fg: checked ? tile.th.onpri : tile.th.on

    signal clicked

    implicitWidth: 1.2 * em + Math.max(glyph.width, label.implicitWidth) + .85 * em
    implicitHeight: Math.max(4.6 * em, 1.5 * em + glyph.height + .3 * em + label.implicitHeight)
    scale: escala.value

    Behavior on fg {
        ColorAnimation { duration: Motion.still ? 0 : 200 }
    }

    Rectangle {
        objectName: "fondo"
        anchors.fill: parent
        radius: radio.value
        color: tile.checked ? tile.th.pri : tile.th.s2

        Behavior on color {
            ColorAnimation { duration: Motion.still ? 0 : 200 }
        }
    }

    // El ícono se carga solo si hay uno: Icon.qml pide Qt ≥ 6.7 y así lo demás se prueba igual.
    Loader {
        id: glyph
        x: 1.2 * tile.em
        y: .75 * tile.em
        active: tile.icon !== ""
        source: "../bar/Icon.qml"
        onLoaded: {
            item.text = Qt.binding(() => tile.icon);
            item.color = Qt.binding(() => tile.fg);
            item.size = Qt.binding(() => 1.35 * tile.em);
        }
    }

    Label {
        id: label
        x: 1.2 * tile.em
        anchors.bottom: parent.bottom
        anchors.bottomMargin: .75 * tile.em
        width: tile.width - 2.05 * tile.em
        text: tile.text
        color: tile.fg
        size: .9
        weight: 650
        elide: Text.ElideRight
    }

    MouseArea {
        id: area
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: tile.clicked()
    }

    // Como en el CSS, el radio usa la curva `sp` y la escala, la `fast`.
    Ease {
        id: radio
        kind: "sp"
        goal: (tile.pressed ? .8 * tile.rk : tile.checked ? 1.1 * tile.rk : 2.3 * Math.min(1, tile.rk)) * tile.em
    }

    Ease {
        id: escala
        goal: tile.pressed ? .94 : 1
    }
}
