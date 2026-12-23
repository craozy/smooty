import QtQuick

// La ventana de Ajustes en la superficie de una barra. Por ahora vacío: lo completa otra tarea
// de la etapa 4.
Item {
    id: host

    // La barra (Bar) de este monitor.
    property var bar
    // Abierta en este monitor, o cerrándose acá.
    readonly property bool visibleHere: false
    // Lo que entra en la máscara de la barra mientras se ve.
    readonly property Item region: host
}
