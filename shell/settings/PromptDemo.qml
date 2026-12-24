import QtQuick
import "../core"
import "prompts.js" as P

// La muestra de un estilo de prompt (`P.DEMOS`), dibujada como la terminal.
Row {
    id: demo

    property string prompt: ""
    property string family: P.FONT

    readonly property real em: Config.em

    Repeater {
        model: P.DEMOS[demo.prompt]

        Item {
            id: pieza

            required property var modelData
            required property int index
            readonly property bool filled: modelData.bg !== undefined
            readonly property bool arrow: modelData.shape === "arrow"
            readonly property color bg: filled ? Theme[modelData.bg] : "transparent"
            readonly property real pad: filled ? .55 * demo.em : 0
            // Lo que ocupa la punta de la pieza anterior, que entra en esta.
            readonly property real lead: modelData.lead ? .75 * demo.em : 0
            readonly property real body: lead + texto.width + 2 * pad

            z: -index
            width: body + (modelData.join || arrow ? 0 : .5 * demo.em)
            height: 1.5 * demo.em

            Rectangle {
                visible: pieza.filled
                width: pieza.body
                height: parent.height
                radius: pieza.arrow ? 0 : height / 2
                color: pieza.bg
            }

            // La punta de un bloque: medio cuadrado girado.
            Item {
                visible: pieza.arrow
                x: pieza.body
                width: height / 2
                height: parent.height
                clip: true

                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    x: -width / 2
                    width: parent.height / Math.SQRT2
                    height: width
                    rotation: 45
                    color: pieza.bg
                }
            }

            Text {
                id: texto
                x: pieza.lead + pieza.pad
                anchors.verticalCenter: parent.verticalCenter
                text: pieza.modelData.t
                color: Theme[pieza.modelData.fg]
                font: Qt.font({ family: demo.family, pixelSize: Math.round(.95 * demo.em), weight: pieza.modelData.bold ? 700 : 400 })
            }
        }
    }
}
