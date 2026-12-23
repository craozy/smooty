import QtQuick
import "."

QtObject {
    property var command
    property bool running
    property bool stdinEnabled
    property var environment
    property QtObject stdout
    property QtObject stderr
    property var escrito: []

    signal started
    signal exited(int exitCode, int exitStatus)

    function write(data) { escrito.push(data); }

    Component.onCompleted: {
        Stub.procesos.push(this);
        // `proceso` es solo el del núcleo: `smooty-core serve`.
        if (Array.isArray(command) && command[command.length - 1] === "serve")
            Stub.proceso = this;
    }
}
