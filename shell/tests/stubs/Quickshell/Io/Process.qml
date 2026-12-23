import QtQuick
import "."

QtObject {
    property var command
    property bool running
    property bool stdinEnabled
    property QtObject stdout
    property var escrito: []

    signal started
    signal exited(int exitCode, int exitStatus)

    function write(data) { escrito.push(data); }

    Component.onCompleted: Stub.proceso = this
}
