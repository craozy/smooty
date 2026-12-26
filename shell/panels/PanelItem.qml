import QtQuick
import Quickshell.Widgets
import "../core"
import "../notch"
import "morph.js" as M
import "panels.js" as P

// Un panel que nace de su isla y vuelve a ella al cerrarse, como un `.panel` del prototipo.
// Lo crea PanelHost, uno por isla de origen.
Item {
    id: pi

    readonly property var th: Theme.of(pi)

    // Los asigna PanelHost.
    property var host: null
    property string name: ""
    // La entrada de `bar.islands()` de la que sale, o null si sale del centro.
    property var entry: null
    // Se cierra solo (OSD, aviso).
    property bool isTransient: false

    // Abierto; false mientras vuelve a la isla.
    property bool on: true
    // El fantasma es el contenido del panel anterior, no la isla.
    property bool old: false

    readonly property Item island: entry ? entry.island : null
    // Hacia dónde se abre: 'l', 'c' o 'r'.
    readonly property string side: M.anchor(name, entry ? entry.zone : undefined)
    readonly property var geo: host ? host.geo : ({})
    // Cuelga del borde de la pantalla, como el notch; los que van en el medio, nunca.
    readonly property bool hang: M.hang(geo) && !(P.DF[name] && P.DF[name].mid)
    // Sale del notch entero, no de una isla.
    readonly property bool fromNotch: hang && !!entry && entry.zone === 1
    // Los colores del panel (ver `Theme.of`).
    readonly property var paleta: geo.notch && Config.c.ncolor === "negro" ? Theme.black : null
    readonly property Item content: _cur.content
    // El contenido puede pedir que un panel de paso no se cierre todavía (`hold`).
    readonly property bool held: !!content && content.hold === true

    // Ya volvió a la isla: PanelHost lo destruye.
    signal finished

    // Qué Slot tiene el contenido actual; el otro es el fantasma viejo.
    property int _turn: 0
    readonly property Item _cur: _turn === 0 ? slotA : slotB
    readonly property Item _old: _turn === 0 ? slotB : slotA
    // El último rectángulo conocido de la isla, por si deja de verse.
    property var _src: null
    property bool _gone: false
    // Las islas que reemplaza: la suya o, si sale del notch, todas las del centro.
    property var _islands: []

    readonly property string _flush: _src ? _src.flush : ""
    readonly property var f: M.frame({
        x: sx.value, y: sy.value, w: sw.value, h: sh.value, r: sr.value, o: so.value
    }, {
        a: side, on: on, old: old, abajo: !!geo.abajo, desprende: !!geo.desprende,
        targetW: sw.target, inW: _cur.width, ghostW: old ? _old.width : _ghostW,
        flush: _flush, gx: _src && !old ? _src.gx : 0, W: geo.W,
        // El rebote al volver no corta lo que muestra el notch.
        minH: hang && !on ? geo.bar : 0
    })

    readonly property real _ghostW: fromNotch && _src ? _src.w : island ? island.width : 0

    // El contenido viejo ya no se ve: se suelta.
    readonly property bool _oldGone: old && f.ghostOpacity <= 0
    on_OldGoneChanged: {
        if (_oldGone)
            _old.file = "";
    }

    x: f.x
    y: f.y
    width: f.w
    height: f.h

    // Arranca en la píldora de la isla y apunta al panel.
    function start() {
        const r = M.rest(_source(), geo);
        sx.jump(r.x);
        sy.jump(r.y);
        sw.jump(r.w);
        sh.jump(r.h);
        sr.jump(r.r);
        se.jump(r.e);
        so.jump(r.o);
        _cur.file = host.resolveFile(name);
        place();
    }

    // Recalcula adónde van los resortes: el panel abierto o la isla.
    function place() {
        const src = _source();
        let t;
        if (on) {
            _cur.boxW = M.target(name, side, src, geo, 0, _cur.wide).w;
            _cur.maxH = M.maxHeight(geo);
            t = M.target(name, side, src, geo, _cur.fullH, _cur.wide);
        } else {
            t = M.rest(src, geo);
        }
        sx.target = t.x;
        sy.target = t.y;
        sw.target = t.w;
        sh.target = t.h;
        sr.target = t.r;
        se.target = t.e;
        so.target = t.o;
    }

    // Pasa a mostrar otro panel desde la misma isla: el contenido actual queda de fantasma.
    function retarget(next) {
        so.jump(0);
        _turn = 1 - _turn;
        // Si ya había un fantasma viejo, se descarta.
        _cur.file = "";
        old = true;
        name = next;
        isTransient = !!P.DF[next].tr;
        on = true;
        _gone = false;
        _cur.file = host.resolveFile(next);
        place();
    }

    // Vuelve a la isla.
    function shut() {
        if (!on)
            return;
        on = false;
        if (old) {
            _old.file = "";
            old = false;
        }
        place();
    }

    // Un panel de paso vuelve a contar desde cero.
    function rearm() {
        if (cuenta.running)
            cuenta.restart();
    }

    function _source() {
        const isla = host.rectOf(island);
        if (isla) {
            const all = fromNotch ? host.bar.islands().filter(i => i.zone === 1).map(i => i.island) : [island];
            _claim(all);
            const r = fromNotch && host.bar.notchRect ? host.bar.notchRect() || isla : isla;
            _src = hang ? M.edgeSource(r, side, geo) : Object.assign({ flush: "", gx: 0 }, r);
        }
        return _src || M.virtualSource(geo);
    }

    // Las islas `all` quedan debajo de este panel.
    function _claim(all) {
        if (all.length === _islands.length && all.every((i, n) => i === _islands[n]))
            return;
        release();
        for (const i of all)
            i.morphed = Qt.binding(() => pi.visible);
        _islands = all;
    }

    // Se va: las islas vuelven a verse.
    function release() {
        for (const i of _islands) {
            if (i)
                i.morphed = false;
        }
        _islands = [];
    }

    function _check() {
        const moving = sx.moving || sy.moving || sw.moving || sh.moving || sr.moving || se.moving || so.moving;
        const now = { x: sx.value, w: f.w, h: f.h, o: Math.max(0, Math.min(1, so.value)) };
        if (!_gone && M.done(now, { x: sx.target, w: sw.target, h: sh.target }, moving)) {
            _gone = true;
            finished();
        }
    }

    Spring { id: sx }
    Spring { id: sy }
    Spring { id: sw }
    Spring { id: sh }
    Spring { id: sr }
    // La curva hacia afuera de los que cuelgan.
    Spring { id: se }
    Spring { id: so; kind: "fx" }

    // Mientras se cierra, mira si ya llegó.
    FrameAnimation {
        running: !pi.on && !pi._gone
        onTriggered: pi._check()
    }

    // Los de paso se cierran solos; con el puntero encima o si el contenido lo pide, esperan.
    Timer {
        id: cuenta
        interval: P.duration(pi.name, Config.c)
        running: pi.isTransient && pi.on && !puntero.hovered && !pi.held
        onTriggered: pi.shut()
    }

    HoverHandler {
        id: puntero
    }

    // Debajo del contenido: el panel se queda con los clics y el puntero que sus controles no
    // toman, así no llegan a la isla ni al clic afuera que lo cierra.
    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
    }

    Loader {
        anchors.fill: fondo
        // Vuelve al notch sin sombra.
        opacity: pi.hang ? Math.max(0, Math.min(1, so.value)) : 1
        sourceComponent: pi.host ? pi.host.shadow : null
        onLoaded: item.radius = Qt.binding(() => fondo.radius)
    }

    // El fondo de uno que cuelga.
    NotchShape {
        objectName: "cuelga"
        visible: pi.hang
        x: -curve
        y: pi.geo.abajo ? pi.height - height : 0
        bodyW: pi.width
        bodyH: pi.height
        curve: Math.max(0, se.value)
        corner: pi.f.radius
        flush: pi._flush
        abajo: !!pi.geo.abajo
        color: pi.th.panel
        // El del centro es el notch; los otros aparecen sobre la barra.
        opacity: pi.fromNotch ? 1 : Math.max(0, Math.min(1, so.value * 5))
    }

    // Recorta el contenido a las esquinas redondeadas, también mientras se transforma. Uno que
    // cuelga se pasa del borde de la pantalla, para que ahí las esquinas queden rectas.
    ClippingRectangle {
        id: fondo

        readonly property real sobra: pi.hang ? radius : 0

        x: pi._flush === "l" ? -sobra : 0
        y: pi.geo.abajo ? 0 : -sobra
        width: pi.width + (pi._flush ? sobra : 0)
        height: pi.height + sobra
        radius: pi.f.radius
        color: pi.hang ? "transparent" : pi.th.panel

        Item {
            id: marco

            x: -fondo.x
            y: -fondo.y
            width: pi.width
            height: pi.height

            // El fantasma de la isla: su contenido, que se desvanece mientras crece el panel.
            Item {
                objectName: "fantasma"
                x: pi.f.ghostLeft
                y: pi.geo.abajo ? marco.height - height : 0
                width: pi._ghostW
                height: pi.island ? pi.island.height : 0
                opacity: pi.old ? 0 : pi.f.ghostOpacity
                visible: pi.island !== null

                Repeater {
                    model: pi._islands

                    ShaderEffectSource {
                        required property Item modelData
                        readonly property Item face: modelData ? modelData.face : null
                        // Dónde está `face` dentro de la isla; se recalcula si se mueve.
                        readonly property point at: face ? (face.x, face.y, face.mapToItem(modelData, 0, 0)) : Qt.point(0, 0)
                        // Dónde está la isla en el notch.
                        readonly property real dx: {
                            const r = pi.fromNotch && pi._src ? pi.host.rectOf(modelData) : null;
                            return r ? r.x - pi._src.x : 0;
                        }

                        x: dx + at.x
                        y: at.y
                        width: face ? face.width : 0
                        height: face ? face.height : 0
                        sourceItem: face
                        // Con `transforma` la isla se esconde: el panel ocupa su lugar.
                        hideSource: Config.c.abrir === "transforma"
                    }
                }
            }

            Slot {
                id: slotA
                owner: pi
                z: pi._turn === 0 ? 1 : 0
            }

            Slot {
                id: slotB
                owner: pi
                z: pi._turn === 1 ? 1 : 0
            }
        }
    }

    // Un lugar para el contenido: el actual o, cuando le toca, el fantasma viejo.
    component Slot: Flickable {
        id: slot

        // El PanelItem: un componente en línea no ve los id de afuera.
        property Item owner
        property string file: ""
        // Ancho con el relleno, y alto máximo.
        property real boxW: 0
        property real maxH: 0
        readonly property real pad: 1.1 * Config.em
        readonly property real fullH: (carga.item ? carga.item.implicitHeight : 0) + 2 * pad
        readonly property Item content: carga.item
        readonly property bool current: owner._cur === slot
        // El ancho en rem que pide el contenido con `ancho` (el lanzador en Paquetes); 0: el de
        // panels.js.
        readonly property real wide: carga.item && carga.item.ancho > 0 ? carga.item.ancho : 0

        x: current ? owner.f.inLeft : owner.f.ghostLeft
        y: owner.geo.abajo ? owner.height - height : 0
        width: boxW
        height: Math.min(fullH, maxH)
        opacity: current ? owner.f.inOpacity : owner.f.ghostOpacity
        scale: current ? owner.f.inScale : 1
        transformOrigin: Item.Top
        visible: file !== ""
        // El viejo y el que se cierra ya no responden.
        enabled: current && owner.on
        contentWidth: width
        contentHeight: fullH
        boundsBehavior: Flickable.StopAtBounds
        clip: true

        onFullHChanged: {
            if (current && owner.on)
                owner.place();
        }
        onWideChanged: {
            if (current && owner.on)
                owner.place();
        }

        Loader {
            id: carga
            x: slot.pad
            y: slot.pad
            width: slot.boxW - 2 * slot.pad
            source: slot.file
            onLoaded: {
                if (!("panel" in item))
                    return;
                const p = slot.owner;
                item.panel = {
                    name: p.name,
                    transient: p.isTransient,
                    close: () => p.isTransient ? p.shut() : Panels.close()
                };
            }
        }
    }
}
