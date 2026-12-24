import QtQuick
import Quickshell
import "core.js" as K

// Manda el aspecto a la pantalla de inicio: un segundo después de cada cambio de la letra, la
// forma, el movimiento, la sesión, el teclado o las opciones de Inicio de sesión, después de
// leer config.json y cuando cambia el compositor.
Scope {
    id: root

    // Cambia solo cuando cambia lo que hay que mandar. Vacío hasta leer config.json.
    readonly property string _look: Config.leido ? JSON.stringify(K.greeterLook(Config.c, Core.compositor, I18n.lang)) : ""

    on_LookChanged: {
        if (_look)
            mandar.restart();
    }

    Connections {
        target: Core

        function onCompositorChanged() {
            if (root._look)
                mandar.restart();
        }
    }

    Timer {
        id: mandar
        interval: 1000
        onTriggered: Core.greeterSync(JSON.parse(root._look))
    }
}
