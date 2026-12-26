import QtQuick
import Quickshell
import "background"
import "bar"
import "core"
import "overlays"
import "panels"

// Arranque: un fondo y una barra por monitor, y lo que va una sola vez en la shell.
ShellRoot {
    // Recibe las notificaciones del escritorio.
    NotifServer {}

    // Atajos: `qs -c smooty ipc call <blanco> <función>` (panel, shot, rec, lock, dictate).
    Ipc {}

    // La pantalla de bloqueo cubre todos los monitores.
    Lock {}

    // Muestra el OSD cuando cambia el volumen.
    VolumeWatch {}

    // Bloquear, apagar la pantalla y suspender por inactividad.
    Idle {}

    // Manda el aspecto a la pantalla de inicio.
    Login {}

    // Cambia el fondo solo, si está prendida la rotación automática.
    Rotacion {}

    // Avisa cuando los auriculares se quedan con poca batería, aunque el estado no esté en la barra.
    readonly property int _auriculares: Auriculares.level
    // Devuelve No molestar si la shell se cerró en medio de una concentración del Pomodoro.
    readonly property string _temporizador: Temporizador.active
    // Devuelve lo de antes si la shell se cerró con el modo juego prendido, y lo prende solo con
    // un juego (si se eligió).
    readonly property bool _modoJuego: ModoJuego.on

    // La configuración del compositor la arma Gen.
    Component.onCompleted: Gen.start()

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

            // Para elegir el área de una captura.
            ShotOverlay {
                screen: monitor.modelData
            }

            // El OSD del dictado.
            DictadoCapa {
                screen: monitor.modelData
            }
        }
    }
}
