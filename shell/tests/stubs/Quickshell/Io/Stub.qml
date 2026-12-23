pragma Singleton
import QtQuick

// Deja que el test llegue a lo que cada singleton crea por dentro.
QtObject {
    property var archivo
    property var proceso
}
