import QtQuick

// Deslizador de una clave numérica de Config (`rg`). Por ahora sin dibujo: lo completa otra
// tarea de la etapa 4.
Item {
    property string label: ""
    // La clave de Config que cambia.
    property string key: ""
    property real min: 0
    property real max: 100
    property string unit: ""
}
