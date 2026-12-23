import QtQuick
import Quickshell
import "background"
import "bar"

// Arranque: un fondo y una barra por monitor.
ShellRoot {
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
