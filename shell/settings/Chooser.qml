import QtQuick
import Quickshell.Io
import "../core"
import "chooser.js" as C

// Pide un archivo o una carpeta con el selector del sistema.
Item {
    id: chooser

    // "zenity", "kdialog" o vacío si no hay ninguno.
    property string tool: (Core.caps && Core.caps.chooser) || ""

    signal chosen(string path)
    signal unavailable

    function pick(kind, start) {
        if (tool === "") {
            unavailable();
            return;
        }
        // Con uno abierto no se abre otro.
        if (proc.running)
            return;
        proc.command = C.command(kind, tool, start || Config.home);
        proc.running = true;
    }

    Process {
        id: proc
        stdout: StdioCollector {
            id: salida
        }
        // Con otro código, la persona canceló.
        onExited: exitCode => {
            const path = salida.text.replace(/\n$/, "");
            if (exitCode === 0 && path !== "")
                chooser.chosen(path);
        }
    }
}
