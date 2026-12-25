import QtQuick
import QtQuick.Effects
import Quickshell
import Quickshell.Wayland
import "../core"
import "../notch"

// Fondo de pantalla de un monitor.
PanelWindow {
    id: root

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

    Fondo {
        id: fondo
        anchors.fill: parent
        screenName: root.screen ? root.screen.name : ""
    }

    MultiEffect {
        anchors.fill: parent
        visible: fondo.reveal.revealing
        source: fondo.reveal.incoming
        autoPaddingEnabled: false
        maskEnabled: true
        maskSource: fondo.reveal.mask
        // Sin umbral, lo transparente de la máscara también se vería.
        maskThresholdMin: 0.5
        maskSpreadAtMin: 1.0
    }

    Veil {
        width: parent.width
        y: abajo ? parent.height - height : 0
    }
}
