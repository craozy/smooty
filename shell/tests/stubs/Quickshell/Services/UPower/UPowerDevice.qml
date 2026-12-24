import QtQuick

// Un dispositivo de mentira, con lo que usa la shell. `percentage` va de 0 a 1, como en Quickshell.
QtObject {
    property bool ready: false
    property bool isPresent: false
    property bool isLaptopBattery: false
    property real percentage: 0
}
