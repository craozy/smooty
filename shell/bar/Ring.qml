import QtQuick
import QtQuick.Shapes
import "../core"

// Un anillo de progreso de las islas: el arco pri, desde arriba y en sentido horario, sobre el
// anillo s3. `value` va de 0 a 1.
Shape {
    id: ring

    readonly property var th: Theme.of(ring)

    property real value: 0
    // El color del arco (el del temporizador en un descanso es ter).
    property color fill: ring.th.pri
    property real thickness: 3 / 16 * Config.em
    // Radio de la línea del medio del trazo.
    property real radius: (Math.min(width, height) - thickness) / 2

    // Bordes suaves.
    layer.enabled: visible
    layer.samples: 4

    ShapePath {
        fillColor: "transparent"
        strokeColor: ring.th.s3
        strokeWidth: ring.thickness

        PathAngleArc {
            centerX: ring.width / 2
            centerY: ring.height / 2
            radiusX: ring.radius
            radiusY: ring.radius
            startAngle: 0
            sweepAngle: 360
        }
    }

    ShapePath {
        fillColor: "transparent"
        strokeColor: ring.value > 0 ? ring.fill : "transparent"
        strokeWidth: ring.thickness
        capStyle: ShapePath.RoundCap

        PathAngleArc {
            centerX: ring.width / 2
            centerY: ring.height / 2
            radiusX: ring.radius
            radiusY: ring.radius
            startAngle: -90
            sweepAngle: 360 * Math.max(0, Math.min(1, ring.value))
        }
    }
}
