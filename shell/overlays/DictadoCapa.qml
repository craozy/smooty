import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"

// La capa del OSD del dictado en un monitor, `DictadoCapa { screen: modelData }`: debajo de la
// barra (o encima, con la barra abajo), solo en el monitor con el foco. No toma el teclado ni el
// mouse: lo dictado se escribe donde estaba el foco.
PanelWindow {
    id: capa

    readonly property bool abajo: Config.c.lugar === "abajo"
    readonly property bool aca: Dictado.shown && (Panels.focusedScreen() || Panels.primaryScreen()) === capa.screen.name

    anchors {
        top: !capa.abajo
        bottom: capa.abajo
    }
    margins {
        top: capa.abajo ? 0 : Config.c.alto + 2 * Config.c.separacion
        bottom: capa.abajo ? Config.c.alto + 2 * Config.c.separacion : 0
    }
    exclusionMode: ExclusionMode.Ignore
    implicitWidth: osd.implicitWidth
    implicitHeight: osd.implicitHeight
    color: "transparent"
    visible: aca
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "smooty-dictado"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
    mask: Region {}

    DictadoOsd {
        id: osd
        anchors.fill: parent
    }
}
