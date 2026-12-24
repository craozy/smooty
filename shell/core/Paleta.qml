import QtQuick
import "."

// Una paleta: los 12 colores que manda el núcleo, que cambian de a poco, y las superficies que
// salen de ellos. Con `black` va sobre negro y sin transparencia.
QtObject {
    id: paleta

    property var colors: ({})
    property bool black: false

    // Con movimiento reducido el color salta al valor final.
    readonly property int _ms: Motion.still ? 0 : 500

    property color surface: black ? "#000000" : colors.surface
    property color s1: colors.s1
    property color s2: colors.s2
    property color s3: colors.s3
    property color on: colors.on
    property color dim: colors.dim
    property color pri: colors.pri
    property color onpri: colors.onpri
    property color pric: colors.pric
    property color onpric: colors.onpric
    property color ter: colors.ter
    property color onter: colors.onter

    readonly property color err: "#ff8a7a"
    readonly property color glass: black ? surface : Qt.rgba(surface.r, surface.g, surface.b, Config.c.opacidad / 100)
    // Fondo de los paneles: nunca más transparente que 78 %.
    readonly property color panel: black ? surface : Qt.rgba(surface.r, surface.g, surface.b, Math.max(Config.c.opacidad, 78) / 100)

    Behavior on surface { ColorAnimation { duration: paleta._ms } }
    Behavior on s1 { ColorAnimation { duration: paleta._ms } }
    Behavior on s2 { ColorAnimation { duration: paleta._ms } }
    Behavior on s3 { ColorAnimation { duration: paleta._ms } }
    Behavior on on { ColorAnimation { duration: paleta._ms } }
    Behavior on dim { ColorAnimation { duration: paleta._ms } }
    Behavior on pri { ColorAnimation { duration: paleta._ms } }
    Behavior on onpri { ColorAnimation { duration: paleta._ms } }
    Behavior on pric { ColorAnimation { duration: paleta._ms } }
    Behavior on onpric { ColorAnimation { duration: paleta._ms } }
    Behavior on ter { ColorAnimation { duration: paleta._ms } }
    Behavior on onter { ColorAnimation { duration: paleta._ms } }
}
