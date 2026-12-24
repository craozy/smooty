import QtQuick
import "../core"
import "../widgets"

// Un estilo de prompt para elegir: el nombre y su muestra, sobre el fondo de la terminal.
Item {
    id: card

    property string prompt: ""
    property string name: ""
    property string family: ""
    property bool chosen: false

    readonly property real em: Config.em

    signal picked

    width: parent ? parent.width : implicitWidth
    implicitWidth: 30 * em
    implicitHeight: 3.3 * em

    Rectangle {
        objectName: "marco"
        anchors.fill: parent
        radius: 1.1 * Config.c.redondez / 100 * card.em
        color: Theme.surface
        border.width: 2
        border.color: card.chosen ? Theme.pri : area.containsMouse ? Theme.s3 : "transparent"
    }

    Label {
        id: nombre
        x: card.em
        anchors.verticalCenter: parent.verticalCenter
        width: 9 * card.em
        text: card.name
        weight: card.chosen ? 700 : 500
        elide: Text.ElideRight
    }

    // Lo que no entra se corta en el borde.
    Item {
        x: nombre.x + nombre.width + .6 * card.em
        width: parent.width - x - card.em
        height: parent.height
        clip: true

        PromptDemo {
            anchors.verticalCenter: parent.verticalCenter
            prompt: card.prompt
            family: card.family
        }
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: card.picked()
    }
}
