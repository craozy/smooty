import QtQuick
import Quickshell.Wayland

// La imagen en vivo de una ventana (`captureSource`, un Toplevel) para Alt + Tab. Va aparte: si
// Quickshell no trae ScreencopyView, CambiarVentana muestra el ícono de la app. Aunque cargue, en
// un compositor sin `hyprland-toplevel-export-v1` nunca tiene imagen (`hasContent`).
ScreencopyView {
    live: true
}
