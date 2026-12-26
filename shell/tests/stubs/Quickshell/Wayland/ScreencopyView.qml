import QtQuick

// La imagen de una ventana o un monitor: el test pone `hasContent` y `sourceSize`.
Item {
    property var captureSource: null
    property bool live: false
    property bool paintCursor: false
    property bool hasContent: false
    property size sourceSize: Qt.size(0, 0)
}
