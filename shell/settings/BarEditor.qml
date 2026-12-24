import QtQuick
import "../core"
import "../core/config.js" as C
import "../core/groups.js" as G
import "../widgets" as W
import "../bar/bar.js" as B
import "editor.js" as E
import "settings.js" as S

// El editor de la barra: las tres zonas y "Sin usar" (`.zones`), con los módulos para
// arrastrar, y debajo las opciones del elegido (`mopt`). El estilo de cada uno está en Módulos.
// Soltar un módulo encima de otro los junta en una isla compartida; soltarlo entre dos lo saca
// de su grupo (salvo que esos dos compartan isla: entra con ellos).
Item {
    id: editor

    // La capa de la ventana donde vuela el chip arrastrado; sin ella, vuela acá mismo.
    property Item overlay: null
    // El módulo elegido.
    property string sel: "clock"

    readonly property var c: Config.c
    readonly property real em: Config.em
    // Icon.qml pide Qt ≥ 6.7: con un Qt más viejo (el de los tests) "Orden" queda sin íconos.
    readonly property Component _icono: Qt.createComponent("../bar/Icon.qml")
    readonly property bool _iconos: _icono.status === Component.Ready
    readonly property var zonas: [["izq", I18n.t("Izquierda")], ["cen", I18n.t("Centro")], ["der", I18n.t("Derecha")]]
    // El módulo que se arrastra, o ''; mientras, se dibuja la copia de trabajo `_work`.
    property string _dragged: ""
    property var _work: null
    readonly property var _mods: _dragged !== "" ? _work : c.mods
    // El módulo encima del que se va a soltar el arrastrado para agruparlos, o ''.
    property string _target: ""
    // Los grupos que se dibujan: mientras se arrastra, los que quedarían al soltar ahí.
    readonly property var _grupos: _dragged !== "" && JSON.stringify(_work) !== JSON.stringify(c.mods) ? _between(_work, _dragged) : c.grupos
    // Un botón para separar en cada divisor de una isla compartida: {a, b}.
    readonly property var _cortes: {
        const out = [];
        for (const g of _grupos) {
            for (let j = 1; j < g.length; j++)
                out.push({ a: g[j - 1], b: g[j] });
        }
        return out;
    }
    // Dónde se apretó (en `area`), y desde qué punto del chip se lo agarró.
    property point _press
    property point _grab
    property real _flyWidth: 0

    // Lugar de cada zona y de cada chip, como la grilla del prototipo.
    readonly property var _geo: _layout(_mods, _grupos, area.width, em, renglon.implicitHeight)

    implicitHeight: columna.implicitHeight

    // Los de una isla compartida van pegados, a 3 px (`.cdv`).
    function _layout(mods, grupos, W, rem, th) {
        const gap = .5 * rem, row = .35 * rem, ch = 2.9 * rem, side = .6 * rem, pega = 3;
        const top = .8 * rem + th + row;
        const alto = (rows, min) => Math.max(min, top + rows * (ch + row) - (rows ? row : -row) + side);
        const zw = (W - 2 * gap) / 3, zones = {}, chips = {};
        let h = 9 * rem;
        zonas.forEach((z, i) => {
            const x = i * (zw + gap), l = mods[z[0]];
            let y = top;
            l.forEach((m, k) => {
                const pegado = k > 0 && _joined(grupos, l[k - 1], m);
                if (k > 0)
                    y += (pegado ? pega : row) + ch;
                if (pegado)
                    chips[l[k - 1]].bottom = true;
                chips[m] = { x: x + side, y: y, w: zw - 2 * side, top: pegado, bottom: false };
            });
            h = Math.max(h, l.length ? y + ch + side : alto(0, 0));
        });
        zonas.forEach((z, i) => zones[z[0]] = { x: i * (zw + gap), y: 0, w: zw, h: h });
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

    // `a` y `b` comparten isla.
    function _joined(grupos, a, b) {
        const g = G.groupOf(grupos, a);
        return g >= 0 && grupos[g].indexOf(b) >= 0;
    }

    // Los grupos si `k` se suelta entre dos módulos, ya puesto en `mods`: sale de su grupo y, si
    // quedó entre dos que comparten isla, entra con ellos.
    function _between(mods, k) {
        const grupos = c.grupos.map(g => g.filter(x => x !== k)), z = E.zoneOf(mods, k);
        if (z) {
            const l = mods[z], i = l.indexOf(k);
            if (i > 0 && i < l.length - 1 && _joined(grupos, l[i - 1], l[i + 1]))
                grupos[G.groupOf(grupos, l[i - 1])].push(k);
        }
        return G.normalize(grupos, mods);
    }

    // Se soltó `k` encima de `t`: queda justo después, en su isla compartida.
    function _join(k, t) {
        const z = E.zoneOf(c.mods, t), sin = E.move(c.mods, k, "");
        const mods = E.move(c.mods, k, z, sin[z].indexOf(t) + 1);
        const grupos = c.grupos.map(g => g.filter(x => x !== k));
        _save(mods, G.join(grupos, mods, t, k));
    }

    // Guarda `mods` y después los grupos (que se rehacen con cada cambio de `mods`).
    function _save(mods, grupos) {
        if (!E.valid(mods))
            return;
        _set(mods);
        if (JSON.stringify(grupos) !== JSON.stringify(Config.c.grupos))
            Config.set("grupos", grupos);
    }

    // Abre Módulos; con `m`, bajando hasta su tarjeta.
    function _modulos(m) {
        // Antes que la sección: la ventana baja cuando ya cargó Módulos.
        Settings.jump = m ? "mc-" + m : "";
        Settings.tab = "modulos";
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
        // Encima del medio de otro de una zona (a menos del 30% de su alto del centro): se agrupan.
        const ch = 2.9 * em;
        const t = zone ? _work[zone].find(k => {
            const r = _geo.chips[k];
            return k !== m && p.x >= r.x && p.x < r.x + r.w && Math.abs(p.y - r.y - ch / 2) < .3 * ch;
        }) : undefined;
        _target = t || "";
        if (zone === undefined || t)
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

    // Se soltó: el chip queda elegido y, si se arrastró, se guarda donde quedó (o se agrupa
    // con el de abajo).
    function _drop(m) {
        sel = m;
        if (_dragged === "")
            return;
        const mods = _work, t = _target;
        _dragged = "";
        _target = "";
        if (t !== "")
            _join(m, t);
        else if (JSON.stringify(mods) !== JSON.stringify(c.mods))
            _save(mods, _between(mods, m));
    }

    Column {
        id: columna

        width: editor.width
        spacing: 1.4 * editor.em

        Column {
            objectName: "modulos"
            width: parent.width
            spacing: .5 * editor.em

            // `.mtop`: el texto y "Abrir Módulos".
            Item {
                width: parent.width
                height: Math.max(titulo.implicitHeight, abrir.height)

                W.Label {
                    id: titulo
                    objectName: "modulos-texto"
                    anchors.verticalCenter: parent.verticalCenter
                    x: .3 * editor.em
                    width: abrir.x - x - .8 * editor.em
                    text: I18n.t("Arrastrá los módulos para ordenarlos. Soltá uno sobre otro para que compartan isla") + (editor.c.barra === "continua" ? I18n.t(" (se ve con la barra en Islas)") : "")
                    size: .92
                    weight: 650
                    dim: true
                    wrapMode: Text.WordWrap
                }

                W.Btn {
                    id: abrir
                    objectName: "abrir-modulos"
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    icon: editor._iconos ? "widgets" : ""
                    text: I18n.t("Abrir Módulos")
                    onClicked: editor._modulos("")
                }
            }

            // Mide un renglón de los títulos de las zonas.
            W.Label {
                id: renglon
                visible: false
                text: I18n.t("Sin usar")
                size: .92
                weight: 650
            }

            Item {
                id: area

                width: parent.width
                height: editor._geo.height

                Repeater {
                    model: editor.zonas.concat([["", I18n.t("Sin usar")]])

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
                        target: editor._target === modelData
                        joinTop: place.top === true
                        joinBottom: place.bottom === true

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

                // En cada divisor de una isla compartida, un botón que la separa ahí (`.cdv`).
                Repeater {
                    model: editor._cortes

                    Item {
                        id: corte

                        required property var modelData
                        readonly property var r: editor._geo.chips[modelData.b]
                        readonly property string icon: "link_off"

                        objectName: "separar-" + modelData.a + "-" + modelData.b
                        width: 1.75 * editor.em
                        height: width
                        x: r.x + r.w - 2.2 * editor.em - width
                        // Centrado en los 3 px que separan a los dos.
                        y: r.y - 1.5 - height / 2
                        scale: escala.value

                        // El anillo del color de la zona.
                        Rectangle {
                            anchors.fill: parent
                            anchors.margins: -2
                            radius: width / 2
                            color: Theme.s1
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: width / 2
                            color: toque.containsMouse ? Theme.pri : Theme.s1

                            Behavior on color {
                                ColorAnimation { duration: Motion.still ? 0 : 200 }
                            }
                        }

                        // Icon.qml pide Qt ≥ 6.7: con un Qt más viejo (el de los tests) va sin ícono.
                        Loader {
                            anchors.centerIn: parent
                            sourceComponent: editor._iconos ? editor._icono : null
                            onLoaded: {
                                item.text = Qt.binding(() => corte.icon);
                                item.size = Qt.binding(() => editor.em);
                                item.color = Qt.binding(() => toque.containsMouse ? Theme.onpri : Theme.dim);
                            }
                        }

                        MouseArea {
                            id: toque

                            // Más grande que el botón, como su `::after`.
                            anchors.fill: parent
                            anchors.margins: -.45 * editor.em
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Config.set("grupos", G.split(editor.c.grupos, editor.c.mods, corte.modelData.a, corte.modelData.b))
                        }

                        W.Ease {
                            id: escala
                            goal: toque.containsMouse ? 1.12 : 1
                        }
                    }
                }
            }
        }

        W.Group {
            objectName: "mopt"
            width: parent.width
            title: I18n.t(B.LABEL[editor.sel][0])

            readonly property string zona: E.zoneOf(editor.c.mods, editor.sel)

            W.SetRow {
                label: I18n.t("Lugar")
                desc: I18n.t("También podés arrastrarlo")

                W.Seg {
                    objectName: "seg-lugar"
                    options: editor.zonas.concat([["", I18n.t("Oculto")]])
                    current: E.zoneOf(editor.c.mods, editor.sel)
                    onPicked: z => editor._set(E.move(editor.c.mods, editor.sel, z))
                }
            }

            W.SetRow {
                objectName: "fila-orden"
                visible: E.zoneOf(editor.c.mods, editor.sel) !== ""
                label: I18n.t("Orden")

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

            // Con quién comparte isla, y los botones para unirlo o separarlo de cada vecino.
            W.SetRow {
                id: isla

                readonly property var lista: editor.c.mods[E.zoneOf(editor.c.mods, editor.sel)] || []
                readonly property int i: lista.indexOf(editor.sel)
                readonly property string prev: i > 0 ? lista[i - 1] : ""
                readonly property string next: i >= 0 && i < lista.length - 1 ? lista[i + 1] : ""
                readonly property var grupo: editor.c.grupos[G.groupOf(editor.c.grupos, editor.sel)] || []

                objectName: "fila-isla"
                visible: i >= 0
                label: I18n.t("Isla compartida")
                desc: editor.c.barra === "continua" ? I18n.t("Se ve con la barra en Islas") : grupo.length ? I18n.t("Comparte isla con {0}", grupo.filter(x => x !== editor.sel).map(x => I18n.t(B.LABEL[x][0])).join(", ")) : I18n.t("Tiene su propia isla")

                Row {
                    spacing: .6 * editor.em

                    Repeater {
                        model: [["anterior", "prev", "Unir al anterior", "Separar del anterior"], ["siguiente", "next", "Unir al siguiente", "Separar del siguiente"]]

                        W.Btn {
                            required property var modelData
                            readonly property string vecino: isla[modelData[1]]
                            readonly property bool unido: vecino !== "" && isla.grupo.indexOf(vecino) >= 0

                            objectName: "isla-" + modelData[0]
                            // Sin vecino de ese lado, no hace nada.
                            enabled: vecino !== ""
                            opacity: enabled ? 1 : .45
                            kind: unido ? "" : "t"
                            icon: editor._iconos ? (unido ? "link_off" : "link") : ""
                            text: I18n.t(modelData[unido ? 3 : 2])
                            onClicked: Config.set("grupos", (unido ? G.split : G.join)(editor.c.grupos, editor.c.mods, editor.sel, vecino))
                        }
                    }
                }
            }

            W.SetRow {
                objectName: "extra-estilo"
                visible: editor.sel in S.ST
                label: I18n.t("Estilo y opciones")
                desc: {
                    const st = S.ST[editor.sel];
                    if (!st)
                        return "";
                    const v = B.styleOf(st[1].map(x => x[0]), editor.c[st[0]]);
                    return I18n.t(st[1].find(x => x[0] === v)[1]);
                }

                W.Btn {
                    objectName: "ver-en-modulos"
                    icon: editor._iconos ? "widgets" : ""
                    text: I18n.t("Ver en Módulos")
                    onClicked: editor._modulos(editor.sel)
                }
            }

            W.SetRow {
                objectName: "extra-espacios"
                // Niri crea y saca los espacios solo.
                visible: editor.sel === "tags" && Core.compositor !== "niri"
                full: true

                W.RangeOpt {
                    label: I18n.t("Cantidad")
                    key: "espacios"
                    min: 1
                    max: 10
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
            objectName: "copia"
            fly: true
            joining: editor._target !== ""
            mod: editor._dragged
            selected: editor.sel === editor._dragged
        }
    }
}
