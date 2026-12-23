import QtQuick

// Campo de texto de Ajustes (`input.btn`). Por ahora sin dibujo: lo completa otra tarea de la
// etapa 4.
Item {
    property string text: ""
    property string placeholder: ""
    property bool password: false

    // Con Enter o al perder el foco.
    signal accepted(string text)
}
