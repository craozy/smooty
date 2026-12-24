import QtQuick
import QtQuick.Shapes
import "../core"
import "music.js" as M

// La barra de avance ondulada, como `.wave`: lo que ya sonó en pri y con olas, el resto en s3 y
// una manija. No cambia `pos` sola: avisa con `moved` al arrastrar y con `released` al soltar.
Item {
    id: wave

    readonly property var th: Theme.of(wave)

    // De 0 a 1.
    property real pos: 0
    // Altura de las olas, de 0 a 1.
    property real amp: 0
    // Milisegundos de animación.
    property real t: 0
    property bool seekable: true

    // Mientras se arrastra muestra donde está el puntero.
    readonly property bool dragging: area.pressed
    readonly property real shown: dragging ? _live : pos
    readonly property real k: Config.em / 16
    readonly property var path: M.wavePath(width, shown, amp, t, k)
    property real _live: 0

    signal moved(real pos)
    signal released(real pos)

    implicitWidth: 16 * Config.em
    implicitHeight: 2 * Config.em

    function _seguir(x) {
        _live = Math.max(0, Math.min(1, x / width));
        moved(_live);
    }

    Shape {
        anchors.fill: parent
        // Bordes suaves.
        layer.enabled: true
        layer.samples: 4

        ShapePath {
            fillColor: "transparent"
            strokeColor: wave.path.played !== "" ? wave.th.pri : "transparent"
            strokeWidth: 5 * wave.k
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin

            PathSvg {
                path: wave.path.played
            }
        }

        ShapePath {
            fillColor: "transparent"
            strokeColor: wave.path.rest !== "" ? wave.th.s3 : "transparent"
            strokeWidth: 5 * wave.k
            capStyle: ShapePath.RoundCap

            PathSvg {
                path: wave.path.rest
            }
        }
    }

    Rectangle {
        x: wave.path.hx
        y: 4 * wave.k
        width: 5 * wave.k
        height: 24 * wave.k
        radius: 2.5 * wave.k
        color: wave.th.pri
    }

    MouseArea {
        id: area
        anchors.fill: parent
        enabled: wave.seekable
        cursorShape: Qt.PointingHandCursor
        // El panel es un Flickable: que no se lleve el arrastre.
        preventStealing: true
        onPressed: mouse => wave._seguir(mouse.x)
        onPositionChanged: mouse => wave._seguir(mouse.x)
        onReleased: wave.released(wave._live)
    }
}
