pragma Singleton
import QtQuick

// Deja que el test llegue a lo que cada singleton crea por dentro.
QtObject {
    property var archivo
    property var respaldo
    property var proceso
    // Rutas escritas con FileView.setText, en orden.
    property var escrituras: []
}
