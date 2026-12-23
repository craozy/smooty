import QtQuick

// Fila de Ajustes (`rw`/`rx`): texto a la izquierda y el control a la derecha. Por ahora sin
// dibujo: lo completa otra tarea de la etapa 4.
Item {
    property string label: ""
    property string desc: ""
    property color descColor
    // Ícono a la izquierda; vacío, sin ícono.
    property string icon: ""
    // Como `rx`: solo el contenido, de ancho entero.
    property bool full: false
    // Los marca Group: primera y última fila a la vista.
    property bool first: false
    property bool last: false
    // El control.
    default property alias content: control.data

    Item {
        id: control
    }
}
