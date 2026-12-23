import QtQuick

// Interruptor de Ajustes (`.swi`). Por ahora sin dibujo: lo completa otra tarea de la etapa 4.
// Sin `enabled`, no responde.
Item {
    property bool checked: false

    signal toggled
}
