import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"
import "bar.js" as B

// La barra de islas de un monitor: `Bar { screen: modelData }`.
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
    // Cambia solo si cambian los módulos, para no recrear las islas con cualquier ajuste.
    readonly property string _claves: JSON.stringify(B.ZONES.map(z => c.mods[z]))

    anchors {
        left: true
        right: true
        top: !abajo
        bottom: abajo
    }
    implicitHeight: Math.round(alto + 2 * sep)
    exclusiveZone: Math.round(alto + 2 * sep)
    color: "transparent"
    WlrLayershell.namespace: "smooty-barra"

    function relayout() {
        Qt.callLater(_fit);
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
                return { sel: B.MO[k][0], w: it.full, min: it.min, parts: it.parts };
            });
        });
        const next = B.fit(zones, fila.width, .5 * em, .4 * em);
        if (JSON.stringify(next) !== JSON.stringify(lay))
            lay = next;
    }

    onEmChanged: relayout()

    Item {
        id: fila

        x: bar.sep
        y: bar.sep
        width: bar.width - 2 * bar.sep
        height: bar.alto
        onWidthChanged: bar.relayout()

        // Barra continua: una sola píldora detrás de todas las islas.
        Rectangle {
            anchors.fill: parent
            visible: bar.c.barra === "continua"
            radius: height / 2 * Math.min(1, bar.c.redondez / 100)
            color: Theme.glass
        }

        Repeater {
            model: JSON.parse(bar._claves).reduce((a, z) => a.concat(z), [])

            Loader {
                id: carga

                required property string modelData
                readonly property string sel: B.MO[modelData][0]
                readonly property bool placed: bar.lay.x[sel] !== undefined

                // Las islas sin archivo llegan en la etapa 2.
                active: B.file(modelData) !== ""
                source: B.file(modelData)
                x: placed ? bar.lay.x[sel] : 0
                width: placed ? bar.lay.w[sel] : 0
                height: bar.alto
                visible: placed && item !== null && item.shown

                onLoaded: {
                    item.output = Qt.binding(() => bar.screen ? bar.screen.name : "");
                    item.window = bar;
                    item.cut = Qt.binding(() => bar.lay.hidden);
                    for (const s of [item.fullChanged, item.minChanged, item.partsChanged, item.shownChanged])
                        s.connect(bar.relayout);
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
    }
}
