import QtQuick

// Lista desplegable de Ajustes (`select`). Por ahora sin dibujo: lo completa otra tarea de la
// etapa 4.
Item {
    // [[valor, texto]].
    property var options: []
    // El valor elegido.
    property var current
    // La capa de la ventana donde se abre la lista.
    property Item overlay: null

    signal picked(var value)
}
