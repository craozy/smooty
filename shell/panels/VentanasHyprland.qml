import QtQuick
import Quickshell.Hyprland

// Las ventanas como las ve Hyprland: la dirección (la del núcleo, sin `0x`) y su Toplevel. Con
// ellas Alt + Tab sabe qué miniatura es de qué ventana aunque haya dos iguales. AltTab la carga
// solo en Hyprland.
QtObject {
    readonly property var lista: Hyprland.toplevels.values.map(t => ({ address: t.address, wayland: t.wayland }))
}
