import QtQuick
import Quickshell
import "greeter.js" as G

// La pantalla de inicio de Smooty: la arranca `smooty-greeter` (`qs -p <esta carpeta>/shell.qml`)
// como el usuario `greeter`, dentro de un compositor mínimo, y habla con greetd. Es una
// configuración aparte de la shell: no usa el núcleo ni `~/.config/smooty`.
// Con `SMOOTY_GREETER_PREVIEW=1` es la vista previa de Ajustes: no le habla a greetd.
ShellRoot {
    id: root

    // El monitor donde estaba el mouse al arrancar (el primero que lo vio), o vacío.
    property string claimed: ""
    readonly property string cardScreen: G.cardScreen(Quickshell.screens.map(s => s.name), claimed)

    GreeterState {
        id: st
        preview: Quickshell.env("SMOOTY_GREETER_PREVIEW") === "1"
        onQuit: Qt.quit()
    }

    Variants {
        model: Quickshell.screens

        Greeter {
            // Lo asigna Variants.
            property var modelData

            screen: modelData
            st: st
            card: !!modelData && modelData.name === root.cardScreen
            onHovered: {
                if (root.claimed === "")
                    root.claimed = modelData.name;
            }
        }
    }
}
