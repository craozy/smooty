import QtQuick
import QtQuick.Shapes
import "../core"
import "widgets.js" as W

// Un medidor circular, como `.gau`: arco pri sobre un anillo s3, el valor adentro y el nombre abajo.
// `value` va de 0 a 100, o null si no se sabe.
Item {
    id: gauge

    readonly property var th: Theme.of(gauge)

    property var value: null
    property string unit: ""
    property string label: ""

    readonly property real em: Config.em
    readonly property bool known: value !== null && value !== undefined
    // Escala del cuadro de 100 del prototipo.
    readonly property real k: dial.width / 100

    implicitWidth: 4.6 * em
    implicitHeight: dial.height + .15 * em + name.implicitHeight

    Item {
        id: dial
        width: Math.min(gauge.width, 4.6 * gauge.em)
        height: width
        anchors.horizontalCenter: parent.horizontalCenter

        Shape {
            anchors.fill: parent
            // Bordes suaves.
            layer.enabled: true
            layer.samples: 4

            ShapePath {
                fillColor: "transparent"
                strokeColor: gauge.th.s3
                strokeWidth: 11 * gauge.k

                PathAngleArc {
                    centerX: 50 * gauge.k
                    centerY: 50 * gauge.k
                    radiusX: 40 * gauge.k
                    radiusY: 40 * gauge.k
                    startAngle: 0
                    sweepAngle: 360
                }
            }

            ShapePath {
                fillColor: "transparent"
                strokeColor: gauge.known ? gauge.th.pri : "transparent"
                strokeWidth: 11 * gauge.k
                capStyle: ShapePath.RoundCap

                PathAngleArc {
                    objectName: "arco"
                    centerX: 50 * gauge.k
                    centerY: 50 * gauge.k
                    radiusX: 40 * gauge.k
                    radiusY: 40 * gauge.k
                    startAngle: -90
                    sweepAngle: W.gaugeSweep(gauge.value)
                }
            }
        }

        Text {
            objectName: "valor"
            anchors.horizontalCenter: parent.horizontalCenter
            // Como el `<text y="57">` del prototipo: la línea de base va en 57.
            y: 57 * gauge.k - baselineOffset
            text: gauge.known ? Math.round(gauge.value) + gauge.unit : "–"
            color: gauge.th.on
            font.family: Theme.family
            font.pixelSize: Math.max(1, Math.round(22 * gauge.k))
            font.weight: 750
        }
    }

    Label {
        id: name
        anchors.horizontalCenter: parent.horizontalCenter
        y: dial.height + .15 * gauge.em
        text: gauge.label
        size: .86
        dim: true
    }
}
