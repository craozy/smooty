import QtQuick
import "../core"

// Título de la ventana activa ("Ajustes" con esa ventana abierta acá). Se achica hasta lo que entre y se recorta con "…".
Island {
    id: isla

    button: false
    full: Math.min(16 * em, 2 * pad + texto.implicitWidth)
    min: 2 * pad

    Text {
        id: texto
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(0, isla.width - 2 * isla.pad)
        text: Settings.shown && Settings.screen === isla.output ? "Ajustes" : Core.windowTitle || "Escritorio vacío"
        elide: Text.ElideRight
        color: Theme.dim
        font: isla.font(500)
    }
}
