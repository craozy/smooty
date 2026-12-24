import QtQuick
import "../core"

// Aviso de lista vacía, como `.empty`.
Item {
    id: empty

    property string text: ""

    implicitWidth: label.implicitWidth + 2 * Config.em
    implicitHeight: label.implicitHeight + 4 * Config.em

    Label {
        id: label
        x: Config.em
        y: 2 * Config.em
        width: empty.width - 2 * Config.em
        text: empty.text
        dim: true
        wrapMode: Text.Wrap
        horizontalAlignment: Text.AlignHCenter
    }
}
