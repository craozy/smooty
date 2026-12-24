import QtQuick
import "../core"

// Interruptor de Ajustes (`.swi`). No cambia `checked` solo: avisa con `toggled`.
// Sin `enabled`, no responde.
Item {
    id: swi

    readonly property var th: Theme.of(swi)

    property bool checked: false

    signal toggled

    readonly property real em: Config.em

    implicitWidth: 3.4 * em
    implicitHeight: 2 * em
    opacity: enabled ? 1 : .45

    Rectangle {
        anchors.fill: parent
        radius: swi.em
        color: swi.checked ? swi.th.pri : swi.th.s3

        Behavior on color {
            ColorAnimation { duration: Motion.still ? 0 : 200 }
        }
    }

    Rectangle {
        objectName: "perilla"
        x: (.4 + 1.4 * corrido.value) * swi.em
        y: .4 * swi.em
        width: 1.2 * swi.em
        height: width
        radius: width / 2
        scale: 1 + .25 * corrido.value
        color: swi.checked ? swi.th.onpri : swi.th.dim

        Behavior on color {
            ColorAnimation { duration: Motion.still ? 0 : 200 }
        }
    }

    MouseArea {
        anchors.fill: parent
        anchors.margins: -.4 * swi.em
        cursorShape: Qt.PointingHandCursor
        onClicked: swi.toggled()
    }

    Ease {
        id: corrido
        kind: "sp"
        goal: swi.checked ? 1 : 0
    }
}
