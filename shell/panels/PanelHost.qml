import QtQuick
import "../core"
import "../notch/notch.js" as N
import "morph.js" as M
import "panels.js" as P

// Los paneles de un monitor, encima de las islas: cada uno nace de la isla que lo abre.
// Ocupa la pantalla entera; la máscara de entrada la arma la barra con `area`.
FocusScope {
    id: host

    // Tiene `islands() -> [{sel, zone, island}]`: las islas visibles, en orden.
    property var bar: null
    property string screenName: ""
    // El monitor principal: el que muestra los paneles pedidos sin monitor.
    property bool primary: false
    property var resolveFile: name => Qt.resolvedUrl(P.DF[name].file)

    // Hay algún panel en pantalla, abierto o volviendo a su isla.
    readonly property bool busy: _list.length > 0
    // Hay un panel de verdad abierto (no uno de paso ni uno que vuelve a su isla).
    readonly property bool opened: _cur !== null && _cur.on
    // Hay abierto un panel donde se escribe enseguida (lanzador o portapapeles).
    readonly property bool typing: opened && P.typing(_cur.name)
    // El rectángulo que une todos los paneles.
    readonly property Item area: zona
    readonly property var instances: _list
    // Hay un panel en el lugar del notch.
    readonly property bool notchTaken: _list.some(it => it.fromNotch && it.visible)

    // Tamaño del monitor y ajustes que usa la cuenta de morph.js.
    readonly property var geo: ({
            W: width,
            H: height,
            em: Config.em,
            gap: Config.c.separacion / 16 * Config.em,
            bar: Config.c.alto / 16 * Config.em,
            redondez: Config.c.redondez,
            abajo: Config.c.lugar === "abajo",
            desprende: Config.c.abrir === "desprende",
            notch: Config.c.barra === "notch",
            pest: Config.c.costados === "pestanas",
            nr: N.radius(Config.em, Config.c.redondez, Config.c.alto / 16 * Config.em, Core.rounding)
        })

    // La sombra pide QtQuick.Effects (Qt ≥ 6.5). Si no está, los paneles van sin sombra;
    // cualquier otro error de Shadow.qml se avisa. Con `host` de dueño no se libera al cerrarse el
    // primer panel.
    readonly property Component shadow: {
        const c = Qt.createComponent("Shadow.qml", Component.PreferSynchronous, host);
        if (c.status === Component.Error && !/QtQuick\.Effects/.test(c.errorString()))
            console.warn("Shadow.qml:", c.errorString());
        return c.status === Component.Ready ? c : null;
    }

    // Isla → PanelItem; '@' es el que sale del centro de la pantalla y 'notch', del notch.
    property var _items: ({})
    property var _list: []
    // El panel de verdad abierto (no uno de paso).
    property Item _cur: null

    Keys.onEscapePressed: Panels.close()
    onGeoChanged: relayout()

    // Vuelve a apuntar todos los paneles, por si se movieron las islas o cambió algo.
    function relayout() {
        for (const it of _list)
            it.place();
    }

    // El rectángulo de una isla en este Item, o null si no se ve.
    function rectOf(island) {
        if (!island || !island.visible)
            return null;
        const p = island.mapToItem(host, 0, 0), q = island.mapToItem(host, island.width, island.height);
        return { x: p.x, y: p.y, w: q.x - p.x, h: q.y - p.y };
    }

    function _mine(screen) {
        return screen === screenName || (screen === "" && primary);
    }

    function _open(name) {
        const e = M.source(name, bar ? bar.islands() : []);
        // Los del centro son todos el mismo notch, menos los que van en el medio de la pantalla.
        const key = !e ? "@" : M.hang(geo) && e.zone === 1 && !P.DF[name].mid ? "notch" : e.sel;
        const same = _items[key] || null;
        if (_cur && _cur !== same)
            _cur.shut();
        let it = same;
        if (same) {
            same.retarget(name);
        } else {
            it = panelItem.createObject(host, {
                host: host,
                name: name,
                entry: e,
                isTransient: !!P.DF[name].tr
            });
            it.finished.connect(() => _drop(key, it));
            // Uno de paso no se ve mientras se elige o se hace una captura (saldría en la
            // imagen), y su isla se ve entera.
            it.visible = Qt.binding(() => !(it.isTransient && Shot.active));
            _items[key] = it;
            _list = _list.concat([it]);
            it.start();
        }
        _cur = it.isTransient ? null : it;
        // El foco pudo quedar en otro lado (la ventana de Ajustes): sin él, Esc no llega acá.
        // El campo que el panel ya enfocó lo conserva.
        if (_cur)
            forceActiveFocus();
    }

    function _drop(key, it) {
        if (_items[key] === it)
            delete _items[key];
        _list = _list.filter(x => x !== it);
        if (_cur === it)
            _cur = null;
        it.release();
        it.destroy();
        if (_list.length === 0)
            Panels.settled(screenName);
    }

    function _union() {
        if (!_list.length)
            return { x: 0, y: 0, w: 0, h: 0 };
        let l = Infinity, t = Infinity, r = -Infinity, b = -Infinity;
        for (const it of _list) {
            l = Math.min(l, it.x);
            t = Math.min(t, it.y);
            r = Math.max(r, it.x + it.width);
            b = Math.max(b, it.y + it.height);
        }
        return { x: l, y: t, w: r - l, h: b - t };
    }

    // Al cerrarse Ajustes, el foco vuelve acá: si había un panel abierto, sigue cerrándose con Esc.
    Connections {
        target: Settings

        function onShownChanged() {
            if (!Settings.shown)
                host.forceActiveFocus();
        }
    }

    Connections {
        target: Panels

        function onShownChanged() {
            const s = Panels.shown;
            if (s.name && host._mine(s.screen)) {
                host._open(s.name);
            } else if (host._cur) {
                host._cur.shut();
                host._cur = null;
            }
        }

        function onFlashed(name, screen) {
            if (!host._mine(screen) || Panels.current !== "")
                return;
            const t = host._list.find(it => it.on && it.isTransient && it.name === name);
            if (!t) {
                host._open(name);
                return;
            }
            t.rearm();
            // El aviso que ya se ve pasa al más nuevo, solo en este monitor.
            if (t.content && typeof t.content.take === "function")
                t.content.take();
        }
    }

    Item {
        id: zona

        readonly property var u: host._union()

        x: u.x
        y: u.y
        width: u.w
        height: u.h
    }

    Component {
        id: panelItem

        PanelItem {}
    }
}
