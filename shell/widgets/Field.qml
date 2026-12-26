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
    // Izquierda y derecha no mueven el cursor: avisan con `sidePressed` (-1 o 1), para moverse
    // en una grilla.
    property bool passSides: false
    // Para una contraseña: no se ve lo escrito.
    property bool password: false
    // Lo escrito no sirvió (la contraseña): el borde en err.
    property bool bad: false
    // Algo al final, adentro del campo (un botón): el texto no pasa por debajo.
    default property alias trailing: cola.data

    readonly property real em: Config.em
    // Lo que ocupa lo de `trailing` que se ve.
    readonly property real _cola: {
        let w = 0;
        for (let i = 0; i < cola.children.length; i++) {
            const c = cola.children[i];
            if (c.visible)
                w = Math.max(w, c.width);
        }
        return w;
    }

    signal accepted(string text)
    signal deletePressed
    signal sidePressed(int dir)

    // El TextInput se queda con Supr: se ataja antes que él. Con la tecla apretada no se
    // repite, para no borrar la lista en cadena.
    function suprimir(event) {
        event.accepted = passDelete;
        if (passDelete && !event.isAutoRepeat)
            deletePressed();
    }

    function _lado(event, dir) {
        event.accepted = passSides;
        if (passSides)
            sidePressed(dir);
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
            border.color: field.bad ? field.th.err : field.th.pri
            visible: input.activeFocus || field.bad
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
        objectName: "entrada"
        x: glyph.active ? glyph.x + glyph.width + .7 * field.em : field.pad * field.em
        width: field.width - x - (field._cola > 0 ? field._cola + .7 * field.em : field.pad * field.em)
        anchors.verticalCenter: parent.verticalCenter
        focus: true
        clip: true
        color: field.th.on
        selectionColor: field.th.pri
        selectedTextColor: field.th.onpri
        selectByMouse: true
        echoMode: field.password ? TextInput.Password : TextInput.Normal
        font: Qt.font({ family: Theme.family, pixelSize: Math.round(field.textSize * field.em), weight: 600 })
        onAccepted: field.accepted(text)
        Keys.onDeletePressed: event => field.suprimir(event)
        Keys.onLeftPressed: event => field._lado(event, -1)
        Keys.onRightPressed: event => field._lado(event, 1)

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

    Item {
        id: cola
        anchors.right: parent.right
        anchors.rightMargin: .35 * field.em
        anchors.verticalCenter: parent.verticalCenter
        width: field._cola
        height: parent.height
    }

    // Un clic en cualquier parte del campo le da el foco.
    MouseArea {
        anchors.fill: parent
        z: -1
        cursorShape: Qt.IBeamCursor
        onPressed: input.forceActiveFocus()
    }
}
