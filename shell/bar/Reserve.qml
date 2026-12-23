import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"

// Guarda el lugar de la barra para que las ventanas no queden debajo. La barra ocupa la
// pantalla entera y en layer-shell una superficie anclada a los 4 bordes no puede reservar.
// Es invisible y no recibe el mouse.
PanelWindow {
    readonly property bool abajo: Config.c.lugar === "abajo"
    readonly property int alto: Math.round((Config.c.alto + 2 * Config.c.separacion) / 16 * Config.em)

    anchors {
        left: true
        right: true
        top: !abajo
        bottom: abajo
    }
    implicitHeight: alto
    exclusiveZone: alto
    color: "transparent"
    mask: Region {}
    WlrLayershell.namespace: "smooty-reserva"
}
