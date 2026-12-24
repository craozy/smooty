import QtQuick
import "../core"

// Encabezado de un panel, como `head()`: el título ocupa el ancho libre y lo de la derecha va como contenido.
Item {
    id: head

    property string title: ""
    default property alias content: side.data

    readonly property real gap: .6 * Config.em

    implicitWidth: title_.implicitWidth + (side.width > 0 ? gap + side.width : 0)
    implicitHeight: Math.max(title_.implicitHeight, side.height)

    Label {
        id: title_
        width: head.width - (side.width > 0 ? head.gap + side.width : 0)
        anchors.verticalCenter: parent.verticalCenter
        text: head.title
        size: 1.15
        weight: 700
        elide: Text.ElideRight
    }

    Row {
        id: side
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: head.gap
    }
}
