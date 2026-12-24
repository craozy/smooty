import QtQuick
import QtQuick.Shapes
import "../core/shapes.js" as S

// Una forma del prototipo a mitad de camino entre `a` y `b` (t = 0: a; t = 1: b).
Shape {
    id: forma

    property var a: S.SH[0]
    property var b: S.SH[0]
    property real t: 1
    property color color: "white"
    // Path en un cuadro de 100 × 100, como el viewBox del prototipo.
    readonly property string d: S.path(S.lerp(a, b, t))

    // Bordes suaves.
    layer.enabled: true
    layer.samples: 4

    ShapePath {
        fillColor: forma.color
        strokeWidth: -1
        scale: Qt.size(forma.width / 100, forma.height / 100)

        PathSvg {
            path: forma.d
        }
    }
}
