import QtQuick
import "../core"

// Campo de texto de Ajustes (`input.btn`).
//
// `accepted` no sale solo con Enter: también al perder el foco, al esconderse o al destruirse, si
// se escribió algo. Un campo de contraseña no tiene que actuar solo por esa señal.
Item {
    id: box

    readonly property var th: Theme.of(box)

    property alias text: input.text
    property string placeholder: ""
    property bool password: false

    // Con Enter, o al dejar el campo con algo escrito.
    signal accepted(string text)
    // Solo con Enter (para un campo de contraseña, que no actúa al dejarlo).
    signal entered(string text)

    readonly property real em: Config.em
    // Se escribió algo desde el último aviso.
    property bool _edited: false

    function _accept() {
        _edited = false;
        accepted(input.text);
    }

    implicitWidth: 16 * em
    implicitHeight: 2.75 * em

    onVisibleChanged: if (!visible && _edited) _accept()
    Component.onDestruction: if (_edited) _accept()

    Rectangle {
        anchors.fill: parent
        radius: 1.4 * box.em * Math.min(1, Config.c.redondez / 100)
        color: box.th.s2
    }

    TextInput {
        id: input
        objectName: "entrada"
        x: 1.1 * box.em
        width: box.width - 2 * x
        anchors.verticalCenter: parent.verticalCenter
        activeFocusOnTab: true
        clip: true
        color: box.th.on
        selectionColor: box.th.pri
        selectedTextColor: box.th.onpri
        selectByMouse: true
        echoMode: box.password ? TextInput.Password : TextInput.Normal
        font: Qt.font({ family: Theme.family, pixelSize: Math.round(.94 * box.em), weight: 600 })
        onTextEdited: box._edited = true
        onAccepted: {
            box.entered(text);
            box._accept();
        }
        onActiveFocusChanged: {
            if (!activeFocus && box._edited)
                box._accept();
        }

        Label {
            anchors.fill: parent
            verticalAlignment: Text.AlignVCenter
            visible: input.text === "" && !input.preeditText
            text: box.placeholder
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
