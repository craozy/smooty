import QtQuick
import "../core"

// Un botón, como `.btn`. `kind`: '' (s2), 'p' (pri) o 't' (pric); `on` lo pinta como 'p'.
Item {
    id: btn

    property string icon: ""
    property string text: ""
    property string kind: ""
    property bool square: false
    property bool on: false

    readonly property bool hovered: area.containsMouse
    readonly property bool pressed: area.pressed
    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    readonly property string look: on ? "p" : kind
    property color fg: look === "p" ? Theme.onpri : look === "t" ? Theme.onpric : Theme.on

    signal clicked

    implicitHeight: 2.75 * em
    implicitWidth: square ? 2.75 * em : Math.max(2.75 * em, row.implicitWidth + 2.2 * em)
    scale: escala.value

    Behavior on fg {
        ColorAnimation { duration: Motion.still ? 0 : 200 }
    }

    Rectangle {
        objectName: "fondo"
        anchors.fill: parent
        radius: radio.value
        color: btn.look === "p" ? Theme.pri : btn.look === "t" ? Theme.pric : btn.hovered ? Theme.s3 : Theme.s2

        Behavior on color {
            ColorAnimation { duration: Motion.still ? 0 : 200 }
        }
    }

    Row {
        id: row
        anchors.centerIn: parent
        spacing: .45 * btn.em

        // El ícono se carga solo si hay uno: Icon.qml pide Qt ≥ 6.7 y así lo demás se prueba igual.
        Loader {
            active: btn.icon !== ""
            source: "../bar/Icon.qml"
            anchors.verticalCenter: parent.verticalCenter
            onLoaded: {
                item.text = Qt.binding(() => btn.icon);
                item.color = Qt.binding(() => btn.fg);
                item.size = Qt.binding(() => 1.35 * btn.em);
            }
        }

        Label {
            visible: btn.text !== ""
            anchors.verticalCenter: parent.verticalCenter
            text: btn.text
            color: btn.fg
            size: .94
            weight: 650
        }
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: btn.clicked()
    }

    Ease {
        id: radio
        goal: (btn.pressed ? .6 * btn.rk : 1.4 * Math.min(1, btn.rk)) * btn.em
    }

    Ease {
        id: escala
        goal: btn.pressed ? .95 : 1
    }
}
