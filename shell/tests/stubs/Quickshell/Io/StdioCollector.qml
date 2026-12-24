import QtQuick

// Junta la salida de un proceso: el test pone `text` y avisa `streamFinished`.
QtObject {
    property string text
    property bool waitForEnd
    signal streamFinished
}
