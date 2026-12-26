pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Wayland
import "../panels/alttab.js" as A
import "../panels/tools.js" as T

// Alt + Tab, como `AT` del prototipo: qué ventana está elegida y cómo se abrió. El panel `alt`
// (CambiarVentana.qml) lo muestra; el atajo del compositor llama a `next` por IPC. Mientras está
// abierto la barra tiene todo el teclado (como con cualquier panel): para no dejarlo tomado, se
// cierra con Esc, al soltar Alt, al perder el foco, al cerrar la última ventana y, si se abrió
// con Alt + Tab y no llega ninguna tecla, al rato (`plazo`).
Singleton {
    id: root

    // Se abrió con Alt + Tab: al soltar Alt se va a la elegida. Si no (desde Ajustes), con Enter
    // o un clic.
    property bool kb: false
    property int sel: 0
    // Lo que espera a que se suelte Alt sin que llegue ninguna tecla, en ms: si Alt se soltó antes
    // de que la shell tomara el teclado, ese aviso no llega nunca.
    property int plazo: 8000

    readonly property bool open: Panels.current === "alt"
    // Las ventanas que ve Quickshell.
    readonly property var _tops: ToplevelManager.toplevels ? ToplevelManager.toplevels.values : []
    // El núcleo no manda la lista (no está, es uno viejo o no sabe leerla en este compositor),
    // pero Quickshell ve ventanas: se usan esas, sin escritorio ni orden de uso.
    readonly property bool soloQuickshell: Core.windows.length === 0 && _tops.length > 0
    // Las ventanas, en orden (ver alttab.js), y el Toplevel de Quickshell de cada una (o null):
    // para la miniatura y, si el núcleo no puede, para enfocarla y cerrarla.
    readonly property var list: A.order(soloQuickshell ? A.fromToplevels(_tops) : Core.windows, Core.outputs, Config.c.atSolo === "si")
    readonly property var toplevels: A.match(list, _tops)

    // La ventana elegida (su id), para seguirla si cambia la lista.
    property string _id: ""
    // Hubo ventanas mientras estuvo abierto: si se cierra la última, se cierra.
    property bool _habia: false

    // El atajo del compositor (Alt + Tab, `d` = 1; Alt + Mayús + Tab, -1): abre, o pasa a la
    // siguiente si ya está abierto.
    function next(d) {
        if (open) {
            kb = true;
            step(d);
            return;
        }
        start(true, "");
        if (d < 0 && list.length > 1)
            _elegir(list.length - 1);
    }

    // Abre en el monitor `screen` (vacío: el que tiene el foco) con la anterior elegida.
    function start(conAlt, screen) {
        if (Ctl.locked)
            return;
        _elegir(A.first(list));
        _habia = list.length > 0;
        if (!open)
            Panels.toggle("alt", screen || Panels.focusedScreen());
        kb = open && conAlt;
        touch();
    }

    function step(d) {
        _elegir(T.step(sel, list.length, d));
        touch();
    }

    function select(i) {
        if (i >= 0 && i < list.length)
            _elegir(i);
    }

    // Va a la ventana `i`: se cierra y le pide al núcleo que la enfoque (cambiando de escritorio
    // si hace falta); sin núcleo, con el Toplevel.
    function go(i) {
        const w = list[i] || null, t = toplevels[i] || null;
        cancel();
        if (w && !(w.id !== "" && Core.focusWindow(w.id)) && t)
            t.activate();
    }

    function cancel() {
        kb = false;
        if (open)
            Panels.close();
    }

    // Se soltó Alt: va a la elegida si se abrió con Alt + Tab.
    function released() {
        if (kb && open)
            go(sel);
    }

    // Cierra la ventana elegida; el panel sigue abierto con las demás.
    function closeSelected() {
        const w = list[sel] || null, t = toplevels[sel] || null;
        if (w && !(w.id !== "" && Core.closeWindow(w.id)) && t)
            t.close();
        touch();
    }

    // Llegó una tecla: vuelve a esperar a que se suelte Alt.
    function touch() {
        if (kb && open)
            reloj.restart();
        else
            reloj.stop();
    }

    function _elegir(i) {
        sel = Math.max(0, i);
        _id = list[sel] ? list[sel].id : "";
    }

    onListChanged: {
        if (!open)
            return;
        if (list.length > 0)
            _habia = true;
        else if (_habia)
            cancel();
        _elegir(A.keep(list, _id, sel));
    }
    onOpenChanged: {
        if (open)
            return;
        kb = false;
        _habia = false;
        reloj.stop();
    }
    onKbChanged: touch()

    Timer {
        id: reloj
        interval: root.plazo
        onTriggered: root.cancel()
    }
}
