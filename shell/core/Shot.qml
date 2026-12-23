pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io
import "../overlays/shot.js" as S
import "dirs.js" as D

// Capturas de pantalla: el estado que miran las capas de selección de cada monitor, y la
// captura con grim, que además queda copiada.
Singleton {
    id: root

    // Se está eligiendo un área en alguna pantalla.
    property bool selecting: false
    // Hay una captura en curso.
    property bool busy: false

    // Se hizo una captura en ese monitor: el destello.
    signal flashed(string screen)

    // La captura en curso: qué se le pide a grim y con qué se avisa.
    property var _toma: null

    // Empieza a elegir un área. Con la sesión bloqueada no hace nada.
    function area() {
        if (Ctl.locked || busy)
            return;
        Panels.close();
        selecting = true;
    }

    function cancel() {
        selecting = false;
    }

    // Captura el monitor con foco.
    function screen() {
        if (Ctl.locked || busy)
            return;
        const monitor = _monitor(Panels.focusedScreen() || Panels.primaryScreen());
        if (!monitor)
            return;
        const habiaPanel = Panels.current !== "";
        if (habiaPanel)
            Panels.close();
        selecting = false;
        _empezar({
            flag: "-o",
            value: monitor.name,
            screen: monitor.name,
            size: S.label({ w: monitor.width, h: monitor.height }),
            symbol: "screenshot_monitor"
        }, habiaPanel ? S.DELAY_PANEL : S.DELAY);
    }

    // Captura el rectángulo (x, y, w, h) del monitor `screenName`, en px de ese monitor.
    function capture(screenName, x, y, w, h) {
        const r = { x: x, y: y, w: w, h: h };
        const monitor = _monitor(screenName);
        if (busy || !monitor || !S.valid(r))
            return;
        selecting = false;
        _empezar({
            flag: "-g",
            value: S.geometry(monitor, r),
            screen: screenName,
            size: S.label(r),
            symbol: "screenshot_region"
        }, S.DELAY);
    }

    function _monitor(name) {
        const l = Quickshell.screens;
        for (let i = 0; i < l.length; i++) {
            if (l[i].name === name)
                return l[i];
        }
        return null;
    }

    function _empezar(toma, espera) {
        busy = true;
        _toma = toma;
        demora.interval = espera;
        demora.restart();
    }

    function _avisar(summary, body, symbol) {
        Notifs.push({ id: 0, summary: summary, body: body, symbol: symbol }, null);
    }

    Timer {
        id: demora
        onTriggered: {
            // Se bloqueó mientras esperaba: no se captura.
            if (Ctl.locked) {
                root.busy = false;
                return;
            }
            grim.command = S.command(root._toma.flag, root._toma.value, Dirs.shotFile(new Date()), Dirs.shots);
            grim.running = true;
        }
    }

    Process {
        id: grim
        objectName: "captura"
        stderr: StdioCollector {
            id: errores
        }
        onExited: exitCode => {
            if (exitCode === 0) {
                root.flashed(root._toma.screen);
                root._avisar("Captura copiada", root._toma.size + ", también en " + D.relHome(Dirs.shots, Config.home), root._toma.symbol);
            } else {
                root._avisar("No se pudo hacer la captura", S.failBody(errores.text), "broken_image");
            }
            root.busy = false;
        }
    }
}
