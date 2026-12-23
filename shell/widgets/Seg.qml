import QtQuick
import "../core"

// Botones segmentados, como `.seg`: `options` es [[valor, texto]] y el de `current` va en pri.
// No cambia `current` solo: avisa con `picked`.
Item {
    id: seg

    property var options: []
    property var current
    signal picked(var value)

    readonly property real em: Config.em
    readonly property real gap: .2 * em
    // Ancho de cada botón según su texto, y lo que le sobra a cada uno para llenar la fila (flex: 1 0 auto).
    function natural(text) {
        // Se lee `font` para que las cuentas se rehagan si cambia la letra.
        return metrics.font.family !== "" ? metrics.advanceWidth(text) + 1.6 * em : 0;
    }
    readonly property real _natural: options.reduce((s, o) => s + natural(o[1]), 0) + gap * Math.max(0, options.length - 1)
    readonly property real _extra: options.length > 0 ? Math.max(0, (width - _natural) / options.length) : 0

    implicitWidth: _natural
    implicitHeight: 2.75 * em

    FontMetrics {
        id: metrics
        font: Qt.font({ family: Theme.family, pixelSize: Math.round(.9 * seg.em), weight: 650 })
    }

    Row {
        id: row
        spacing: seg.gap

        Repeater {
            model: seg.options

            Item {
                id: opcion

                required property var modelData
                required property int index
                readonly property bool sel: modelData[0] === seg.current
                readonly property bool first: index === 0
                readonly property bool last: index === seg.options.length - 1
                // El lado de afuera de los extremos siempre es redondo.
                readonly property real outer: 1.4 * seg.em
                property color fg: sel ? Theme.onpri : Theme.on
                property color bg: sel ? Theme.pri : Theme.s2

                width: seg.natural(modelData[1]) + seg._extra
                height: seg.height

                Behavior on fg {
                    ColorAnimation { duration: Motion.still ? 0 : 200 }
                }
                Behavior on bg {
                    ColorAnimation { duration: Motion.still ? 0 : 200 }
                }

                // Qt 6.4 no tiene radios por esquina: el rectángulo de radio mayor cubre todo y
                // el de radio menor tapa la mitad de adentro.
                Rectangle {
                    objectName: "opcion-" + opcion.modelData[0]
                    anchors.fill: parent
                    radius: opcion.first || opcion.last ? Math.max(opcion.outer, inner.value) : inner.value
                    color: opcion.bg
                }

                Rectangle {
                    visible: opcion.first !== opcion.last
                    x: opcion.first ? parent.width / 2 : 0
                    width: parent.width / 2
                    height: parent.height
                    radius: Math.min(opcion.outer, inner.value)
                    color: opcion.bg
                }

                Label {
                    id: label
                    anchors.centerIn: parent
                    text: opcion.modelData[1]
                    color: opcion.fg
                    size: .9
                    weight: 650
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: seg.picked(opcion.modelData[0])
                }

                Ease {
                    id: inner
                    kind: "sp"
                    goal: (opcion.sel ? 1.4 : .5 * Config.c.redondez / 100) * seg.em
                }
            }
        }
    }
}
