import QtQuick
import "../core"
import "../core/config.js" as C
import "../widgets" as W
import "../bar/bar.js" as B
import "editor.js" as E

// El editor de la barra: las tres zonas y "Sin usar" (`.zones`), con los módulos para
// arrastrar, y debajo las opciones del elegido (`mopt`).
Item {
    id: editor

    // La capa de la ventana donde vuela el chip arrastrado; sin ella, vuela acá mismo.
    property Item overlay: null
    // El módulo elegido.
    property string sel: "clock"

    readonly property var c: Config.c
    readonly property real em: Config.em
    // Icon.qml pide Qt ≥ 6.7: con un Qt más viejo (el de los tests) "Orden" queda sin íconos.
    readonly property bool _iconos: Qt.createComponent("../bar/Icon.qml").status === Component.Ready
    readonly property var zonas: [["izq", "Izquierda"], ["cen", "Centro"], ["der", "Derecha"]]
    // El módulo que se arrastra, o ''; mientras, se dibuja la copia de trabajo `_work`.
    property string _dragged: ""
    property var _work: null
    readonly property var _mods: _dragged !== "" ? _work : c.mods
    // Dónde se apretó (en `area`), y desde qué punto del chip se lo agarró.
    property point _press
    property point _grab
    property real _flyWidth: 0

    // Lugar de cada zona y de cada chip, como la grilla del prototipo.
    readonly property var _geo: _layout(_mods, area.width, em, titulo.implicitHeight)

    implicitHeight: columna.implicitHeight

    function _layout(mods, W, rem, th) {
        const gap = .5 * rem, row = .35 * rem, ch = 2.9 * rem, side = .6 * rem;
        const top = .8 * rem + th + row;
        const alto = (rows, min) => Math.max(min, top + rows * (ch + row) - (rows ? row : -row) + side);
        const zw = (W - 2 * gap) / 3, zones = {}, chips = {};
        const h = Math.max(...zonas.map(z => alto(mods[z[0]].length, 9 * rem)));
        zonas.forEach((z, i) => {
            const x = i * (zw + gap);
            zones[z[0]] = { x: x, y: 0, w: zw, h: h };
            mods[z[0]].forEach((m, k) => chips[m] = { x: x + side, y: top + k * (ch + row), w: zw - 2 * side });
        });
        const y = h + gap, cw = W - 2 * side, libres = E.free(mods);
        const cols = Math.max(1, Math.floor((cw + row) / (12.5 * rem + row)));
        const col = (cw - (cols - 1) * row) / cols;
        libres.forEach((m, k) => chips[m] = {
            x: side + (k % cols) * (col + row),
            y: y + top + Math.floor(k / cols) * (ch + row),
            w: col
        });
        zones[""] = { x: 0, y: y, w: W, h: alto(Math.ceil(libres.length / cols), 4.6 * rem) };
        return { zones: zones, chips: chips, height: y + zones[""].h };
    }

    // Guarda `mods`, salvo que la barra quede vacía.
    function _set(mods) {
        if (E.valid(mods) && JSON.stringify(mods) !== JSON.stringify(c.mods))
            Config.set("mods", mods);
    }

    // El puntero en `p` (en `area`) con el botón apretado sobre el chip de `m`.
    function _moved(m, p) {
        if (_dragged === "") {
            if (Math.hypot(p.x - _press.x, p.y - _press.y) <= 6)
                return;
            const chip = _geo.chips[m];
            _grab = Qt.point(_press.x - chip.x, _press.y - chip.y);
            _flyWidth = chip.w;
            _work = E.move(c.mods, "", "");
            _dragged = m;
        }
        const at = area.mapToItem(vuelo.parent, p.x - _grab.x, p.y - _grab.y);
        vuelo.x = at.x;
        vuelo.y = at.y;
        const zone = ["izq", "cen", "der", ""].find(z => {
            const r = _geo.zones[z];
            return p.x >= r.x && p.x < r.x + r.w && p.y >= r.y && p.y < r.y + r.h;
        });
        if (zone === undefined)
            return;
        let i = 0;
        if (zone !== "") {
            const centers = _work[zone].filter(k => k !== m).map(k => _geo.chips[k].y + 1.45 * em);
            i = E.insertIndex(centers, p.y);
        }
        const next = E.move(_work, m, zone, i);
        if (JSON.stringify(next) !== JSON.stringify(_work))
            _work = next;
    }

    // Se soltó: el chip queda elegido y, si se arrastró, se guarda donde quedó.
    function _drop(m) {
        sel = m;
        if (_dragged === "")
            return;
        const mods = _work;
        _dragged = "";
        _set(mods);
    }

    Column {
        id: columna

        width: editor.width
        spacing: 1.4 * editor.em

        Column {
            objectName: "modulos"
            width: parent.width
            spacing: .5 * editor.em

            W.Label {
                id: titulo
                x: .3 * editor.em
                width: parent.width - x
                text: "Módulos: arrastralos, o tocá uno para ver sus opciones"
                size: .92
                weight: 650
                dim: true
                wrapMode: Text.WordWrap
            }

            Item {
                id: area

                width: parent.width
                height: editor._geo.height

                Repeater {
                    model: editor.zonas.concat([["", "Sin usar"]])

                    Rectangle {
                        id: zona

                        required property var modelData
                        readonly property var r: editor._geo.zones[modelData[0]]
                        readonly property bool libre: modelData[0] === ""

                        objectName: "zona-" + (modelData[0] || "libre")
                        x: r.x
                        y: r.y
                        width: r.w
                        height: r.h
                        radius: 1.4 * editor.em * editor.c.redondez / 100
                        color: libre ? "transparent" : Theme.s1
                        border.width: libre ? 2 : 0
                        border.color: Theme.s2

                        W.Label {
                            x: 1.1 * editor.em
                            y: .8 * editor.em
                            width: parent.width - x - .6 * editor.em
                            text: zona.modelData[1]
                            size: .92
                            weight: 650
                            dim: true
                            elide: Text.ElideRight
                        }
                    }
                }

                // Los chips no se recrean al cambiar de lugar: así no se pierde el arrastre.
                Repeater {
                    model: C.MO_KEYS

                    Chip {
                        id: chip

                        required property string modelData
                        readonly property var place: editor._geo.chips[modelData]

                        objectName: "chip-" + modelData
                        mod: modelData
                        x: place.x
                        y: place.y
                        width: place.w
                        height: implicitHeight
                        selected: editor.sel === modelData
                        hovered: mouse.containsMouse
                        hold: editor._dragged === modelData

                        MouseArea {
                            id: mouse

                            anchors.fill: parent
                            hoverEnabled: true
                            // La ventana desplaza su contenido: no puede quedarse con el arrastre.
                            preventStealing: true
                            cursorShape: editor._dragged !== "" ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                            onPressed: e => editor._press = mapToItem(area, e.x, e.y)
                            onPositionChanged: e => {
                                if (pressed)
                                    editor._moved(chip.modelData, mapToItem(area, e.x, e.y));
                            }
                            onReleased: editor._drop(chip.modelData)
                            onCanceled: editor._drop(chip.modelData)
                        }
                    }
                }
            }
        }

        W.Group {
            objectName: "mopt"
            width: parent.width
            title: B.LABEL[editor.sel][0]

            readonly property string zona: E.zoneOf(editor.c.mods, editor.sel)

            W.SetRow {
                label: "Lugar"
                desc: "También podés arrastrarlo"

                W.Seg {
                    objectName: "seg-lugar"
                    options: editor.zonas.concat([["", "Oculto"]])
                    current: E.zoneOf(editor.c.mods, editor.sel)
                    onPicked: z => editor._set(E.move(editor.c.mods, editor.sel, z))
                }
            }

            W.SetRow {
                objectName: "fila-orden"
                visible: E.zoneOf(editor.c.mods, editor.sel) !== ""
                label: "Orden"

                Row {
                    spacing: .6 * editor.em

                    W.Btn {
                        objectName: "antes"
                        square: true
                        icon: editor._iconos ? "arrow_back" : ""
                        onClicked: editor._set(E.step(editor.c.mods, editor.sel, -1))
                    }

                    W.Btn {
                        objectName: "despues"
                        square: true
                        icon: editor._iconos ? "arrow_forward" : ""
                        onClicked: editor._set(E.step(editor.c.mods, editor.sel, 1))
                    }
                }
            }

            W.SetRow {
                objectName: "extra-fecha"
                visible: editor.sel === "clock"
                label: "Mostrar la fecha"

                W.Switch {
                    objectName: "sw-fecha"
                    checked: editor.c.fecha === "si"
                    onToggled: Config.set("fecha", checked ? "no" : "si")
                }
            }

            W.SetRow {
                objectName: "extra-segundos"
                visible: editor.sel === "clock"
                label: "Mostrar los segundos"

                W.Switch {
                    checked: editor.c.segundos === "si"
                    onToggled: Config.set("segundos", checked ? "no" : "si")
                }
            }

            W.SetRow {
                objectName: "extra-formato"
                visible: editor.sel === "clock"
                label: "Formato"

                W.Seg {
                    options: [["24", "24 h"], ["12", "12 h"]]
                    current: editor.c.formato
                    onPicked: v => Config.set("formato", v)
                }
            }

            W.SetRow {
                objectName: "extra-tags"
                visible: editor.sel === "tags"
                label: "Se muestran como"

                W.Seg {
                    options: [["formas", "Puntos"], ["numeros", "Números"]]
                    current: editor.c.tags
                    onPicked: v => Config.set("tags", v)
                }
            }

            W.SetRow {
                objectName: "extra-espacios"
                // Niri crea y saca los espacios solo.
                visible: editor.sel === "tags" && Core.compositor !== "niri"
                full: true

                W.RangeOpt {
                    label: "Cantidad"
                    key: "espacios"
                    min: 1
                    max: 10
                }
            }

            W.SetRow {
                objectName: "extra-cancion"
                visible: editor.sel === "mus"
                label: "Mostrar el nombre de la canción"

                W.Switch {
                    checked: editor.c.cancion === "si"
                    onToggled: Config.set("cancion", checked ? "no" : "si")
                }
            }

            W.SetRow {
                objectName: "extra-volnum"
                visible: editor.sel === "ctl"
                label: "Mostrar el volumen en número"

                W.Switch {
                    checked: editor.c.volnum === "si"
                    onToggled: Config.set("volnum", checked ? "no" : "si")
                }
            }
        }
    }

    // La copia que vuela con el puntero (`.chip.fly`).
    Item {
        id: vuelo

        objectName: "vuela"
        parent: editor.overlay || editor
        visible: editor._dragged !== ""
        z: 80
        width: editor._flyWidth
        height: copia.implicitHeight
        rotation: -2
        scale: 1.05

        // La sombra pide QtQuick.Effects (Qt ≥ 6.5): sin él, el chip vuela sin sombra.
        Loader {
            readonly property Component shadow: Qt.createComponent("../panels/Shadow.qml")

            anchors.fill: parent
            sourceComponent: shadow.status === Component.Ready ? shadow : null
            onLoaded: item.radius = Qt.binding(() => copia.radius)
        }

        Chip {
            id: copia

            anchors.fill: parent
            fly: true
            mod: editor._dragged
            selected: editor.sel === editor._dragged
        }
    }
}
