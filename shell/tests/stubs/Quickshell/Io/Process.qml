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
    // Como Quickshell cuando el programa no arranca (FailedToStart, por ejemplo si no está
    // instalado): solo deja de correr, sin `started` ni `exited`.
    function noArranca() { running = false; }

    Component.onCompleted: {
        Stub.procesos.push(this);
        // `proceso` es solo el del núcleo: `sh -c '"$0" serve; …' smooty-core`.
        if (Array.isArray(command) && command[0] === "sh" && /^"\$0" serve/.test(command[2]))
            Stub.proceso = this;
    }
}
