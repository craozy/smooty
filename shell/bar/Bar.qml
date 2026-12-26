import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"
import "../notch"
import "../notch/notch.js" as N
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
    // Con forma de notch: pegada al borde, con el centro en su forma y los costados sueltos o en
    // pestañas.
    readonly property bool notch: c.barra === "notch"
    readonly property bool pestanas: notch && c.costados === "pestanas"
    // El radio de las curvas del notch.
    readonly property real radio: N.radius(em, c.redondez, alto, Core.rounding)
    // Qué se esconde y dónde va cada isla, según `fit()`.
    property var lay: ({ hidden: [], x: {}, w: {}, order: [] })

    // Clave → Loader de las islas cargadas.
    property var _cargadas: ({})
    // Cambia solo si cambian los módulos, para no reacomodar las islas con cualquier ajuste.
    readonly property string _claves: JSON.stringify(B.ZONES.map(z => c.mods[z]))
    // Cambian solo si cambian los grupos que se ven (ninguno con la barra continua): los
    // agrupados quedan más cerca entre sí.
    readonly property string _juntas: JSON.stringify(compartidas.grupos)
    // Cambia solo si cambia el estilo de un módulo o una opción que cambia su ancho.
    readonly property string _estilos: JSON.stringify(B.looks(c))
    property string _vistos: ""
    // Cambia solo si cambia algo que mueve las islas entre la barra de siempre y el notch.
    readonly property string _forma: JSON.stringify(notch ? [c.costados, c.nancho, radio] : [])
    // El modo juego la esconde con una ventana en pantalla completa: se va por el borde y deja
    // pasar el mouse (los paneles se siguen abriendo).
    readonly property Escondite escondite: Escondite {
        screenName: bar.screen ? bar.screen.name : ""
        abajo: bar.abajo
        alto: bar.alto
        sep: bar.sep
    }
    // Alt + Tab, la chuleta y los emojis toman el teclado: tienen que verse también sobre una
    // ventana en pantalla completa, que tapa la capa Top.
    readonly property Capa capa: Capa {
        screenName: bar.screen ? bar.screen.name : ""
    }

    anchors {
        left: true
        right: true
        top: true
        bottom: true
    }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"
    WlrLayershell.namespace: "smooty-barra"
    WlrLayershell.layer: capa.encima ? WlrLayer.Overlay : WlrLayer.Top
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
        item: B.fullMask(Panels.current) ? afuera : bar.escondite.mascara(fila)
        regions: cajas.instances
    }

    function relayout() {
        Qt.callLater(_fit);
    }

    // Al cambiar los módulos o un estilo, las islas van de donde están ahora a su lugar nuevo
    // (`Slide`); las de `pops` cambiaron de estilo y hacen pop.
    function _animar(pops) {
        const antes = {};
        for (const k in _cargadas) {
            if (_cargadas[k].visible)
                antes[B.MO[k][0]] = _cargadas[k].x;
        }
        if (juego.visible)
            antes["#p-game"] = juego.x;
        if (rec.visible)
            antes["#rec"] = rec.x;
        desliza.start(antes, pops);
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
                return { sel: B.MO[k][0], w: it.full, min: it.min, parts: it.parts, cede: it.cede === true, g: compartidas.g(k) };
            });
        });
        // El modo juego y la grabación van al final del centro y nunca se esconden.
        if (juego.shown)
            zones.cen.push({ sel: "#p-game", w: juego.full, min: juego.full });
        if (rec.shown)
            zones.cen.push({ sel: "#rec", w: rec.full, min: rec.full });
        // Entre los de una isla compartida, .2em: el `margin-left: -.2rem` del prototipo.
        // En pestañas, las curvas de cada una y las del notch no se tocan.
        const gz = pestanas ? Math.max(3.4 * em, 2 * radio + .8 * em) : notch ? 1.4 * em : .5 * em;
        const next = B.fit(zones, fila.width, gz, .4 * em, .2 * em, notch ? N.minWidth(em, c.nancho, width) : undefined);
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
        for (const extra of [{ sel: "#p-game", island: juego }, { sel: "#rec", island: rec }]) {
            if (extra.island.visible)
                out.splice(out.filter(e => e.zone <= 1).length, 0, { sel: extra.sel, zone: 1, island: extra.island });
        }
        return out;
    }

    // El módulo de la zona `z` va sobre negro.
    function _onBlack(z) {
        return notch && c.ncolor === "negro" && (z === 1 || pestanas);
    }

    // [desde, hasta] del centro del notch en la pantalla; null si no hay nada en el centro.
    readonly property var _centro: notch && lay.cen && lay.order.some(e => B.zoneOf(c.mods, e.sel) === 1)
        ? [fila.x + lay.cen[0], fila.x + lay.cen[0] + lay.cen[1]] : null
    readonly property var _pestanas: pestanas ? N.tabs(lay, sel => B.zoneOf(c.mods, sel), fila.x, width, .3 * em) : { left: null, right: null }

    // El rectángulo del notch, como se ve ahora: de ahí salen los paneles del centro. null si no
    // se ve.
    function notchRect() {
        if (!_centro)
            return null;
        const h = alto + forma.extra;
        return { x: _centro[0] - forma.grow, y: abajo ? height - h : 0, w: _centro[1] - _centro[0] + 2 * forma.grow, h: h };
    }

    // Cambiaron los módulos o sus grupos: las islas van a su lugar nuevo con el resorte.
    function _reacomodar() {
        // La primera lectura de config.json no es un cambio: las islas salen en su lugar.
        if (Config.leido && !Motion.still)
            _animar([]);
        relayout();
    }

    on_ClavesChanged: _reacomodar()
    on_JuntasChanged: _reacomodar()
    on_FormaChanged: _reacomodar()
    // Un estilo nuevo (Ajustes → Módulos) o una opción que cambia el ancho: la barra se acomoda
    // con el resorte y la isla que cambió de estilo hace pop. Las islas toman su ancho nuevo
    // enseguida, pero `lay` se rehace después: acá todavía están en su lugar viejo.
    on_EstilosChanged: {
        const antes = _vistos ? JSON.parse(_vistos) : null;
        _vistos = _estilos;
        if (!antes || !Config.leido || Motion.still)
            return;
        const cambios = B.restyled(antes, JSON.parse(_estilos));
        if (cambios.length > 0)
            _animar(cambios.filter(m => m.pop).map(m => B.MO[m.key][0]));
    }
    Component.onCompleted: _vistos = _estilos
    onEmChanged: relayout()
    // Las islas se movieron: los paneles vuelven a apuntar a ellas.
    onLayChanged: Qt.callLater(host.relayout)

    Slide {
        id: desliza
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

    Notch {
        id: forma
        anchors.fill: parent
        opacity: bar.escondite.opacidad
        transform: Translate { y: bar.escondite.corrida }
        medio: bar._centro
        izq: bar._pestanas.left
        der: bar._pestanas.right
        tall: bar.alto
        radius: bar.radio
        abajo: bar.abajo
        taken: host.notchTaken
        hovered: bar._centro !== null && puntero.hovered
            && puntero.point.position.x + fila.x >= bar._centro[0] && puntero.point.position.x + fila.x <= bar._centro[1]
    }

    Item {
        id: fila

        // El notch va pegado al borde.
        readonly property real borde: bar.notch ? 0 : bar.sep

        x: bar.sep
        y: bar.abajo ? bar.height - borde - bar.alto : borde
        width: bar.width - 2 * bar.sep
        height: bar.alto
        opacity: bar.escondite.opacidad
        transform: Translate { y: bar.escondite.corrida }
        onWidthChanged: bar.relayout()
        onYChanged: Qt.callLater(host.relayout)

        HoverHandler {
            id: puntero
            enabled: bar.notch
        }

        // Barra continua: una sola píldora detrás de todas las islas.
        Rectangle {
            anchors.fill: parent
            visible: bar.c.barra === "continua"
            radius: height / 2 * Math.min(1, bar.c.redondez / 100)
            color: Theme.glass
        }

        // Un fondo por isla compartida, debajo de las islas.
        Shared {
            id: compartidas
            anchors.fill: parent
            lay: bar.lay
        }

        // Una por módulo, esté o no en la barra: al cambiarlo de lugar, la isla no se recrea.
        Repeater {
            model: Object.keys(B.MO)

            Loader {
                id: carga

                required property string modelData
                readonly property string sel: B.MO[modelData][0]
                readonly property bool placed: bar.lay.x[sel] !== undefined
                readonly property int zone: B.zoneIndex(bar.c.mods, modelData)
                // Los colores de lo que va sobre negro (ver `Theme.of`).
                readonly property var paleta: bar._onBlack(zone) ? Theme.black : null

                active: zone >= 0
                source: B.file(modelData)
                x: placed ? desliza.x(sel, bar.lay.x[sel]) : 0
                scale: desliza.scale(sel)
                opacity: desliza.opacity(sel)
                width: placed ? bar.lay.w[sel] : 0
                height: bar.alto
                visible: placed && item !== null && item.shown

                onLoaded: {
                    item.output = Qt.binding(() => bar.screen ? bar.screen.name : "");
                    item.window = bar;
                    item.cut = Qt.binding(() => bar.lay.hidden);
                    item.inNotch = Qt.binding(() => bar.notch && carga.zone === 1);
                    item.grouped = Qt.binding(() => compartidas.grouped(modelData));
                    item.edge = Qt.binding(() => compartidas.edge(modelData));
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

        Juego {
            id: juego

            inNotch: bar.notch
            readonly property bool placed: bar.lay.x["#p-game"] !== undefined

            x: placed ? desliza.x("#p-game", bar.lay.x["#p-game"]) : 0
            width: placed ? bar.lay.w["#p-game"] : 0
            height: bar.alto
            visible: placed && shown
            window: bar
            output: bar.screen ? bar.screen.name : ""
            onFullChanged: bar.relayout()
            onShownChanged: bar.relayout()
        }

        Rec {
            id: rec

            inNotch: bar.notch
            readonly property bool placed: bar.lay.x["#rec"] !== undefined

            x: placed ? desliza.x("#rec", bar.lay.x["#rec"]) : 0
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
