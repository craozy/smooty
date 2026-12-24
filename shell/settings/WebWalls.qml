import QtQuick
import QtQuick.Shapes
import Quickshell.Widgets
import "../core"
import "../core/core.js" as K
import "../widgets" as W
import "webwall.js" as WW

// Ajustes → Apariencia → Fondo, pestaña Web: busca fondos en Wallhaven y Wallhalla (lo hace el
// núcleo) y baja a la carpeta de fondos el que se toca. Busca por primera vez al verse, y las
// miniaturas de la web se cargan solo mientras se ve.
Column {
    id: web

    // Icon.qml pide Qt ≥ 6.7: sin él, va sin íconos.
    property bool iconos: false

    // Lo escrito en "Buscar fondos".
    property string query: ""
    // Las fuentes prendidas, en el orden de `WW.SOURCES`.
    property var sources: WW.SOURCES.map(s => s[0])
    // La resolución que se eligió; vacía, la del monitor.
    property string _res: ""

    readonly property bool shown: visible
    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    readonly property var mon: WW.monitor(Core.display.outputs, Settings.screen)
    readonly property string res: _res || (mon ? WW.forMonitor(mon.w, mon.h) : WW.RES[WW.RES.length - 1][0])
    readonly property var status: WW.status(Core.web, sources)
    readonly property var list: WW.items(Core.web, sources, res)
    // Esqueletos: una grilla entera mientras no hay nada, unos pocos al final mientras llega más.
    readonly property int skeletons: status.loading && list.length === 0 ? 12 : status.loading || status.loadingMore ? 6 : 0
    readonly property string lowerRes: WW.lower(res)
    readonly property bool empty: _buscado && !status.loading && !status.loadingMore && !status.failed && list.length === 0
    readonly property bool more: status.more && !status.loading && !status.loadingMore && list.length > 0
    // El fondo que se ve ahora.
    readonly property string actual: K.wallpaperPath(Config.c, Core.fondosDir, Config.home)

    property bool _buscado: false
    // Las bajadas pedidas desde acá (`fuente:id` → dónde se tocó): al terminar se ponen de fondo.
    property var _puntos: ({})
    // El error de la última bajada.
    property string _falla: ""

    spacing: .6 * em

    function buscar() {
        espera.stop();
        _buscado = true;
        Core.webSearch(WW.request(query, sources, res, 1));
    }

    function reintentar(source) {
        Core.webSearch(WW.request(query, [source], res, 1));
    }

    function cargarMas() {
        for (const g of WW.morePages(Core.web, sources))
            Core.webSearch(WW.request(query, g.sources, res, g.page));
    }

    // Apagar solo deja de mostrar; prender busca en esa fuente. La última no se apaga: tiembla.
    function fuente(key, chip) {
        const next = WW.toggle(sources, key);
        if (!next) {
            chip.temblar();
            return;
        }
        const prende = next.length > sources.length;
        sources = next;
        if (prende && _buscado)
            Core.webSearch(WW.request(query, [key], res, 1));
    }

    // Uno ya bajado se pone enseguida; si no, se baja y se pone al terminar.
    function elegir(item, path, punto) {
        if (path !== "") {
            _poner(punto, path);
            return;
        }
        const key = WW.key(item), d = Core.webDl[key];
        if (d && d.state === "bajando")
            return;
        _falla = "";
        const puntos = Object.assign({}, _puntos);
        puntos[key] = punto;
        _puntos = puntos;
        Core.webDownload(item);
    }

    // El fondo nuevo crece desde `punto`: se avisa antes de cambiarlo.
    function _poner(punto, path) {
        Ctl.wallFrom(Settings.screen, punto.x, punto.y);
        Config.set("fondoPropio", path);
        Config.set("semilla", 0);
    }

    function _alVerse() {
        if (!shown)
            return;
        if (!_buscado)
            buscar();
        if (Core.display.outputs.length === 0)
            Core.queryDisplay();
    }

    onShownChanged: _alVerse()
    onResChanged: {
        if (_buscado)
            buscar();
    }
    Component.onCompleted: _alVerse()

    Connections {
        target: Core

        function onWebDlChanged() {
            const puntos = Object.assign({}, web._puntos);
            let cambio = false;
            for (const key in puntos) {
                const d = Core.webDl[key];
                if (!d || d.state === "bajando")
                    continue;
                if (d.state === "listo")
                    web._poner(puntos[key], d.path);
                else
                    web._falla = d.msg;
                delete puntos[key];
                cambio = true;
            }
            if (cambio)
                web._puntos = puntos;
        }
    }

    Timer {
        id: espera
        interval: WW.WAIT
        onTriggered: web.buscar()
    }

    // Un botón de fuente, como `.fch`: con la tilde y su marca cuando está prendida.
    component Chip: Item {
        id: chip

        property string key: ""
        property string name: ""
        property string mark: ""
        readonly property bool on: web.sources.indexOf(key) >= 0
        readonly property bool temblando: sacudida.running
        property real dx: 0
        property color fg: on ? Theme.onpric : Theme.on

        function temblar() {
            if (!Motion.still)
                sacudida.restart();
        }

        objectName: "fuente-" + key
        width: fila.implicitWidth + (on ? 1.75 : 2) * web.em
        height: 2.75 * web.em
        transform: Translate {
            x: chip.dx
        }

        Behavior on fg {
            ColorAnimation { duration: Motion.still ? 0 : 200 }
        }

        Rectangle {
            anchors.fill: parent
            radius: radio.value
            color: chip.on ? Theme.pric : "transparent"
            border.width: chip.on ? 0 : 1.5
            border.color: Theme.s3

            Behavior on color {
                ColorAnimation { duration: Motion.still ? 0 : 200 }
            }
        }

        Row {
            id: fila
            x: (chip.on ? .75 : 1) * web.em
            anchors.verticalCenter: parent.verticalCenter
            spacing: .5 * web.em

            Loader {
                active: web.iconos && chip.on
                visible: active
                anchors.verticalCenter: parent.verticalCenter
                source: "../bar/Icon.qml"
                onLoaded: {
                    item.text = "check";
                    item.color = Qt.binding(() => chip.fg);
                    item.size = Qt.binding(() => 1.15 * web.em);
                }
            }

            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: marca.implicitWidth + .8 * web.em
                height: marca.implicitHeight + .1 * web.em
                radius: .5 * web.em
                color: chip.on ? Theme.onpric : Theme.s3

                W.Label {
                    id: marca
                    anchors.centerIn: parent
                    text: chip.mark
                    color: chip.on ? Theme.pric : Theme.on
                    size: .8
                    weight: 750
                }
            }

            W.Label {
                anchors.verticalCenter: parent.verticalCenter
                text: chip.name
                color: chip.fg
                size: .92
                weight: 650
            }
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: web.fuente(chip.key, chip)
        }

        W.Ease {
            id: radio
            kind: "sp"
            goal: .9 * web.rk * web.em
        }

        // translate: 0, -.45rem, .35rem, -.15rem, 0 en 320 ms.
        SequentialAnimation {
            id: sacudida

            NumberAnimation { target: chip; property: "dx"; to: -.45 * web.em; duration: 80 }
            NumberAnimation { target: chip; property: "dx"; to: .35 * web.em; duration: 80 }
            NumberAnimation { target: chip; property: "dx"; to: -.15 * web.em; duration: 80 }
            NumberAnimation { target: chip; property: "dx"; to: 0; duration: 80 }
        }
    }

    // Un resultado, como `.wr`: 16:9, la resolución abajo a la izquierda, la marca de la fuente
    // arriba a la derecha, la tilde si ya está en la carpeta y el aro mientras baja.
    component Resultado: Item {
        id: tile

        required property var modelData
        readonly property var item: modelData
        readonly property var dl: Core.webDl[WW.key(item)] || null
        readonly property string path: WW.downloaded(Core.wallpapers.files, item) || (dl && dl.state === "listo" ? dl.path : "")
        readonly property bool busy: dl !== null && dl.state === "bajando"
        readonly property real progress: dl ? dl.progress : 0
        readonly property bool chosen: path !== "" && web.actual === path

        objectName: "resultado-" + item.source + "-" + item.id

        // 6 px de `pri` con 3 px de `surface` adentro, como la miniatura elegida.
        Repeater {
            model: [[6, Theme.pri], [3, Theme.surface]]

            Rectangle {
                required property var modelData

                anchors.fill: parent
                anchors.margins: -modelData[0]
                radius: radio.value + modelData[0]
                color: modelData[1]
                opacity: tile.chosen ? 1 : 0

                Behavior on opacity {
                    NumberAnimation { duration: Motion.still ? 0 : 200 }
                }
            }
        }

        ClippingRectangle {
            anchors.fill: parent
            radius: radio.value
            color: Theme.s2

            Image {
                objectName: "imagen"
                anchors.fill: parent
                source: web.shown ? tile.item.thumb : ""
                sourceSize: Qt.size(400, 225)
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }

            Insignia {
                anchors.left: parent.left
                anchors.bottom: parent.bottom
                anchors.margins: .35 * web.em
                text: WW.size(tile.item)
            }

            Insignia {
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: .35 * web.em
                text: (WW.SOURCES.find(s => s[0] === tile.item.source) || ["", "", "?"])[2]
            }

            // `.ok`
            Rectangle {
                objectName: "tilde"
                visible: tile.path !== ""
                x: .35 * web.em
                y: .35 * web.em
                width: 1.6 * web.em
                height: width
                radius: width / 2
                color: Theme.pri

                Loader {
                    anchors.centerIn: parent
                    active: web.iconos
                    source: "../bar/Icon.qml"
                    onLoaded: {
                        item.text = "check";
                        item.color = Qt.binding(() => Theme.onpri);
                        item.size = Qt.binding(() => 1.05 * web.em);
                    }
                }

                W.Label {
                    anchors.centerIn: parent
                    visible: !web.iconos
                    text: "✓"
                    color: Theme.onpri
                    weight: 700
                }
            }

            // `.rg`: el aro mientras baja. El núcleo solo dice el comienzo (0) y el final (1): en
            // el medio, un cuarto de aro que gira (quieto con movimiento reducido).
            Rectangle {
                objectName: "aro"
                anchors.fill: parent
                visible: tile.busy
                color: "#88000000"

                Shape {
                    id: aro
                    objectName: "giro"

                    readonly property real shown: tile.progress >= 1 ? 1 : .25
                    readonly property bool spinning: giro.running

                    anchors.centerIn: parent
                    width: 3 * web.em
                    height: width
                    layer.enabled: true
                    layer.samples: 4

                    RotationAnimation on rotation {
                        id: giro
                        from: 0
                        to: 360
                        duration: 1000
                        loops: Animation.Infinite
                        running: tile.busy && tile.progress < 1 && !Motion.still
                    }

                    ShapePath {
                        fillColor: "transparent"
                        strokeColor: "#44ffffff"
                        strokeWidth: 3.5 / 36 * aro.width

                        PathAngleArc {
                            centerX: aro.width / 2
                            centerY: aro.width / 2
                            radiusX: 15 / 36 * aro.width
                            radiusY: radiusX
                            startAngle: 0
                            sweepAngle: 360
                        }
                    }

                    ShapePath {
                        fillColor: "transparent"
                        strokeColor: "white"
                        strokeWidth: 3.5 / 36 * aro.width
                        capStyle: ShapePath.RoundCap

                        PathAngleArc {
                            centerX: aro.width / 2
                            centerY: aro.width / 2
                            radiusX: 15 / 36 * aro.width
                            radiusY: radiusX
                            startAngle: -90
                            sweepAngle: 360 * Math.max(0, Math.min(1, aro.shown))
                        }
                    }
                }
            }
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: web.elegir(tile.item, tile.path, tile.mapToItem(null, tile.width / 2, tile.height / 2))
        }

        W.Ease {
            id: radio
            kind: "sp"
            goal: (tile.chosen ? 2 : 1) * web.rk * web.em
        }
    }

    // `.rz` y `.mk` de un resultado.
    component Insignia: Rectangle {
        property alias text: texto.text

        width: texto.implicitWidth + .9 * web.em
        height: texto.implicitHeight + .1 * web.em
        radius: .55 * web.em
        color: "#bb000000"

        W.Label {
            id: texto
            anchors.centerIn: parent
            color: "white"
            size: .8
            weight: 700
            tabular: true
        }
    }

    // `.skl`: un brillo que cruza de izquierda a derecha; quieto con movimiento reducido.
    component Esqueleto: ClippingRectangle {
        id: skl

        property real p: 1
        readonly property bool moving: brillo.running

        objectName: "esqueleto"
        radius: web.rk * web.em
        color: Theme.s2

        Rectangle {
            x: -2 * skl.width * skl.p
            width: 3 * skl.width
            height: skl.height
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: .35; color: Theme.s2 }
                GradientStop { position: .5; color: Theme.s3 }
                GradientStop { position: .65; color: Theme.s2 }
            }
        }

        NumberAnimation on p {
            id: brillo
            from: 1
            to: 0
            duration: 1400
            loops: Animation.Infinite
            running: !Motion.still && skl.visible
        }
    }

    W.Group {
        width: web.width

        W.SetRow {
            full: true

            Column {
                width: parent.width
                spacing: .4 * web.em

                W.Label {
                    leftPadding: .3 * web.em
                    text: I18n.t("Buscar fondos")
                    weight: 700
                }

                W.Field {
                    objectName: "buscar-fondos"
                    width: parent.width
                    h: 2.9
                    pad: 1
                    textSize: 1
                    icon: web.iconos ? "search" : ""
                    placeholder: I18n.t("montañas, ciudad de noche…")
                    onTextChanged: {
                        web.query = text;
                        espera.restart();
                    }
                    onAccepted: web.buscar()
                }
            }
        }

        W.SetRow {
            label: I18n.t("Fuentes")
            desc: I18n.t("Al menos una encendida")

            Row {
                spacing: .4 * web.em

                Repeater {
                    model: WW.SOURCES

                    Chip {
                        required property var modelData

                        key: modelData[0]
                        name: modelData[1]
                        mark: modelData[2]
                    }
                }
            }
        }

        W.SetRow {
            objectName: "fila-resolucion"
            label: I18n.t("Resolución")
            desc: web.mon ? I18n.t("Tu monitor es de {0}", web.mon.w + " × " + web.mon.h) : ""

            W.Seg {
                options: WW.RES.map(r => [r[0], r[3]])
                current: web.res
                onPicked: v => web._res = v
            }
        }
    }

    // `.wn`
    Row {
        x: .3 * web.em
        width: web.width - 2 * x
        spacing: .5 * web.em

        Loader {
            active: web.iconos
            visible: active
            anchors.verticalCenter: parent.verticalCenter
            source: "../bar/Icon.qml"
            onLoaded: {
                item.text = "verified_user";
                item.color = Qt.binding(() => Theme.dim);
                item.size = Qt.binding(() => 1.1 * web.em);
            }
        }

        W.Label {
            width: parent.width - (web.iconos ? 1.6 * web.em : 0)
            text: I18n.t("Solo fondos aptos para todo público. Se guardan en tu carpeta de fondos.")
            dim: true
            size: .86
            wrapMode: Text.Wrap
        }
    }

    W.Group {
        width: web.width

        W.SetRow {
            objectName: "encabezado"
            label: web.query.trim() !== "" ? I18n.t("Resultados para «{0}»", web.query.trim()) : I18n.t("Populares")
            desc: web.status.loading ? I18n.t("Buscando…")
                : web.status.failed || web.list.length === 0 ? ""
                : web.list.length === 1 ? I18n.t("1 fondo de {0} o más", WW.label(web.res))
                : I18n.t("{0} fondos de {1} o más", web.list.length, WW.label(web.res))
        }

        Repeater {
            model: WW.SOURCES

            W.SetRow {
                id: falla

                required property var modelData
                readonly property var error: web.status.errors.find(e => e[0] === modelData[0]) || null

                objectName: "error-" + modelData[0]
                visible: error !== null && !web.status.loading
                icon: web.iconos ? "cloud_off" : ""
                label: I18n.t("No se pudo buscar en {0}", modelData[1])
                desc: error ? I18n.msg(error[2]) : ""

                W.Btn {
                    objectName: "reintentar-" + falla.modelData[0]
                    icon: web.iconos ? "refresh" : ""
                    text: I18n.t("Reintentar")
                    onClicked: web.reintentar(falla.modelData[0])
                }
            }
        }

        W.SetRow {
            objectName: "error-bajada"
            visible: web._falla !== ""
            icon: web.iconos ? "cloud_off" : ""
            label: I18n.t("No se pudo bajar el fondo")
            desc: I18n.msg(web._falla)
        }

        W.SetRow {
            full: true
            visible: grilla.total > 0 || web.empty || web.more

            Column {
                width: parent.width
                spacing: .3 * web.em

                Item {
                    id: grilla

                    readonly property real gap: .4 * web.em
                    readonly property int cols: WW.columns(width, web.em)
                    readonly property real tileW: (width - (cols - 1) * gap) / cols
                    readonly property real tileH: tileW * 9 / 16
                    readonly property int total: web.list.length + web.skeletons

                    function place(i) {
                        return { x: (i % cols) * (tileW + gap), y: Math.floor(i / cols) * (tileH + gap) };
                    }

                    objectName: "resultados"
                    visible: total > 0
                    width: parent.width
                    height: Math.ceil(total / cols) * (tileH + gap) - gap

                    Repeater {
                        model: web.list

                        Resultado {
                            required property int index

                            x: grilla.place(index).x
                            y: grilla.place(index).y
                            width: grilla.tileW
                            height: grilla.tileH
                        }
                    }

                    Repeater {
                        model: web.skeletons

                        // Sin propiedades `required`: `index` llega del Repeater.
                        Esqueleto {
                            x: grilla.place(web.list.length + index).x
                            y: grilla.place(web.list.length + index).y
                            width: grilla.tileW
                            height: grilla.tileH
                        }
                    }
                }

                // `.wempty`
                Column {
                    id: vacio

                    readonly property string title: web.lowerRes === "" ? I18n.t("No se encontró nada")
                        : web.query.trim() !== "" ? I18n.t("No hay fondos de {0} para «{1}»", WW.label(web.res), web.query.trim())
                        : I18n.t("No hay fondos de {0} por ahora", WW.label(web.res))

                    objectName: "vacio"
                    visible: web.empty
                    width: parent.width
                    topPadding: 1.6 * web.em
                    bottomPadding: 1.6 * web.em
                    spacing: .35 * web.em

                    Loader {
                        active: web.iconos
                        visible: active
                        anchors.horizontalCenter: parent.horizontalCenter
                        source: "../bar/Icon.qml"
                        onLoaded: {
                            item.text = Qt.binding(() => web.lowerRes !== "" ? "photo_size_select_large" : "image_search");
                            item.color = Qt.binding(() => Theme.pri);
                            item.size = Qt.binding(() => 2.2 * web.em);
                        }
                    }

                    W.Label {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: vacio.title
                        weight: 700
                        wrapMode: Text.Wrap
                    }

                    W.Label {
                        width: parent.width
                        visible: web.lowerRes === ""
                        horizontalAlignment: Text.AlignHCenter
                        text: I18n.t("Probá con otra palabra, como montañas, mar o ciudad.")
                        dim: true
                        wrapMode: Text.Wrap
                    }

                    Item {
                        width: 1
                        height: .05 * web.em
                    }

                    W.Btn {
                        objectName: "ver-mas-baja"
                        visible: web.lowerRes !== ""
                        anchors.horizontalCenter: parent.horizontalCenter
                        kind: "t"
                        text: web.lowerRes !== "" ? I18n.t("Ver en {0}", WW.label(web.lowerRes)) : ""
                        onClicked: web._res = web.lowerRes
                    }
                }

                W.Btn {
                    objectName: "cargar-mas"
                    visible: web.more
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: I18n.t("Cargar más")
                    onClicked: web.cargarMas()
                }
            }
        }
    }
}
