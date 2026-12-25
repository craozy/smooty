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
    // Hay una captura en curso, hasta que termina su destello.
    property bool busy: false
    // Se elige o se captura: los paneles de paso (OSD, aviso) no se ven, para no salir en la imagen.
    readonly property bool active: selecting || busy

    // Se hizo una captura en ese monitor: el destello.
    signal flashed(string screen)

    // La tarjeta después de capturar un área, con "Preguntar a la IA": la imagen, el monitor, el
    // área (en px del monitor) y su medida; null si no se ve. Se va sola a los 10 s.
    property var card: null
    // El mouse está sobre la tarjeta: no se va.
    property bool holding: false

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

    // Abre el asistente con la captura de la tarjeta.
    function ask() {
        const c = card;
        if (!c)
            return;
        dismiss();
        Ia.askShot(c.file, c.screen);
    }

    function dismiss() {
        card = null;
        holding = false;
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
            symbol: "screenshot_region",
            rect: r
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
        dismiss();
        busy = true;
        _toma = toma;
        demora.interval = espera;
        demora.restart();
    }

    // Como los demás avisos propios (Ctl).
    function _avisar(summary, body, symbol) {
        Notifs.push({ id: "smooty", appName: "Smooty", summary: summary, body: body, symbol: symbol }, null);
    }

    Timer {
        id: demora
        onTriggered: {
            // Se bloqueó mientras esperaba: no se captura.
            if (Ctl.locked) {
                root.busy = false;
                return;
            }
            root._toma.file = Dirs.shotFile(new Date());
            grim.command = S.command(root._toma.flag, root._toma.value, root._toma.file, Dirs.shots);
            grim.running = true;
        }
    }

    // La tarjeta se va sola, salvo con el mouse encima.
    Timer {
        interval: 10000
        running: root.card !== null && !root.holding
        onTriggered: root.dismiss()
    }

    // El destello lo dibuja la capa de cada monitor; recién cuando termina se libera.
    Timer {
        id: fin
        interval: S.FLASH
        onTriggered: root.busy = false
    }

    Process {
        id: grim
        objectName: "captura"
        stderr: StdioCollector {
            id: errores
        }
        onExited: exitCode => {
            const copiada = exitCode === 0;
            if (!copiada && exitCode !== S.COPY_FAILED) {
                root._avisar(I18n.t("No se pudo hacer la captura"), S.failBody(errores.text, I18n.t), "broken_image");
                root.busy = false;
                return;
            }
            root.flashed(root._toma.screen);
            // Un área, con el asistente y "Preguntar sobre la pantalla" prendidos: la tarjeta.
            const t = root._toma, fn = Config.c.ia.funciones;
            if (t.rect && fn.captura === 1 && fn.asistente === 1)
                root.card = { file: t.file, screen: t.screen, x: t.rect.x, y: t.rect.y, w: t.rect.w, h: t.rect.h, size: t.size, copied: copiada };
            if (copiada)
                root._avisar(I18n.t("Captura copiada"), I18n.t("{0}, también en {1}", root._toma.size, D.relHome(Dirs.shots, Config.home)), root._toma.symbol);
            else
                root._avisar(I18n.t("Captura guardada"), D.relHome(root._toma.file, Config.home), root._toma.symbol);
            if (Motion.still)
                root.busy = false;
            else
                fin.restart();
        }
    }
}
