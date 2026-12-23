import QtQuick
import "../core"

// Campo de texto de Ajustes (`input.btn`).
Item {
    id: box

    property alias text: input.text
    property string placeholder: ""
    property bool password: false

    // Con Enter o al perder el foco.
    signal accepted(string text)

    readonly property real em: Config.em
    // Se escribió algo desde el último aviso.
    property bool _edited: false

    function _accept() {
        _edited = false;
        accepted(input.text);
    }

    implicitWidth: 16 * em
    implicitHeight: 2.75 * em

    Rectangle {
        anchors.fill: parent
        radius: 1.4 * box.em * Math.min(1, Config.c.redondez / 100)
        color: Theme.s2
    }

    TextInput {
        id: input
        objectName: "entrada"
        x: 1.1 * box.em
        width: box.width - 2 * x
        anchors.verticalCenter: parent.verticalCenter
        activeFocusOnTab: true
        clip: true
        color: Theme.on
        selectionColor: Theme.pri
        selectedTextColor: Theme.onpri
        selectByMouse: true
        echoMode: box.password ? TextInput.Password : TextInput.Normal
        font: Qt.font({ family: Theme.family, pixelSize: Math.round(.94 * box.em), weight: 600 })
        onTextEdited: box._edited = true
        onAccepted: box._accept()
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
