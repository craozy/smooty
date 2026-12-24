import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"
import "../core/spring.js" as S
import "../panels"
import "../settings"
import "bar.js" as B

// La barra de islas de un monitor y la superficie de sus paneles: `Bar { screen: modelData }`.
// Ocupa la pantalla entera; la máscara de entrada deja pasar el mouse fuera de la barra, de
// los paneles y de la ventana de Ajustes. El lugar de la barra lo guarda Reserve.
PanelWindow {
    id: bar

    readonly property var c: Config.c
    readonly property real em: Config.em
    readonly property real alto: c.alto / 16 * em
    readonly property real sep: c.separacion / 16 * em
    readonly property bool abajo: c.lugar === "abajo"
    // Qué se esconde y dónde va cada isla, según `fit()`.
    property var lay: ({ hidden: [], x: {}, w: {} })

    // Clave → Loader de las islas cargadas.
    property var _cargadas: ({})
    // Cambia solo si cambian los módulos, para no reacomodar las islas con cualquier ajuste.
    readonly property string _claves: JSON.stringify(B.ZONES.map(z => c.mods[z]))
    // Al cambiar los módulos, las islas van de donde estaban (selector → x) a su lugar nuevo
    // y las nuevas crecen, como `bar(true)` del prototipo. Null si no hay nada moviéndose.
    property var _antes: null
    property real _p: 0
    readonly property var _curva: S.easeCurve("sp", Motion.rebote, Motion.velocidad, Motion.still)
    readonly property real _avance: _antes ? B.sample(_curva.points, _p) : 1

    anchors {
        left: true
        right: true
        top: true
        bottom: true
    }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"
    WlrLayershell.namespace: "smooty-barra"
    // Con un panel de verdad abierto, todo el teclado: con OnDemand el compositor no lo da hasta
    // un clic, y un panel abierto por atajo o por la isla no se cerraría con Esc (ni se podría
    // escribir en el lanzador o el portapapeles). `host.typing` es parte de `host.opened`.
    // También mientras Ajustes captura una combinación acá: si no, el compositor se la quedaría.
    // Con uno de paso (OSD, aviso) o con Ajustes a la vista basta OnDemand; si no, nada.
    WlrLayershell.keyboardFocus: host.opened || (Settings.capturing && ajustes.visibleHere) ? WlrKeyboardFocus.Exclusive : host.busy || ajustes.visibleHere ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None

    // Con un panel de verdad abierto, la pantalla entera, así el clic afuera lo cierra.
    // Si no, la barra; y siempre cada panel por separado, para no comerse los clics entre dos,
    // y la ventana de Ajustes si se ve en este monitor.
    mask: Region {
        item: B.fullMask(Panels.current) ? afuera : fila
        regions: cajas.instances
    }

    function relayout() {
        Qt.callLater(_fit);
    }

    // Dónde va ahora una isla que termina en `x`, y si recién aparece.
    function _desliza(sel, x) {
        return _antes && _antes[sel] !== undefined ? _antes[sel] + (x - _antes[sel]) * _avance : x;
    }

    function _nueva(sel) {
        return _antes !== null && _antes[sel] === undefined;
    }

    function _animar() {
        const antes = {};
        for (const k in _cargadas) {
            if (_cargadas[k].visible)
                antes[B.MO[k][0]] = _cargadas[k].x;
        }
        if (rec.visible)
            antes["#rec"] = rec.x;
        deslizar.stop();
        _p = 0;
        _antes = antes;
        deslizar.start();
    }

    // Lo que no entra se esconde, como `fit()` del prototipo.
    function _fit() {
        const mods = JSON.parse(_claves), zones = {};
        B.ZONES.forEach((z, i) => {
            zones[z] = mods[i].filter(k => {
                const l = _cargadas[k];
                return l && l.item && l.item.shown;
            }).map(k => {
                const it = _cargadas[k].item;
                return { sel: B.MO[k][0], w: it.full, min: it.min, parts: it.parts, cede: it.cede === true };
            });
        });
        // La grabación va al final del centro y nunca se esconde.
        if (rec.shown)
            zones.cen.push({ sel: "#rec", w: rec.full, min: rec.full });
        const next = B.fit(zones, fila.width, .5 * em, .4 * em);
        if (JSON.stringify(next) !== JSON.stringify(lay))
            lay = next;
    }

    // Las islas a la vista, en orden de zona y de `mods`: de dónde salen los paneles.
    function islands() {
        const out = [];
        for (const k of [].concat(...JSON.parse(_claves))) {
            const l = _cargadas[k];
            if (l && l.item && l.visible)
                out.push({ sel: B.MO[k][0], zone: B.zoneIndex(c.mods, k), island: l.item });
        }
        if (rec.visible)
            out.splice(out.filter(e => e.zone <= 1).length, 0, { sel: "#rec", zone: 1, island: rec });
        return out;
    }

    on_ClavesChanged: {
        // La primera lectura de config.json no es un cambio: las islas salen en su lugar.
        if (Config.leido && !Motion.still)
            _animar();
        relayout();
    }
    onEmChanged: relayout()
    // Las islas se movieron: los paneles vuelven a apuntar a ellas.
    onLayChanged: Qt.callLater(host.relayout)

    NumberAnimation {
        id: deslizar
        target: bar
        property: "_p"
        from: 0
        to: 1
        duration: bar._curva.duration
        onFinished: bar._antes = null
    }

    Reserve {
        screen: bar.screen
    }

    IdleInhibitor {
        window: bar
        enabled: Ctl.awake
    }

    Variants {
        id: cajas
        model: ajustes.visibleHere ? host.instances.concat([ajustes.region]) : host.instances

        Region {
            // Lo asigna Variants: un PanelItem, o la ventana de Ajustes.
            property Item modelData

            item: modelData
        }
    }

    // El clic afuera de un panel de verdad lo cierra.
    MouseArea {
        id: afuera
        anchors.fill: parent
        enabled: B.fullMask(Panels.current)
        acceptedButtons: Qt.AllButtons
        onPressed: Panels.close()
    }

    // La ventana de Ajustes, debajo de las islas y de los paneles.
    SettingsHost {
        id: ajustes
        anchors.fill: parent
        bar: bar
    }

    Item {
        id: fila

        x: bar.sep
        y: bar.abajo ? bar.height - bar.sep - bar.alto : bar.sep
        width: bar.width - 2 * bar.sep
        height: bar.alto
        onWidthChanged: bar.relayout()
        onYChanged: Qt.callLater(host.relayout)

        // Barra continua: una sola píldora detrás de todas las islas.
        Rectangle {
            anchors.fill: parent
            visible: bar.c.barra === "continua"
            radius: height / 2 * Math.min(1, bar.c.redondez / 100)
            color: Theme.glass
        }

        // Una por módulo, esté o no en la barra: al cambiarlo de lugar, la isla no se recrea.
        Repeater {
            model: Object.keys(B.MO)

            Loader {
                id: carga

                required property string modelData
                readonly property string sel: B.MO[modelData][0]
                readonly property bool placed: bar.lay.x[sel] !== undefined

                active: B.zoneIndex(bar.c.mods, modelData) >= 0
                source: B.file(modelData)
                x: placed ? bar._desliza(sel, bar.lay.x[sel]) : 0
                scale: bar._nueva(sel) ? .3 + .7 * bar._avance : 1
                opacity: bar._nueva(sel) ? Math.min(1, Math.max(0, bar._avance)) : 1
                width: placed ? bar.lay.w[sel] : 0
                height: bar.alto
                visible: placed && item !== null && item.shown

                onLoaded: {
                    item.output = Qt.binding(() => bar.screen ? bar.screen.name : "");
                    item.window = bar;
                    item.cut = Qt.binding(() => bar.lay.hidden);
                    for (const s of [item.fullChanged, item.minChanged, item.partsChanged, item.shownChanged])
                        s.connect(bar.relayout);
                    const panel = B.OPEN[modelData];
                    if (panel)
                        item.activated.connect(() => Panels.toggle(panel, bar.screen.name));
                    // La isla de Ajustes no abre un panel: abre o cierra la ventana en este monitor.
                    if (modelData === "set")
                        item.activated.connect(() => Settings.toggle(bar.screen.name));
                    bar._cargadas[modelData] = carga;
                    bar.relayout();
                }

                Component.onDestruction: {
                    if (bar._cargadas[modelData] === carga)
                        delete bar._cargadas[modelData];
                    bar.relayout();
                }
            }
        }

        Rec {
            id: rec

            readonly property bool placed: bar.lay.x["#rec"] !== undefined

            x: placed ? bar._desliza("#rec", bar.lay.x["#rec"]) : 0
            width: placed ? bar.lay.w["#rec"] : 0
            height: bar.alto
            visible: placed && shown
            window: bar
            onFullChanged: bar.relayout()
            onShownChanged: bar.relayout()
        }
    }

    PanelHost {
        id: host
        anchors.fill: parent
        focus: true
        bar: bar
        screenName: bar.screen ? bar.screen.name : ""
        primary: Quickshell.screens[0] === bar.screen
    }
}
