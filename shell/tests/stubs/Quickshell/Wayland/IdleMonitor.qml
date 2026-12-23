import QtQuick

// El test pone `isIdle` para simular la inactividad.
QtObject {
    property real timeout
    property bool enabled: true
    property bool respectInhibitors
    property bool isIdle
}
