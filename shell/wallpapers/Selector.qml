import QtQuick
import Quickshell
import "../core"
import "../core/config.js" as C
import "../core/core.js" as K
import "../core/dirs.js" as D
import "../settings"
import "../widgets"
import "../widgets/widgets.js" as W
import "wallpapers.js" as F

// El selector de fondos, como `fondos()` del prototipo: recorrerlos muestra sus colores en toda
// la shell; Enter pone el elegido y Esc deja todo como estaba.
Column {
    id: view

    readonly property var th: Theme.of(view)

    // Lo asigna PanelItem.
    property var panel: null
    // La pestaña Web: busca fondos en la web (lo mismo que Ajustes → Apariencia → Web).
    property bool web: false
    // Icon.qml pide Qt ≥ 6.7: sin él, la búsqueda web va sin íconos.
    readonly property bool iconos: Qt.createComponent("../bar/Icon.qml").status === Component.Ready

    readonly property real em: Config.em
    readonly property bool delFondo: Config.c.fuente === "wallpaper"
    // El que está puesto.
    readonly property string actual: K.wallpaperPath(Config.c, Core.fondosDir, Config.home)
    readonly property string carpeta: Config.c.carpeta

    // El filtro: de dónde salen y el grupo de color, o -1.
    property string from: "todos"
    property int hue: -1
    property bool grid: false
    // El elegido, su lugar en `shown` y cuál de sus colores.
    property string sel: ""
    property int seed: 0

    // Todos los fondos y los que pasan el filtro. Cambian solo si cambia la lista, para no
    // rehacer la tira con cada color que llega.
    property var all: []
    property var shown: []
    readonly property string _all: JSON.stringify(F.list(K.FONDOS, Core.fondosDir, Core.wallpapers.files, actual))
    readonly property string _shown: JSON.stringify(F.filter(all, from, hue, Core.imageSeeds))
    on_AllChanged: _armar()
    on_ShownChanged: _filtrar()

    readonly property string _hues: JSON.stringify(F.hues(all, Core.imageSeeds))
    readonly property var hues: JSON.parse(_hues)
    readonly property var entry: shown[F.find(shown, sel)] || null
    // Los colores del elegido: los de la configuración o los que ya se leyeron.
    readonly property var seeds: sel === actual ? Core.seeds : Core.imageSeeds[sel] || []
    // El núcleo no pudo leer la imagen. Uno animado sin primer cuadro (sin ffmpeg) no está roto:
    // va con los colores del tema.
    readonly property bool broken: !F.animated(sel) && !!Core.imageSeeds[sel] && Core.imageSeeds[sel].length === 0
    readonly property bool inUse: sel === actual && seed === Config.c.semilla

    // Cómo estaba abierto; cuando cambia, este panel se cierra.
    property var _abierto: null
    property bool _vivo: false

    spacing: 1 * em

    function _armar() {
        all = JSON.parse(_all);
        if (!_vivo)
            return;
        // Los colores de los que todavía no se leyeron, para el filtro y las muestras.
        const faltan = all.map(e => e.path).filter(p => !Core.imageSeeds[p]);
        if (faltan.length)
            Core.askSeeds(faltan);
        _agregada();
    }

    function _filtrar() {
        shown = JSON.parse(_shown);
        if (_vivo && shown.length && F.find(shown, sel) < 0)
            choose(shown[0].path);
    }

    // La imagen recién agregada queda elegida, apenas el núcleo la lista.
    function _agregada() {
        const p = Wallpapers.added;
        if (p === "" || F.find(all, p) < 0)
            return;
        Wallpapers.added = "";
        from = "todos";
        hue = -1;
        choose(p);
    }

    function choose(path) {
        if (path === "")
            return;
        sel = path;
        seed = path === actual ? Config.c.semilla : 0;
        _mirar();
    }

    // Una opción de "origen": de dónde salen, o la pestaña Web. En la Web no hay vista previa.
    function pick(v) {
        web = v === "web";
        // El teclado vuelve al selector, aunque lo tuviera el campo de búsqueda.
        view.forceActiveFocus();
        if (web) {
            Core.endPreview();
            return;
        }
        from = v;
        _mirar();
    }

    function move(d) {
        choose(F.step(shown, sel, d));
    }

    // Muestra los colores del elegido, sin ponerlo. Con un tema fijo no cambian.
    function _mirar() {
        if (!_vivo || !delFondo || web)
            return;
        if (!entry || inUse || broken)
            Core.endPreview();
        else
            Core.showPreview(_pedido(F.choice(entry, seed)));
    }

    function _pedido(cambios) {
        return K.paletteRequest(Object.assign({}, Config.c, cambios), Core.fondosDir, C.TH, Config.home);
    }

    // Pone el elegido y cierra: el fondo nuevo crece desde el borde donde está el panel.
    function use() {
        if (!entry || broken)
            return;
        // Elegir acá, aunque sea el de ahora o solo su color, gana a una bajada de la web.
        Core.webDropPick();
        _vivo = false;
        if (!inUse) {
            const cambios = F.choice(entry, seed);
            const otra = JSON.stringify(_pedido(cambios)) !== JSON.stringify(_pedido({}));
            if (sel !== actual) {
                const s = Quickshell.screens.find(x => x.name === Panels.shown.screen);
                Ctl.wallFrom(Panels.shown.screen, s ? s.width / 2 : 0, s && Config.c.lugar === "abajo" ? s.height : 0);
            }
            Config.setAll(cambios);
            // Los colores de la vista previa quedan hasta que lleguen los mismos, ya puestos.
            Core.endPreview(otra);
        } else {
            Core.endPreview();
        }
        if (panel)
            panel.close();
    }

    // Se cierra sin poner nada: todo vuelve a como estaba.
    function _soltar() {
        if (!_vivo)
            return;
        _vivo = false;
        Wallpapers.added = "";
        Core.endPreview();
    }

    onCarpetaChanged: if (_vivo) Core.wallpaperDir(carpeta)

    // Si la imagen elegida resulta estar rota, no quedan los colores de la anterior.
    onBrokenChanged: if (broken) _mirar()

    Component.onCompleted: {
        _abierto = Panels.shown;
        Core.watch("wallpapers");
        Core.wallpaperDir(carpeta);
        sel = actual;
        seed = Config.c.semilla;
        _vivo = true;
        _armar();
        _filtrar();
        view.forceActiveFocus();
    }
    Component.onDestruction: {
        _soltar();
        Core.unwatch("wallpapers");
    }

    Connections {
        target: Panels

        function onShownChanged() {
            if (Panels.shown !== view._abierto)
                view._soltar();
        }
    }

    Connections {
        target: Wallpapers

        function onAddedChanged() {
            if (view._vivo)
                view._agregada();
        }
    }

    // En la Web, las flechas marcan un resultado y Enter lo toca.
    function _teclaWeb(ev) {
        const d = ({ [Qt.Key_Left]: -1, [Qt.Key_Right]: 1, [Qt.Key_Up]: -buscador.columns, [Qt.Key_Down]: buscador.columns })[ev.key];
        if (d !== undefined) {
            buscador.mover(d);
            // Si las flechas llegaron desde el campo de búsqueda, Enter ya no busca: toca.
            view.forceActiveFocus();
        } else if (ev.key === Qt.Key_Return || ev.key === Qt.Key_Enter)
            buscador.tocarCursor();
        else
            return;
        ev.accepted = true;
    }

    Keys.onPressed: ev => {
        if (web) {
            _teclaWeb(ev);
            return;
        }
        const fila = grid && vista.item ? vista.item.columns : 1;
        const d = ({ [Qt.Key_Left]: -1, [Qt.Key_Right]: 1, [Qt.Key_Up]: -fila, [Qt.Key_Down]: fila, [Qt.Key_Home]: -shown.length, [Qt.Key_End]: shown.length })[ev.key];
        if (d !== undefined)
            move(d);
        else if (ev.key === Qt.Key_Return || ev.key === Qt.Key_Enter)
            use();
        else
            return;
        ev.accepted = true;
    }

    // El título se estira y lo demás va a la derecha; si no entra, baja.
    Flow {
        width: view.width
        spacing: .6 * view.em

        Label {
            readonly property real resto: rotacion.width + parent.spacing + origen.width + (colores.visible ? colores.width + parent.spacing : 0) + (botones.visible ? botones.width + parent.spacing : 0) + parent.spacing

            width: Math.max(implicitWidth, view.width - resto - 1)
            height: origen.rowHeight
            verticalAlignment: Text.AlignVCenter
            text: I18n.t("Fondos")
            size: 1.15
            weight: 700
        }

        // La rotación automática, la misma que en Ajustes → Apariencia.
        RotChip {
            id: rotacion
            objectName: "rotacion"
        }

        Seg {
            id: origen
            objectName: "origen"
            width: Math.min(implicitWidth, view.width)
            options: I18n.opts(F.FROM).concat([["web", I18n.t("Web")]])
            current: view.web ? "web" : view.from
            onPicked: v => view.pick(v)
        }

        Row {
            id: colores
            objectName: "colores"
            visible: !view.web && view.hues.length > 0
            spacing: .1 * view.em

            Repeater {
                model: view.hues

                Item {
                    id: tono

                    required property int modelData
                    readonly property bool chosen: view.hue === modelData

                    objectName: "tono-" + modelData
                    Accessible.name: I18n.t(F.HU[modelData][1])
                    width: 2.5 * view.em
                    height: origen.rowHeight

                    // El anillo: 5 px de `on` con 2,5 px de `surface` adentro.
                    Repeater {
                        model: tono.chosen ? [[5, view.th.on], [2.5, view.th.surface]] : []

                        Rectangle {
                            required property var modelData

                            anchors.centerIn: parent
                            width: punto.width + 2 * modelData[0]
                            height: width
                            radius: punto.radius + modelData[0]
                            color: modelData[1]
                        }
                    }

                    Rectangle {
                        id: punto
                        anchors.centerIn: parent
                        width: 1.35 * view.em
                        height: width
                        radius: esquina.value
                        color: W.oklch(.72, .13, F.HU[tono.modelData][0])
                    }

                    Ease {
                        id: esquina
                        kind: "sp"
                        goal: (tono.chosen ? .4 : .675) * view.em
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: view.hue = tono.chosen ? -1 : tono.modelData
                    }
                }
            }
        }

        Row {
            id: botones
            visible: !view.web
            spacing: .4 * view.em

            Btn {
                objectName: "cuadricula"
                Accessible.name: I18n.t("Ver en cuadrícula")
                icon: view.iconos ? "grid_view" : ""
                square: true
                on: view.grid
                onClicked: view.grid = !view.grid
            }

            Btn {
                objectName: "azar"
                Accessible.name: I18n.t("Uno al azar")
                icon: view.iconos ? "casino" : ""
                square: true
                onClicked: view.choose(F.other(view.shown, view.sel, Math.random()))
            }

            Btn {
                objectName: "agregar"
                Accessible.name: I18n.t("Agregar una imagen")
                icon: view.iconos ? "add_photo_alternate" : ""
                square: true
                onClicked: Wallpapers.add()
            }
        }
    }

    Loader {
        id: vista
        width: view.width
        visible: !view.web && view.shown.length > 0
        sourceComponent: view.grid ? cuadricula : tira
    }

    Component {
        id: tira

        Carousel {
            objectName: "carrusel"
            items: view.shown
            selected: view.sel
            current: view.actual
            onMoved: d => view.move(d)
            onPicked: path => path === view.sel ? view.use() : view.choose(path)
        }
    }

    Component {
        id: cuadricula

        Mosaic {
            objectName: "mosaico"
            items: view.shown
            selected: view.sel
            current: view.actual
            onPicked: path => path === view.sel ? view.use() : view.choose(path)
        }
    }

    Empty {
        objectName: "vacio"
        width: view.width
        visible: !view.web && view.shown.length === 0
        text: view.hue >= 0 ? I18n.t("Ningún fondo con ese color.") : I18n.t("Todavía no hay imágenes en tu carpeta.")
    }

    WebWalls {
        id: buscador
        objectName: "web"
        width: view.width
        visible: view.web
        // Los resultados se desplazan adentro, con el alto máximo de la cuadrícula de la carpeta:
        // el panel no crece cuando llegan más.
        alto: 22.5 * view.em
        iconos: view.iconos
        screen: Panels.shown ? Panels.shown.screen : ""
    }

    Item {
        width: view.width
        height: Math.max(datos.height, pie.height)
        visible: !view.web && view.entry !== null

        Column {
            id: datos
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - pie.width - .7 * view.em
            spacing: .1 * view.em

            Label {
                objectName: "nombre"
                width: parent.width
                text: F.label(view.sel)
                size: 1.15
                weight: 700
                elide: Text.ElideRight
            }

            Label {
                objectName: "procedencia"
                width: parent.width
                text: view.broken ? I18n.t("No pude abrir la imagen")
                    : (view.entry && view.entry.own ? (F.byAi(view.sel) ? I18n.t("Creado con IA") : D.relHome(view.sel, Config.home)) : I18n.t("Incluido en Smooty"))
                        + (view.delFondo ? "" : ". " + I18n.t("Los colores salen del tema fijo"))
                size: .9
                dim: true
                elide: Text.ElideMiddle
            }
        }

        Row {
            id: pie
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 1 * view.em

            Swatches {
                objectName: "muestras"
                anchors.verticalCenter: parent.verticalCenter
                // Con matugen el color lo elige él.
                visible: view.delFondo && Config.c.motor === "smooty" && view.seeds.length > 0
                size: 2.4
                seeds: view.seeds
                current: view.seed < view.seeds.length ? view.seed : 0
                onPicked: i => {
                    view.seed = i;
                    view._mirar();
                }
            }

            Btn {
                objectName: "usar"
                kind: "p"
                icon: view.iconos && view.inUse ? "check" : ""
                text: view.inUse ? I18n.t("En uso") : I18n.t("Usar este fondo")
                keys: view.inUse ? "" : "Enter"
                enabled: !view.broken
                opacity: enabled ? 1 : .45
                onClicked: view.use()
            }
        }
    }
}
