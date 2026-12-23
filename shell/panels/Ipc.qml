import QtQuick
import Quickshell.Io
import "../core"

// Atajos del compositor: `qs -c smooty ipc call panel toggle <nombre>`. Los nombres son
// las claves de DF, más `energia`. Va una sola vez en la shell.
IpcHandler {
    target: "panel"

    // Abre el panel en el monitor con el foco, o lo cierra si ya estaba abierto ahí.
    function toggle(name: string): void {
        Panels.toggle(name, Panels.focusedScreen());
    }

    function close(): void {
        Panels.close();
    }
}
