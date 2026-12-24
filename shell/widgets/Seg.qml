import QtQuick
import "../core"
import "widgets.js" as W

// Botones segmentados, como `.seg`: `options` es [[valor, texto]] y el de `current` va en pri.
// No cambia `current` solo: avisa con `picked`. Los valores de `disabled` se ven apagados y no
// avisan.
Item {
    id: seg

    readonly property var th: Theme.of(seg)

    property var options: []
    property var current
    property var disabled: []
    signal picked(var value)

    readonly property real em: Config.em
    readonly property real gap: .2 * em
    readonly property real rowHeight: 2.75 * em
    // Ancho de cada botón según su texto. Los que no entran bajan de fila, y cada fila
    // reparte lo que le sobra entre sus botones (flex-wrap: wrap; flex: 1 0 auto).
    function natural(text) {
        // Se lee `font` para que las cuentas se rehagan si cambia la letra.
        return metrics.font.family !== "" ? metrics.advanceWidth(text) + 1.6 * em : 0;
    }
    readonly property var _widths: options.map(o => natural(o[1]))
    readonly property var _layout: W.segLayout(_widths, width, gap)

    implicitWidth: _widths.reduce((s, w) => s + w, 0) + gap * Math.max(0, options.length - 1)
    implicitHeight: Math.max(1, _layout.lines) * (rowHeight + gap) - gap

    FontMetrics {
        id: metrics
        font: Qt.font({ family: Theme.family, pixelSize: Math.round(.9 * seg.em), weight: 650 })
    }

    Repeater {
        model: seg.options

        Item {
            id: opcion

            required property var modelData
            required property int index
            readonly property var place: seg._layout.items[index] || { x: 0, line: 0, w: 0 }
            readonly property bool sel: modelData[0] === seg.current
            readonly property bool off: seg.disabled.indexOf(modelData[0]) >= 0
            readonly property bool first: index === 0
            readonly property bool last: index === seg.options.length - 1
            // El lado de afuera de los extremos siempre es redondo.
            readonly property real outer: 1.4 * seg.em
            property color fg: sel ? seg.th.onpri : seg.th.on
            property color bg: sel ? seg.th.pri : seg.th.s2

            x: place.x
            y: place.line * (seg.rowHeight + seg.gap)
            width: place.w
            height: seg.rowHeight
            opacity: off ? .45 : 1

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
                enabled: !opcion.off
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
