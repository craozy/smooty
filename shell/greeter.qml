import QtQuick
import Quickshell
import "greeter"
import "greeter/greeter.js" as G

// La pantalla de inicio de Smooty: la arranca `smooty-greeter` (`qs -p <esta carpeta>/greeter.qml`)
// como el usuario `greeter`, dentro de un compositor mínimo, y habla con greetd. Es una
// configuración aparte de la shell: no usa el núcleo ni `~/.config/smooty`. Está acá y no en
// `greeter/` porque Quickshell no deja importar nada de afuera de la carpeta de este archivo, y
// la pantalla usa `bar/`, `overlays/` y `panels/`.
// Con `SMOOTY_GREETER_PREVIEW=1` es la vista previa de Ajustes: no le habla a greetd.
ShellRoot {
    id: root

    // El monitor donde estaba el mouse al arrancar (el primero que lo vio), o vacío.
    property string claimed: ""
    readonly property string cardScreen: G.cardScreen(Quickshell.screens.map(s => s.name), claimed)

    GreeterState {
        id: estado
        preview: Quickshell.env("SMOOTY_GREETER_PREVIEW") === "1"
        onQuit: Qt.quit()
    }

    Variants {
        model: Quickshell.screens

        Greeter {
            // Lo asigna Variants.
            property var modelData

            screen: modelData
            // Con otro nombre: `st: st` sería la propiedad de Greeter, no el id.
            st: estado
            card: !!modelData && modelData.name === root.cardScreen
            onHovered: {
                if (root.claimed === "")
                    root.claimed = modelData.name;
            }
        }
    }
}
