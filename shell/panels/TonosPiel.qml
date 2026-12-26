import QtQuick
import "../core"
import "emojis.js" as E

// Los seis tonos de piel de los emojis, como `.emt` del prototipo: el elegido (`emoTono`) con un
// anillo. Tocar uno lo elige y avisa `picked`.
Row {
    id: tonos

    readonly property real em: Config.em

    signal picked(int tono)

    spacing: .22 * em

    Repeater {
        model: E.TONO_COLOR

        Rectangle {
            id: tono

            required property string modelData
            required property int index
            readonly property bool elegido: Config.c.emoTono === index

            objectName: "tono-" + index
            width: 1.2 * tonos.em
            height: width
            radius: width / 2
            color: modelData
            scale: elegido ? 1.1 : 1
            border.width: elegido ? 2 : 1
            border.color: elegido ? Theme.of(tono).pri : Qt.rgba(0, 0, 0, .2)

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    Config.set("emoTono", tono.index);
                    tonos.picked(tono.index);
                }
            }
        }
    }
}
