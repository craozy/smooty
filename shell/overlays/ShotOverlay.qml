import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"
import "shot.js" as S

// La capa de captura de un monitor, `ShotOverlay { screen: modelData }`: mientras se elige un
// área cubre la pantalla; después de capturar, el destello y la tarjeta para preguntarle a la IA.
PanelWindow {
    id: capa

    property bool flashing: false
    // La tarjeta de la captura de un área de este monitor.
    readonly property bool conTarjeta: Shot.card !== null && Shot.card.screen === capa.screen.name

    anchors {
        left: true
        right: true
        top: true
        bottom: true
    }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"
    visible: Shot.selecting || flashing || conTarjeta
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "smooty-captura"
    WlrLayershell.keyboardFocus: Shot.selecting ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    // Durante el destello el mouse pasa de largo; con la tarjeta, solo la tarjeta lo recibe.
    mask: Shot.selecting ? null : conTarjeta ? soloTarjeta : nada

    Region {
        id: nada
    }

    Region {
        id: soloTarjeta
        item: tarjeta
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

    ShotCard {
        id: tarjeta

        readonly property var lugar: Shot.card ? S.cardPos(Shot.card, width, height, capa.width, capa.height) : ({ x: 0, y: 0 })

        visible: capa.conTarjeta && !Shot.selecting
        x: lugar.x
        y: lugar.y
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
