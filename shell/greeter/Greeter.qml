import QtQuick
import Quickshell
import Quickshell.Wayland

// La pantalla de inicio en un monitor: una capa `Overlay` que lo cubre entero. Solo la del monitor
// con la tarjeta toma el teclado.
PanelWindow {
    id: win

    property var st
    property bool card: false

    signal hovered

    anchors {
        left: true
        right: true
        top: true
        bottom: true
    }
    exclusionMode: ExclusionMode.Ignore
    color: Look.surface
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "smooty-inicio"
    WlrLayershell.keyboardFocus: card ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

    // Para `smooty-greeter`: la pantalla de inicio ya tiene ventana.
    Component.onCompleted: st.ready()

    GreeterView {
        anchors.fill: parent
        focus: true
        st: win.st
        card: win.card
        onHovered: win.hovered()
    }
}
