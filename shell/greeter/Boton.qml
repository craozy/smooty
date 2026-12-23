import QtQuick

// Un botón, como `.btn`: `kind` '' (s2) o 'p' (pri); `square` es `.sq`; `flat` va sin fondo
// (el nombre de la persona). El ícono va antes del texto, o después con `iconAfter`.
Item {
    id: btn

    property string icon: ""
    property string text: ""
    property string kind: ""
    property bool square: false
    property bool flat: false
    property bool iconAfter: false
    // Tamaño del texto, en em.
    property real size: .94
    // Sin clic (el idioma del teclado, que solo se muestra).
    property bool interactive: true

    readonly property bool hovered: area.containsMouse
    readonly property bool pressed: area.pressed
    readonly property real em: Look.em
    readonly property color fg: kind === "p" ? Look.onpri : Look.on

    signal clicked

    implicitHeight: 2.75 * em
    implicitWidth: square ? 2.75 * em : Math.max(2.75 * em, row.implicitWidth + 2.2 * em)
    scale: escala.value

    Rectangle {
        anchors.fill: parent
        visible: !btn.flat
        radius: radio.value
        color: btn.kind === "p" ? Look.pri : btn.hovered ? Look.s3 : Look.s2

        Behavior on color {
            ColorAnimation { duration: Look.still ? 0 : 200 }
        }
    }

    Row {
        id: row
        anchors.centerIn: parent
        spacing: .45 * btn.em
        layoutDirection: btn.iconAfter ? Qt.RightToLeft : Qt.LeftToRight

        Icono {
            anchors.verticalCenter: parent.verticalCenter
            visible: btn.icon !== ""
            name: btn.icon
            color: btn.fg
        }

        Text {
            anchors.verticalCenter: parent.verticalCenter
            visible: btn.text !== ""
            text: btn.text
            color: btn.fg
            textFormat: Text.PlainText
            font.family: Look.family
            font.pixelSize: Math.round(btn.size * btn.em)
            font.weight: 650
        }
    }

    MouseArea {
        id: area
        anchors.fill: parent
        enabled: btn.interactive
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: btn.clicked()
    }

    Curva {
        id: radio
        goal: (btn.pressed ? .6 * Look.rk : 1.4 * Math.min(1, Look.rk)) * btn.em
    }

    Curva {
        id: escala
        goal: btn.pressed ? .95 : 1
    }
}
