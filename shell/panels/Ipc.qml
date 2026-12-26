import QtQuick
import Quickshell
import Quickshell.Io
import "../core"

// Atajos del compositor: `qs -c smooty ipc call <blanco> <función> [argumento]`. Va una sola
// vez en la shell.
Scope {
    // `panel toggle <nombre>`: las claves de DF, más `energia`, `lanzador` y `portapapeles`.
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

    // `shot area` y `shot screen`.
    IpcHandler {
        target: "shot"

        function area(): void {
            Shot.area();
        }

        function screen(): void {
            Shot.screen();
        }
    }

    // `rec toggle`: empieza o para la grabación.
    IpcHandler {
        target: "rec"

        function toggle(): void {
            Ctl.toggleRec();
        }
    }

    // `lock lock`: bloquea la sesión.
    IpcHandler {
        target: "lock"

        function lock(): void {
            Ctl.lock();
        }
    }

    // `dictate toggle` (Super + H: empieza a escuchar y otra vez termina), y `dictate start` y
    // `dictate stop` para mantener apretado en un compositor que avisa al soltar la tecla.
    IpcHandler {
        target: "dictate"

        function toggle(): void {
            Dictado.toggle();
        }

        function start(): void {
            Dictado.start();
        }

        function stop(): void {
            Dictado.stop();
        }
    }

    // `settings toggle` y `settings open <sección>` (una clave de las secciones, o `fondo`).
    IpcHandler {
        target: "settings"

        // Abre Ajustes en el monitor con el foco, o la cierra donde esté.
        function toggle(): void {
            Settings.toggle("");
        }

        function open(section: string): void {
            Settings.open(section, "");
        }
    }

    // `emojis toggle`: abre o cierra el selector de emojis (Super + .) en el monitor con el foco.
    IpcHandler {
        target: "emojis"

        function toggle(): void {
            Panels.toggle("emoji", Panels.focusedScreen());
        }
    }

    // `juego toggle`: prende o apaga el modo juego (Super + G).
    IpcHandler {
        target: "juego"

        function toggle(): void {
            ModoJuego.toggle();
        }
    }
}
