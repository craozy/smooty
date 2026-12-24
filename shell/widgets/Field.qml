import QtQuick
import "../core"

// Un campo de texto, como `.field`. `h` es el alto en em. Con foco, un borde de 2 px en pri.
FocusScope {
    id: field

    readonly property var th: Theme.of(field)

    property string icon: ""
    property string placeholder: ""
    property real h: 3.4
    // El relleno de los costados, en em.
    property real pad: 1.2
    // El tamaño de la letra, en em.
    property real textSize: 1.1
    property alias text: input.text
    // Supr no edita el texto: avisa con `deletePressed`, para borrar lo elegido en una lista.
    property bool passDelete: false

    readonly property real em: Config.em

    signal accepted(string text)
    signal deletePressed

    // El TextInput se queda con Supr: se ataja antes que él. Con la tecla apretada no se
    // repite, para no borrar la lista en cadena.
    function suprimir(event) {
        event.accepted = passDelete;
        if (passDelete && !event.isAutoRepeat)
            deletePressed();
    }

    implicitWidth: 16 * em
    implicitHeight: h * em

    Rectangle {
        anchors.fill: parent
        radius: 1.7 * field.em * Math.min(1, Config.c.redondez / 100)
        color: field.th.s2

        Rectangle {
            objectName: "borde"
            anchors.fill: parent
            radius: parent.radius
            color: "transparent"
            border.width: 2
            border.color: field.th.pri
            visible: input.activeFocus
        }
    }

    // El ícono se carga solo si hay uno: Icon.qml pide Qt ≥ 6.7 y así lo demás se prueba igual.
    Loader {
        id: glyph
        x: field.pad * field.em
        anchors.verticalCenter: parent.verticalCenter
        active: field.icon !== ""
        source: "../bar/Icon.qml"
        onLoaded: {
            item.text = Qt.binding(() => field.icon);
            item.size = Qt.binding(() => 1.35 * field.em);
        }
    }

    TextInput {
        id: input
        x: glyph.active ? glyph.x + glyph.width + .7 * field.em : field.pad * field.em
        width: field.width - x - field.pad * field.em
        anchors.verticalCenter: parent.verticalCenter
        focus: true
        clip: true
        color: field.th.on
        selectionColor: field.th.pri
        selectedTextColor: field.th.onpri
        selectByMouse: true
        font: Qt.font({ family: Theme.family, pixelSize: Math.round(field.textSize * field.em), weight: 600 })
        onAccepted: field.accepted(text)
        Keys.onDeletePressed: event => field.suprimir(event)

        Label {
            anchors.fill: parent
            verticalAlignment: Text.AlignVCenter
            visible: input.text === "" && !input.preeditText
            text: field.placeholder
            dim: true
            font: input.font
            elide: Text.ElideRight
        }
    }

    // Un clic en cualquier parte del campo le da el foco.
    MouseArea {
        anchors.fill: parent
        z: -1
        cursorShape: Qt.IBeamCursor
        onPressed: input.forceActiveFocus()
    }
}
