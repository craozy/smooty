pragma Singleton
import QtQuick

// Como el de Quickshell: los dispositivos van en `devices.values`. Sin adaptador, null.
QtObject {
    property var defaultAdapter: null
    property var devices: ({ values: [] })
}
