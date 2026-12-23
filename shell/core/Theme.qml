pragma Singleton
import QtQuick
import Quickshell

// Colores de la shell: siguen la última paleta del núcleo.
Singleton {
    id: root

    // Con movimiento reducido el color salta al valor final.
    readonly property int _ms: Motion.still ? 0 : 500

    property color surface: Core.colors.surface
    property color s1: Core.colors.s1
    property color s2: Core.colors.s2
    property color s3: Core.colors.s3
    property color on: Core.colors.on
    property color dim: Core.colors.dim
    property color pri: Core.colors.pri
    property color onpri: Core.colors.onpri
    property color pric: Core.colors.pric
    property color onpric: Core.colors.onpric
    property color ter: Core.colors.ter
    property color onter: Core.colors.onter

    property color err: "#ff8a7a"
    property color glass: Qt.rgba(surface.r, surface.g, surface.b, Config.c.opacidad / 100)

    Behavior on surface { ColorAnimation { duration: root._ms } }
    Behavior on s1 { ColorAnimation { duration: root._ms } }
    Behavior on s2 { ColorAnimation { duration: root._ms } }
    Behavior on s3 { ColorAnimation { duration: root._ms } }
    Behavior on on { ColorAnimation { duration: root._ms } }
    Behavior on dim { ColorAnimation { duration: root._ms } }
    Behavior on pri { ColorAnimation { duration: root._ms } }
    Behavior on onpri { ColorAnimation { duration: root._ms } }
    Behavior on pric { ColorAnimation { duration: root._ms } }
    Behavior on onpric { ColorAnimation { duration: root._ms } }
    Behavior on ter { ColorAnimation { duration: root._ms } }
    Behavior on onter { ColorAnimation { duration: root._ms } }
}
