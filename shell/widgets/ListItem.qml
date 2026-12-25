import QtQuick
import "../core"

// Una fila de lista, como `.it`: círculo con ícono, texto y algo a la derecha en dim.
Item {
    id: it

    readonly property var th: Theme.of(it)

    property string icon: ""
    // Una imagen en el círculo en vez del ícono; con `fit`, entera y más chica.
    property string source: ""
    property bool fit: false
    property string text: ""
    // Tamaño del texto principal, en em.
    property real textSize: 1
    property string trailing: ""
    // Lugar libre a la derecha, en px, para algo que se pone encima (la etiqueta del motor en el
    // lanzador).
    property real reserve: 0
    property bool selected: false

    readonly property bool hovered: area.containsMouse
    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100

    signal clicked

    implicitWidth: 4 * em + label.implicitWidth + (trailing !== "" ? .8 * em + side.implicitWidth : 0) + .6 * em
    implicitHeight: 3.5 * em

    Rectangle {
        objectName: "fondo"
        anchors.fill: parent
        radius: radio.value
        // Sin fondo, s2 transparente: así el color aparece sin pasar por negro.
        color: it.selected ? it.th.pric : Qt.rgba(it.th.s2.r, it.th.s2.g, it.th.s2.b, it.hovered ? 1 : 0)

        Behavior on color {
            ColorAnimation { duration: Motion.still ? 0 : 150 }
        }
    }

    IconCircle {
        id: ico
        objectName: "circulo"
        x: .6 * it.em
        anchors.verticalCenter: parent.verticalCenter
        icon: it.icon
        source: it.source
        fit: it.fit
        color: it.selected ? it.th.pri : it.th.pric
        fg: it.selected ? it.th.onpri : it.th.onpric
    }

    Label {
        id: label
        objectName: "texto"
        x: ico.x + ico.width + .8 * it.em
        width: (it.trailing !== "" ? side.x - .8 * it.em : it.width - .6 * it.em - it.reserve) - x
        anchors.verticalCenter: parent.verticalCenter
        text: it.text
        size: it.textSize
        color: it.selected ? it.th.onpric : it.th.on
        weight: 600
        elide: Text.ElideRight
    }

    Label {
        id: side
        visible: it.trailing !== ""
        anchors.right: parent.right
        anchors.rightMargin: .6 * it.em
        anchors.verticalCenter: parent.verticalCenter
        text: it.trailing
        size: .86
        color: it.selected ? it.th.onpric : it.th.dim
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: it.clicked()
    }

    Ease {
        id: radio
        goal: (it.selected ? it.rk : 1.5 * Math.min(1, it.rk)) * it.em
    }
}
