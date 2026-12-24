import QtQuick
import QtQuick.Shapes
import "notch.js" as N

// La forma del notch. `bodyW` × `bodyH` es el cuerpo; las curvas de los costados sobresalen
// `curve` px de cada lado, así que el cuerpo empieza en x = `curve`.
Shape {
    id: forma

    property real bodyW: 0
    property real bodyH: 0
    property real curve: 0
    property real corner: 0
    // Qué lado va contra el costado de la pantalla: 'l', 'r' o ninguno.
    property string flush: ""
    // Pegada al borde de abajo.
    property bool abajo: false
    property color color: "black"

    width: bodyW + 2 * curve
    height: bodyH + (flush ? curve : 0)

    // Bordes suaves.
    layer.enabled: visible
    layer.samples: 4

    transform: Scale {
        origin.y: forma.height / 2
        yScale: forma.abajo ? -1 : 1
    }

    ShapePath {
        fillColor: forma.color
        strokeWidth: -1

        PathSvg {
            path: N.path(forma.bodyW, forma.bodyH, forma.curve, forma.corner, forma.flush === "l", forma.flush === "r")
        }
    }
}
