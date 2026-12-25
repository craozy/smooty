pragma Singleton
import QtQuick
import Quickshell
import "dirs.js" as D

// Estado de los botones del Centro de control que no dependen del sistema.
Singleton {
    id: root

    // `Date.now()` del comienzo de la grabación; 0 = no graba.
    property real rec: 0
    // No dejar que la pantalla se apague.
    property bool awake: false
    // La sesión está bloqueada: lo muestra Lock y lo vuelve a false al desbloquear.
    property bool locked: false
    // El compositor confirmó que el bloqueo cubre todas las pantallas (`WlSessionLock.secure`,
    // lo copia Lock).
    property bool secure: false

    // El próximo cambio de fondo del monitor `screen` crece desde (x, y): donde se eligió.
    signal wallFrom(string screen, real x, real y)
    // Pasa ya al fondo siguiente de la rotación automática ("Siguiente"); lo hace Rotacion.
    signal nextWall()
    // La rotación automática acaba de cambiar el fondo (el botón de la rotación da una vuelta).
    signal wallRotated()

    // Todo lo que pone un fondo avisa antes con `wallFrom`: si había un fondo de la web bajando,
    // ya no es el último elegido y no se pone al terminar.
    onWallFrom: Core.webDropPick()

    // Bloquea la sesión: antes cierra el panel abierto y la captura que se estaba eligiendo.
    function lock() {
        if (locked)
            return;
        Panels.close();
        Shot.cancel();
        locked = true;
    }

    // La isla cambia enseguida, sin esperar al núcleo; si el pedido no salió (el núcleo no
    // corre), no queda en "grabando". Con la sesión bloqueada no hace nada.
    function toggleRec() {
        if (locked)
            return;
        if (rec) {
            rec = 0;
            Core.record(false, "", "");
        } else if (Core.record(true, Panels.focusedScreen(), Dirs.recFile(new Date()))) {
            rec = Date.now();
        }
    }

    // El núcleo dice si de verdad se graba; al guardar el archivo, se avisa. También pone el fondo
    // de la web que se tocó, desde su miniatura o, sin ella, desde el centro del monitor.
    Connections {
        target: Core

        function onWebChosen(screen, point, path) {
            const s = Quickshell.screens.find(x => x.name === screen);
            const p = point || { x: s ? s.width / 2 : 0, y: s ? s.height / 2 : 0 };
            root.wallFrom(screen, p.x, p.y);
            Config.set("fondoPropio", path);
            Config.set("semilla", 0);
        }

        function onRecChanged() {
            if (Core.rec.on) {
                if (!root.rec)
                    root.rec = Date.now();
                return;
            }
            root.rec = 0;
            // La carpeta del archivo, que puede no ser la de ahora (una grabación de antes).
            if (Core.rec.path !== "")
                Notifs.push({
                    id: "smooty",
                    appName: "Smooty",
                    summary: I18n.t("Grabación guardada"),
                    body: D.relHome(Core.rec.path.replace(/\/[^\/]*$/, ""), Config.home),
                    symbol: "videocam"
                }, null);
        }
    }
}
