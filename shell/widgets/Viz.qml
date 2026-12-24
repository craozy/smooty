import QtQuick
import "../core"

// El visualizador, como `.viz`: una barra pri por valor (0 a 1) que crece desde abajo.
Item {
    id: viz

    readonly property var th: Theme.of(viz)

    property var values: []

    readonly property int n: values.length
    readonly property real bar: n > 0 ? (width - 3 * (n - 1)) / n : 0

    implicitWidth: 16 * Config.em
    implicitHeight: 3.2 * Config.em

    Repeater {
        model: viz.n

        Item {
            id: bar

            required property int index

            x: index * (viz.bar + 3)
            width: viz.bar
            height: viz.height
            transform: Scale {
                origin.y: bar.height
                yScale: Math.max(.04, viz.values[bar.index] || 0)
            }

            // Radio de 3 px solo arriba: abajo lo tapa un rectángulo recto.
            Rectangle {
                anchors.fill: parent
                radius: 3
                color: viz.th.pri
            }

            Rectangle {
                y: parent.height / 2
                width: parent.width
                height: parent.height / 2
                color: viz.th.pri
            }
        }
    }
}
