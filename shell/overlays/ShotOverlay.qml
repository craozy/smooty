import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"
import "shot.js" as S

// La capa de captura de un monitor, `ShotOverlay { screen: modelData }`: mientras se elige un
// área cubre la pantalla; después de capturar, el destello.
PanelWindow {
    id: capa

    property bool flashing: false

    anchors {
        left: true
        right: true
        top: true
        bottom: true
    }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"
    visible: Shot.selecting || flashing
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "smooty-captura"
    WlrLayershell.keyboardFocus: Shot.selecting ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    // Durante el destello el mouse pasa de largo.
    mask: Shot.selecting ? null : nada

    Region {
        id: nada
    }

    Connections {
        target: Shot
        function onFlashed(screen) {
            if (screen !== capa.screen.name || Motion.still)
                return;
            capa.flashing = true;
            destello.restart();
        }
    }

    ShotArea {
        anchors.fill: parent
        active: Shot.selecting
        onChosen: (x, y, w, h) => Shot.capture(capa.screen.name, x, y, w, h)
        onCancelled: Shot.cancel()
    }

    Rectangle {
        id: blanco
        anchors.fill: parent
        visible: capa.flashing
        color: "white"
        opacity: 0

        NumberAnimation {
            id: destello
            target: blanco
            property: "opacity"
            from: .6
            to: 0
            duration: S.FLASH
            onFinished: capa.flashing = false
        }
    }
}
