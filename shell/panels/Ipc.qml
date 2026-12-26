import QtQuick
import Quickshell
import Quickshell.Io
import "../core"

// Atajos del compositor: `qs -c smooty ipc call <blanco> <función> [argumento]`. Va una sola
// vez en la shell.
Scope {
    // `panel toggle <nombre>`: las claves de DF, más `energia`, `lanzador`, `portapapeles`,
    // `ventanas` (Alt + Tab, sin soltar Alt) y `chuleta` o `atajos` (la chuleta de atajos).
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

    // `alttab next` (Alt + Tab) abre el selector de ventanas o pasa a la siguiente, y `alttab prev`
    // (Alt + Mayús + Tab) a la anterior. Al soltar Alt va a la elegida; donde el compositor avisa
    // al soltar una tecla, `alttab release` hace lo mismo aunque la shell todavía no tenga el teclado.
    IpcHandler {
        target: "alttab"

        function next(): void {
            AltTab.next(1);
        }

        function prev(): void {
            AltTab.next(-1);
        }

        function release(): void {
            AltTab.compositorReleased();
        }
    }

    // `atajos toggle` (Super + / y Super + F1): abre o cierra la chuleta de atajos.
    IpcHandler {
        target: "atajos"

        function toggle(): void {
            Panels.toggle("keys", Panels.focusedScreen());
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
