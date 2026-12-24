pragma Singleton
import QtQuick
import Quickshell

// Colores de la shell: siguen la última paleta del núcleo o, mientras se elige un fondo, la de
// ese fondo.
Singleton {
    id: root

    readonly property color surface: _base.surface
    readonly property color s1: _base.s1
    readonly property color s2: _base.s2
    readonly property color s3: _base.s3
    readonly property color on: _base.on
    readonly property color dim: _base.dim
    readonly property color pri: _base.pri
    readonly property color onpri: _base.onpri
    readonly property color pric: _base.pric
    readonly property color onpric: _base.onpric
    readonly property color ter: _base.ter
    readonly property color onter: _base.onter
    readonly property color err: _base.err
    readonly property color glass: _base.glass
    readonly property color panel: _base.panel

    // Lo que va sobre el notch negro: los colores del modo oscuro, también en claro.
    readonly property Paleta black: Paleta {
        black: true
        colors: Core.look.dark
    }

    readonly property Paleta _base: Paleta {
        colors: Core.look.colors
    }

    // Letra de la shell: la elegida o, si no está instalada, Nunito.
    readonly property string family: Qt.fontFamilies().indexOf(Config.c.letra) >= 0 ? Config.c.letra : "Nunito"

    // Los colores que le tocan a `item`: los de `paleta`, si alguno de los que lo contienen tiene
    // esa propiedad con una, o los de siempre. En un binding se rehace si cambia de lugar.
    function of(item) {
        for (let p = item; p; p = p.parent) {
            if (p.paleta)
                return p.paleta;
        }
        return root;
    }
}
