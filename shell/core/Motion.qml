pragma Singleton
import QtQuick

// Ajustes de movimiento que usan todos los resortes.
QtObject {
    property real rebote: 50
    property real velocidad: 100
    // Movimiento reducido: todo salta al valor final.
    property bool still: false
}
