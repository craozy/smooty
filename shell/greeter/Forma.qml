import QtQuick
import QtQuick.Shapes
import "greeter.js" as G

// Una de las ocho formas del prototipo (`shape(n)`), en un cuadro de 100 × 100.
Shape {
    id: forma

    property int n: 0
    property color color: Look.pri

    // Bordes suaves.
    layer.enabled: true
    layer.samples: 4

    ShapePath {
        fillColor: forma.color
        strokeWidth: -1
        scale: Qt.size(forma.width / 100, forma.height / 100)

        PathSvg {
            path: G.path(forma.n)
        }
    }
}
