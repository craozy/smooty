import QtQuick
import QtQuick.Effects
import Quickshell
import Quickshell.Wayland
import "../core"
import "../core/core.js" as K

// Fondo de pantalla de un monitor.
PanelWindow {
    id: root

    // Punto desde el que crece la próxima transición.
    property point origin: Qt.point(width / 2, 0)

    readonly property string _fondos: K.localPath(Qt.resolvedUrl("../assets/fondos/"))

    WlrLayershell.layer: WlrLayer.Background
    WlrLayershell.namespace: "smooty-fondo"
    exclusionMode: ExclusionMode.Ignore
    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }
    color: Theme.surface

    CircleReveal {
        id: reveal
        anchors.fill: parent
        origin: root.origin
        still: Motion.still
        // Hasta leer config.json no se sabe cuál es: así no arranca con otro.
        path: Config._leido ? K.wallpaperPath(Config.c, root._fondos) : ""
    }

    MultiEffect {
        anchors.fill: parent
        visible: reveal.revealing
        source: reveal.incoming
        autoPaddingEnabled: false
        maskEnabled: true
        maskSource: reveal.mask
        // Sin umbral, lo transparente de la máscara también se vería.
        maskThresholdMin: 0.5
        maskSpreadAtMin: 1.0
    }
}
