import QtQuick
import "../core"
import "../widgets"
import "../widgets/widgets.js" as W

// Los colores sacados del fondo, como `.sw`: un círculo por semilla `[tono, croma]`; el elegido
// se cuadra y lleva un anillo. No cambia `current` solo: avisa con `picked`.
Row {
    id: swatches

    readonly property var th: Theme.of(swatches)

    property var seeds: []
    property int current: 0
    // El tamaño de cada uno, en em.
    property real size: 2.75

    signal picked(int index)

    readonly property real em: Config.em

    spacing: .5 * em

    Repeater {
        model: swatches.seeds

        Item {
            id: muestra

            required property var modelData
            required property int index
            readonly property bool chosen: index === swatches.current

            objectName: "color-" + index
            width: swatches.size * swatches.em
            height: width

            // El anillo del CSS: 5 px de `on` con 3 px de `surface` adentro.
            Repeater {
                model: [[5, swatches.th.on], [3, swatches.th.surface]]

                Rectangle {
                    required property var modelData

                    anchors.fill: parent
                    anchors.margins: -modelData[0]
                    radius: radio.value + modelData[0]
                    color: modelData[1]
                    opacity: muestra.chosen ? 1 : 0
                }
            }

            Rectangle {
                anchors.fill: parent
                radius: radio.value
                color: W.oklch(.72, W.clamp(muestra.modelData[1], .02, .15), muestra.modelData[0])
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: swatches.picked(muestra.index)
            }

            Ease {
                id: radio
                kind: "sp"
                goal: (muestra.chosen ? .8 : swatches.size / 2) * swatches.em
            }
        }
    }
}
