import QtQuick

// Sección de mentira para tst_settings_window: una tarjeta de Módulos bien abajo, para ver que la
// búsqueda baja hasta ella.
Column {
    property var win

    Item {
        width: 10
        height: 2000
    }

    Item {
        objectName: "mc-clock"
        width: 10
        height: 1000
    }
}
