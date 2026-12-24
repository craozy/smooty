import QtQuick
import "../core"

// Una opción con su control abajo, como `.opt`: el nombre a la izquierda y el valor a la derecha.
Item {
    id: opt

    property string label: ""
    property string valueText: ""
    default property alias content: holder.data

    readonly property real gap: .45 * Config.em

    implicitWidth: Math.max(name.implicitWidth + val.implicitWidth, holder.childrenRect.width)
    implicitHeight: top.height + gap + holder.height

    Item {
        id: top
        width: opt.width
        height: Math.max(name.implicitHeight, val.implicitHeight)

        Label {
            id: name
            width: parent.width - val.implicitWidth
            text: opt.label
            size: .94
            weight: 600
            elide: Text.ElideRight
        }

        Label {
            id: val
            anchors.right: parent.right
            text: opt.valueText
            size: .94
            weight: 600
            dim: true
            tabular: true
        }
    }

    Item {
        id: holder
        y: top.height + opt.gap
        width: opt.width
        height: childrenRect.height
    }
}
