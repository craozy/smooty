import QtQuick
import Quickshell
import "background"
import "bar"
import "panels"

// Arranque: un fondo y una barra por monitor, y lo que va una sola vez en la shell.
ShellRoot {
    // Recibe las notificaciones del escritorio.
    NotifServer {}

    // Atajos: `qs -c smooty ipc call panel toggle <nombre>`.
    Ipc {}

    // Muestra el OSD cuando cambia el volumen.
    VolumeWatch {}

    Variants {
        model: Quickshell.screens

        Scope {
            id: monitor

            // Lo asigna Variants.
            property var modelData

            Wallpaper {
                screen: monitor.modelData
            }

            Bar {
                screen: monitor.modelData
            }
        }
    }
}
