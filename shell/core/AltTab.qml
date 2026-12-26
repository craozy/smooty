pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Wayland
import "../panels/alttab.js" as A
import "../panels/tools.js" as T

// Alt + Tab, como `AT` del prototipo: qué ventana está elegida y cómo se abrió. El panel `alt`
// (CambiarVentana.qml) lo muestra; el atajo del compositor llama a `next` por IPC y, donde el
// compositor avisa al soltar una tecla, a `compositorReleased` al soltar Alt. Mientras está
// abierto la barra tiene todo el teclado (como con cualquier panel): para no dejarlo tomado, se
// cierra con Esc, al soltar Alt, con la primera tecla sin Alt, al perder el foco, al cerrar la
// última ventana y, si se abrió con Alt + Tab y no llega ninguna tecla, al rato (`plazo`).
Singleton {
    id: root

    // Se abrió con Alt + Tab: al soltar Alt se va a la elegida. Si no (desde Ajustes o con
    // `panel toggle alt`), con Enter o un clic.
    property bool kb: false
    property int sel: 0
    // Lo que espera, sin que llegue ninguna tecla, a que se suelte Alt, en ms: si Alt se soltó
    // antes de que la shell tomara el teclado y el compositor no lo avisa, ese aviso no llega nunca.
    // Al cumplirse cancela: nunca hace nada con una tecla.
    property int plazo: 4000
    // Un `released` que llega con el selector cerrado vale para un `next` que llegue hasta tantos
    // ms después: en un Alt + Tab rápido las dos llamadas pueden llegar en cualquier orden.
    property int junto: 300
    // Mientras el compositor no avisó al soltar Alt (Niri, Sway y MangoWC no lo hacen; Hyprland,
    // hasta que se ve que sí), un Alt + Tab rápido (Alt suelto antes de que la shell tomara el
    // teclado) no se nota: si tantos ms después de abrirlo con el atajo no llegó ninguna tecla (ni
    // apretada ni soltada), ni otro Alt + Tab, ni el puntero se movió encima, va a la elegida. Con
    // Alt apretado sin tocar nada ese rato, también.
    property int autoIr: 450

    readonly property bool open: Panels.current === "alt"
    // Las ventanas que ve Quickshell.
    readonly property var _tops: ToplevelManager.toplevels ? ToplevelManager.toplevels.values : []
    // El núcleo no manda la lista (no está, es uno viejo o no sabe leerla en este compositor),
    // pero Quickshell ve ventanas: se usan esas, sin escritorio ni orden de uso.
    readonly property bool soloQuickshell: Core.windows.length === 0 && _tops.length > 0
    // Las ventanas, en orden (ver alttab.js), y el Toplevel de Quickshell de cada una (o null):
    // para la miniatura y, si el núcleo no puede, para enfocarla y cerrarla. En Hyprland, el de
    // cada dirección.
    // Las tres cosas salen juntas de una sola cuenta, así nunca se ven de dos listas distintas
    // (la miniatura de una ventana no se pierde un momento cuando llega otra lista): {list, tops,
    // claves (ver `A.key`)}.
    readonly property var todo: {
        const l = A.order(soloQuickshell ? A.fromToplevels(_tops) : Core.windows, Core.outputs, Config.c.atSolo === "si");
        return { list: l, tops: A.match(l, _tops, _hyprland ? _hyprland.lista : []), claves: l.map(A.key) };
    }
    readonly property var list: todo.list
    readonly property var toplevels: todo.tops

    // La ventana elegida (su clave, ver `A.key`), para seguirla si cambia la lista.
    property string _id: ""
    // Hubo ventanas mientras estuvo abierto: si se cierra la última, se cierra.
    property bool _habia: false
    // Lo abre `start`; si se abre de otra forma (`panel toggle alt`), es como desde Ajustes.
    property bool _abriendo: false
    // Cuándo llegó un `alttab release` con el selector cerrado (ms desde 1970).
    property real _soltado: 0
    // Cuándo fue la shell a la elegida de un Alt + Tab abierto con el atajo sin que el compositor
    // avisara (ms desde 1970; 0 si fue por el aviso): el `alttab release` que llegue enseguida es
    // el de ese Alt + Tab, no uno para el siguiente.
    property real _fue: 0
    // El compositor avisa al soltar Alt: ya llegó `alttab release` en un Alt + Tab (en esta
    // sesión). Que sea Hyprland, donde el núcleo pone ese atajo, no alcanza: no se sabe si el
    // compositor lo manda después de Tab hasta verlo.
    property bool _avisa: false
    readonly property bool avisaAlSoltar: _avisa
    // Las ventanas de Quickshell.Hyprland ({lista: [{address, wayland}]}), solo en Hyprland.
    property QtObject _hyprland: null
    readonly property bool _esHyprland: Core.compositor === "hyprland"

    // El atajo del compositor (Alt + Tab, `d` = 1; Alt + Mayús + Tab, -1): abre, o pasa a la
    // siguiente si ya está abierto. Si Alt ya se soltó (llegó `released` recién), va directo.
    function next(d) {
        // Abierto en un monitor que ya no está: se cierra y se abre en otro.
        if (open && _pantalla(Panels.shown.screen) !== Panels.shown.screen)
            cancel();
        if (open) {
            kb = true;
            step(d);
            return;
        }
        if (Date.now() - _soltado < junto) {
            // El aviso de soltar Alt de este Alt + Tab, llegado antes que el atajo.
            _soltado = 0;
            _avisa = true;
            go(d < 0 ? list.length - 1 : A.first(list));
            return;
        }
        start(true, "");
        if (open && d < 0 && list.length > 1)
            _elegir(list.length - 1);
        if (open && !avisaAlSoltar)
            irSolo.restart();
    }

    // Abre en el monitor `screen` (vacío o uno que no está: el que tiene el foco o el primero)
    // con la anterior elegida.
    function start(conAlt, screen) {
        const s = _pantalla(screen);
        if (Ctl.locked || s === "")
            return;
        _elegir(A.first(list));
        _habia = list.length > 0;
        if (!open) {
            _abriendo = true;
            Panels.toggle("alt", s);
            _abriendo = false;
        }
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
        if (kb && open)
            _fue = Date.now();
        cancel();
        if (w && !(w.id !== "" && Core.focusWindow(w.id)) && t)
            t.activate();
    }

    function cancel() {
        kb = false;
        if (open)
            Panels.close();
    }

    // `alttab release`: el compositor avisa que se soltó Alt. En un Alt + Tab abierto con el
    // atajo, va a la elegida. Abierto de otra forma, nada. Si la shell recién fue (vio soltar Alt
    // antes), es el aviso de ese y no hace nada más. Si no, con el selector cerrado, lo anota para
    // el `next` que puede llegar enseguida. El primer caso, el tercero y el `next` que usa lo
    // anotado dicen que el compositor avisa (`avisaAlSoltar`).
    function compositorReleased() {
        if (kb && open) {
            _avisa = true;
            go(sel);
            // Este aviso ya se usó: no queda ninguno por llegar de este Alt + Tab.
            _fue = 0;
        } else if (open) {
            return;
        } else if (Date.now() - _fue < junto) {
            _fue = 0;
            _avisa = true;
        } else {
            _soltado = Date.now();
        }
    }

    // Se soltó Alt (la shell lo vio con el teclado): va a la elegida si se abrió con Alt + Tab.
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

    // Llegó una tecla, otro Alt + Tab o se movió el puntero: Alt sigue apretado (ya no va solo a
    // la elegida) y vuelve a esperar a que se suelte.
    function touch() {
        irSolo.stop();
        if (kb && open)
            reloj.restart();
        else
            reloj.stop();
    }

    function _elegir(i) {
        sel = Math.max(0, i);
        _id = list[sel] ? A.key(list[sel]) : "";
    }

    // `screen` si está conectado; si no, el que tiene el foco o el primero; "" sin monitores.
    function _pantalla(screen) {
        const nombres = Quickshell.screens.map(x => x.name);
        for (const s of [screen, Panels.focusedScreen()]) {
            if (s && nombres.indexOf(s) >= 0)
                return s;
        }
        return nombres.length > 0 ? nombres[0] : "";
    }

    // Las direcciones de Hyprland van aparte: Quickshell.Hyprland solo se carga en Hyprland (en
    // otro compositor avisaría que no lo encuentra), y si Quickshell no lo trae, no hace falta.
    function _cargarHyprland() {
        if (_hyprland) {
            _hyprland.destroy();
            _hyprland = null;
        }
        if (!_esHyprland)
            return;
        const c = Qt.createComponent("../panels/VentanasHyprland.qml");
        if (c.status === Component.Ready)
            _hyprland = c.createObject(root);
        else if (c.status === Component.Error && !/Hyprland/.test(c.errorString()))
            console.warn("VentanasHyprland.qml:", c.errorString());
    }

    on_EsHyprlandChanged: _cargarHyprland()
    Component.onCompleted: _cargarHyprland()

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
        if (open) {
            // Abierto sin `start` (`panel toggle alt`): la anterior elegida, sin esperar a Alt.
            if (!_abriendo) {
                kb = false;
                _elegir(A.first(list));
                _habia = list.length > 0;
            }
            return;
        }
        kb = false;
        _habia = false;
        reloj.stop();
        irSolo.stop();
    }
    onKbChanged: touch()

    Timer {
        id: irSolo
        interval: root.autoIr
        onTriggered: {
            if (root.kb && root.open)
                root.go(root.sel);
        }
    }

    Timer {
        id: reloj
        interval: root.plazo
        onTriggered: root.cancel()
    }
}
