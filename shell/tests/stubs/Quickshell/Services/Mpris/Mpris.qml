pragma Singleton
import QtQuick

QtObject {
    // Como el ObjectModel de Quickshell: los reproductores van en `values`. El test
    // lo asigna entero para que avise el cambio.
    property var players: ({ values: [] })
}
