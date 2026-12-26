import QtQuick
import QtQuick.Shapes
import Quickshell.Widgets
import "../core"
import "../core/core.js" as K
import "../widgets" as W
import "webwall.js" as WW

// Ajustes → Apariencia → Fondo, pestaña Web: busca fondos en Wallhaven (lo hace el núcleo) y baja a la carpeta de fondos el que se toca. Busca por primera vez al verse, y las
// miniaturas de la web se cargan solo mientras se ve. Cerca del final de los resultados pide la
// página siguiente (scroll infinito). El corazón de cada resultado lo guarda en Favoritos sin
// bajarlo; el chip Favoritos muestra solo esos, y lo escrito los filtra en vez de buscar.
Column {
    id: web

    // Icon.qml pide Qt ≥ 6.7: sin él, va sin íconos.
    property bool iconos: false

    // Lo escrito en "Buscar fondos" y la resolución elegida (vacía, la del monitor) quedan en
    // Settings para la sesión: al volver a abrir Apariencia siguen ahí.
    readonly property string query: Settings.webQuery
    // Las fuentes donde se busca: por ahora solo Wallhaven.
    readonly property var sources: WW.SOURCES.map(s => s[0])

    readonly property bool shown: visible
    // El monitor donde se elige: el de Ajustes, o el del selector.
    property string screen: Settings.screen
    // El resultado marcado con el teclado (el selector lo mueve con las flechas); -1, ninguno.
    property int cursor: -1
    // El alto fijo de los resultados, que se desplazan adentro (el selector); 0, crecen con lo que
    // llega y se desplaza lo que contiene a la búsqueda (el cuerpo de Ajustes).
    property real alto: 0
    readonly property int columns: grilla.cols
    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    // Se ven solo los favoritos (de cualquier búsqueda): lo escrito los filtra, sin buscar.
    property bool favoritos: false
    // Se tocó el corazón con la lista de favoritos llena.
    property bool lleno: false
    readonly property var favs: Config.c.favoritos
    readonly property var mon: WW.monitor(Core.display.outputs, screen)
    readonly property string res: _resolucion(mon)
    // Lo que se buscó por última vez (no lo que se está escribiendo), para el encabezado.
    readonly property string buscada: {
        try {
            return JSON.parse(Settings.webDone).query;
        } catch (e) {
            return "";
        }
    }
    // Ya se esperó a saber el monitor y no llegó: se busca con la de fábrica.
    property bool _sinMonitor: false
    readonly property var status: favoritos ? { loading: false, loadingMore: false, errors: [], failed: false, more: false } : WW.status(Core.web, sources)
    readonly property var list: favoritos ? WW.favItems(favs, query, res) : WW.items(Core.web, sources, res)
    // Cada resultado por su clave, para las miniaturas.
    readonly property var _porClave: {
        const m = {};
        for (const it of list)
            m[WW.key(it)] = it;
        return m;
    }
    // Esqueletos: una grilla entera mientras no hay nada, unos pocos al final mientras llega más.
    readonly property int skeletons: status.loading && list.length === 0 ? 12 : status.loading || status.loadingMore ? 6 : 0
    readonly property string lowerRes: WW.lower(res)
    readonly property bool empty: !favoritos && Settings.webDone !== "" && !status.loading && !status.loadingMore && !status.failed && list.length === 0
    readonly property bool more: status.more && !status.loading && !status.loadingMore && list.length > 0
    // Las fuentes a las que les falló la página siguiente: se avisa al final, no arriba.
    readonly property var fallaMas: favoritos ? [] : WW.failedMore(Core.web, sources)
    // En Favoritos, por qué no se ve ninguno: `ninguno` marcado, `texto` (nada coincide con lo
    // escrito) o `res` (ninguno de la resolución elegida); vacío si se ve alguno.
    readonly property string vacioFav: !favoritos || list.length > 0 ? "" : favs.length === 0 ? "ninguno" : WW.favMatches(favs, query) === 0 ? "texto" : "res"
    // La resolución más baja en la que hay favoritos, y cuántos ([clave, cuántos]); null si no hay.
    readonly property var favMasBaja: favoritos ? WW.favLower(favs, query, res) : null
    // Lo que se desplaza con los resultados (ver `_desplazable`).
    property Item _flick: null
    // Cuántos había al pedir la página siguiente (-1, ninguna pedida) y cuántas páginas seguidas
    // no sumaron nada: con tres, deja de pedir solo y ofrece "Seguir buscando".
    property int _antes: -1
    property int _vacias: 0
    readonly property bool parado: _vacias >= 3
    // El fondo que se ve ahora.
    readonly property string actual: K.wallpaperPath(Config.c, Core.fondosDir, Config.home)

    // Cómo va la bajada del último que se tocó; su error se muestra.
    readonly property var _ultima: Core.webDl[Core.webLast] || null
    readonly property string _falla: _ultima && _ultima.state === "error" ? _ultima.msg : ""

    spacing: .6 * em

    function buscar() {
        espera.stop();
        _antes = -1;
        _vacias = 0;
        Settings.webDone = _pedido();
        Core.webSearch(WW.request(Settings.webQuery, sources, _resolucion(), 1));
    }

    function borrar() {
        campo.text = "";
        if (!favoritos)
            buscar();
        campo.forceActiveFocus();
    }

    // Prende o apaga Favoritos. Al volver a los resultados, busca lo escrito si cambió.
    function verFavoritos(on) {
        espera.stop();
        cursor = -1;
        favoritos = on;
        if (!on)
            _alVerse();
    }

    // El corazón: lo guarda en Favoritos (con lo que se buscó) o lo saca. Con la lista llena, lo
    // dice un rato.
    function marcar(item) {
        const nuevos = WW.toggleFav(favs, item, favoritos ? "" : buscada);
        lleno = nuevos === null;
        if (lleno)
            sinLugar.restart();
        else
            Config.set("favoritos", nuevos);
    }

    // La página que falló, con lo de antes a la vista.
    function reintentar(source) {
        const w = Core.web[source];
        if (w && w.page > 1)
            _antes = list.length;
        Core.webSearch(WW.request(Settings.webQuery, [source], _resolucion(), w ? w.page : 1));
    }

    function cargarMas() {
        _antes = list.length;
        for (const g of WW.morePages(Core.web, sources))
            Core.webSearch(WW.request(Settings.webQuery, g.sources, _resolucion(), g.page));
    }

    // Lo pone Core: el ya bajado enseguida, si no al terminar de bajar (si sigue siendo el último
    // que se tocó). El fondo nuevo crece desde `punto`.
    function elegir(item, path, punto) {
        Core.webPick(item, path, screen, punto, web);
    }

    // Mueve la marca `d` lugares, sin pasarse de las puntas.
    function mover(d) {
        if (list.length === 0)
            return;
        cursor = Math.max(0, Math.min(list.length - 1, cursor < 0 ? 0 : cursor + d));
    }

    // Toca el marcado.
    function tocarCursor() {
        const tile = cursor >= 0 ? resultadosRep.itemAt(cursor) : null;
        if (tile)
            tile.tocar();
    }

    // La resolución elegida o, si no, la del monitor (`m`; sin darlo, se calcula ahora). Las
    // funciones la calculan cada vez: en `onMonChanged` o `onResChanged`, `res` y `mon` podrían
    // no estar al día.
    function _resolucion(m) {
        const monitor = m === undefined ? WW.monitor(Core.display.outputs, screen) : m;
        return Settings.webRes || (monitor ? WW.forMonitor(monitor.w, monitor.h) : WW.RES[WW.RES.length - 1][0]);
    }

    // La primera página de lo que se ve ahora, como se le pide al núcleo.
    function _pedido() {
        return JSON.stringify(WW.request(Settings.webQuery, sources, _resolucion(), 1));
    }

    // Al verse, busca si lo que se ve no es lo último que se buscó. Sin saber el monitor (y sin
    // resolución elegida), primero lo pregunta y espera un poco a saberlo.
    function _alVerse() {
        if (!shown || favoritos)
            return;
        if (Core.display.outputs.length === 0)
            Core.queryDisplay();
        if (Settings.webRes === "" && !WW.monitor(Core.display.outputs, screen) && !_sinMonitor) {
            if (!esperaMonitor.running)
                esperaMonitor.start();
            return;
        }
        if (Settings.webDone !== _pedido())
            buscar();
    }

    // Las miniaturas van por clave: cuando llega otra página se agregan al final y las de antes
    // quedan como están (no se vuelven a crear ni a cargar). Si cambia el principio, se rehacen.
    function _sincronizar() {
        const claves = list.map(WW.key);
        let igual = modelo.count <= claves.length;
        for (let i = 0; igual && i < modelo.count; i++)
            igual = modelo.get(i).key === claves[i];
        if (!igual) {
            modelo.clear();
            cursor = -1;
            lista.contentY = 0;
        }
        for (let i = modelo.count; i < claves.length; i++)
            modelo.append({ key: claves[i] });
    }

    function _esFlick(f) {
        return !!f.contentItem && typeof f.contentY === "number" && typeof f.contentHeight === "number";
    }

    // Lo que se desplaza con los resultados: su propia lista, si tienen alto fijo; si no, lo que
    // contiene a la búsqueda (el cuerpo de Ajustes). null si nada se desplaza.
    function _desplazable() {
        if (alto > 0)
            return lista;
        let f = web.parent;
        while (f && !_esFlick(f))
            f = f.parent;
        return f;
    }

    // Deja a la vista el marcado con el teclado: desplaza todo lo que lo contiene (la lista de
    // resultados y el panel del selector, o el cuerpo de Ajustes).
    function _verMarcado() {
        const tile = cursor >= 0 ? resultadosRep.itemAt(cursor) : null;
        for (let f = tile ? tile.parent : null; f; f = f.parent) {
            if (!_esFlick(f) || !f.interactive)
                continue;
            const y = tile.mapToItem(f.contentItem, 0, 0).y, m = .5 * em;
            if (y - m < f.contentY)
                f.contentY = Math.max(0, y - m);
            else if (y + tile.height + m > f.contentY + f.height)
                f.contentY = Math.max(0, Math.min(f.contentHeight - f.height, y + tile.height + m - f.height));
        }
        _quizasMas();
    }

    // Llegó la página siguiente que se pidió: si no sumó nada, cuenta (una que falló, no).
    function _contarVacias() {
        if (_antes < 0 || WW.status(Core.web, sources).loadingMore)
            return;
        if (WW.failedMore(Core.web, sources).length === 0)
            _vacias = list.length > _antes ? 0 : _vacias + 1;
        _antes = -1;
    }

    // "Seguir buscando": pide la siguiente y vuelve a pedir solo.
    function seguir() {
        _vacias = 0;
        cargarMas();
    }

    // Scroll infinito: a menos de fila y media del final, pide la página siguiente. Al pedirla,
    // `more` queda en falso hasta que llega o falla: no se pide dos veces. Si nada se desplaza,
    // el final ya está a la vista. Después de tres páginas seguidas vacías, para.
    function _quizasMas() {
        _flick = _desplazable();
        // Mientras espera para buscar lo que se escribe, lo de antes ya no importa.
        if (!shown || favoritos || !more || parado || espera.running)
            return;
        const f = _flick;
        if (f && grilla.mapToItem(f.contentItem, 0, grilla.height).y - (f.contentY + f.height) > 1.5 * (grilla.tileH + grilla.gap))
            return;
        cargarMas();
    }

    onCursorChanged: Qt.callLater(_verMarcado)
    onListChanged: {
        _sincronizar();
        _contarVacias();
        Qt.callLater(_quizasMas);
    }
    onMoreChanged: Qt.callLater(_quizasMas)
    onShownChanged: {
        _alVerse();
        Qt.callLater(_quizasMas);
    }
    onResChanged: _alVerse()
    onMonChanged: _alVerse()
    Component.onCompleted: {
        _sincronizar();
        _alVerse();
        _flick = _desplazable();
    }
    // Sin la miniatura, lo que falta bajar crece desde el centro del monitor.
    Component.onDestruction: Core.webForgetPoint(web)

    ListModel {
        id: modelo
    }

    // Al desplazarse, o al cambiar lo que mide, puede quedar cerca del final.
    Connections {
        target: web._flick

        function onContentYChanged() {
            Qt.callLater(web._quizasMas);
        }
        function onHeightChanged() {
            Qt.callLater(web._quizasMas);
        }
        function onContentHeightChanged() {
            Qt.callLater(web._quizasMas);
        }
    }

    Timer {
        id: espera
        interval: WW.WAIT
        onTriggered: web.buscar()
    }

    // El aviso de favoritos llenos se va solo.
    Timer {
        id: sinLugar
        interval: 6000
        onTriggered: web.lleno = false
    }

    Timer {
        id: esperaMonitor
        interval: 1500
        onTriggered: {
            web._sinMonitor = true;
            web._alVerse();
        }
    }

    // Un resultado, como `.wr`: 16:9, la resolución abajo a la izquierda, la marca de la fuente
    // arriba a la derecha, la tilde si ya está en la carpeta y el aro mientras baja.
    component Resultado: Item {
        id: tile

        required property string key
        required property int index
        // Mientras se rehace la lista puede quedar una clave que ya no está.
        readonly property var item: web._porClave[key] || { source: "", id: "", thumb: "", w: 0, h: 0 }
        readonly property var dl: Core.webDl[WW.key(item)] || null
        readonly property string path: WW.downloaded(Core.wallpapers.files, item) || (dl && dl.state === "listo" ? dl.path : "")
        readonly property bool busy: dl !== null && dl.state === "bajando"
        readonly property string falla: dl !== null && dl.state === "error" ? dl.msg : ""
        readonly property real progress: dl ? dl.progress : 0
        readonly property bool chosen: path !== "" && web.actual === path
        readonly property bool focused: web.cursor === index
        readonly property bool fav: WW.isFav(web.favs, item)

        // Si no está en la lista de fondos se pide: el núcleo contesta enseguida si ya está.
        function tocar() {
            web.elegir(item, WW.inFolder(Core.wallpapers.files, item), mapToItem(null, width / 2, height / 2));
        }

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

        // El marcado con el teclado: un borde de `on` por fuera.
        Rectangle {
            anchors.fill: parent
            anchors.margins: -3
            visible: tile.focused && !tile.chosen
            radius: radio.value + 3
            color: "transparent"
            border.width: 3
            border.color: Theme.on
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
                objectName: "medida"
                anchors.left: parent.left
                anchors.bottom: parent.bottom
                anchors.margins: .35 * web.em
                text: WW.size(tile.item)
            }

            // `.ok`: abajo a la derecha (arriba a la izquierda va el corazón).
            Rectangle {
                objectName: "tilde"
                visible: tile.path !== ""
                x: parent.width - width - .35 * web.em
                y: parent.height - height - .35 * web.em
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

            // No se pudo bajar: lo dice el resultado mismo. Tocarlo lo vuelve a pedir.
            Rectangle {
                objectName: "fallo-bajada"
                anchors.fill: parent
                visible: tile.dl !== null && tile.dl.state === "error"
                color: "#bb000000"

                Column {
                    anchors.centerIn: parent
                    width: parent.width - 1.2 * web.em
                    spacing: .15 * web.em

                    W.Label {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: I18n.t("No se pudo bajar el fondo")
                        color: "white"
                        size: .85
                        weight: 700
                        wrapMode: Text.Wrap
                    }

                    W.Label {
                        objectName: "fallo-bajada-texto"
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        textFormat: Text.PlainText
                        text: I18n.msg(tile.falla)
                        color: "#ddffffff"
                        size: .75
                        wrapMode: Text.Wrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                    }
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
            onClicked: tile.tocar()
        }

        // `.hrt`: arriba a la izquierda, encima de todo. Marcado, relleno y del color terciario.
        Rectangle {
            id: corazon
            objectName: "corazon"

            readonly property bool on: tile.fav

            x: .3 * web.em
            y: .3 * web.em
            width: 2.1 * web.em
            height: width
            radius: width / 2
            color: on ? Theme.ter : "#bb000000"
            Accessible.role: Accessible.Button
            Accessible.name: on ? I18n.t("Quitar de favoritos") : I18n.t("Guardar en favoritos, sin bajarlo")

            Behavior on color {
                ColorAnimation { duration: Motion.still ? 0 : 200 }
            }

            // Al marcarlo, un salto.
            NumberAnimation on scale {
                id: salto
                running: false
                from: 1.3
                to: 1
                duration: 300
                easing.type: Easing.OutBack
            }

            Loader {
                id: iconoCorazon

                readonly property bool lleno: corazon.on

                // Marcado, relleno; si no, solo el borde.
                function rellenar() {
                    if (item)
                        item.font.variableAxes = { "FILL": lleno ? 1 : 0, "wght": 600 };
                }

                anchors.centerIn: parent
                active: web.iconos
                source: "../bar/Icon.qml"
                onLlenoChanged: rellenar()
                onLoaded: {
                    item.text = "favorite";
                    item.color = Qt.binding(() => corazon.on ? Theme.onter : "white");
                    item.size = Qt.binding(() => 1.2 * web.em);
                    rellenar();
                }
            }

            W.Label {
                anchors.centerIn: parent
                visible: !web.iconos
                text: corazon.on ? "♥" : "♡"
                color: corazon.on ? Theme.onter : "white"
                weight: 700
            }

            MouseArea {
                // Un poco más grande que el círculo, como `.hrt::after`.
                anchors.fill: parent
                anchors.margins: -.35 * web.em
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    const marca = !corazon.on;
                    web.marcar(tile.item);
                    if (marca && !Motion.still)
                        salto.restart();
                }
            }
        }

        W.Ease {
            id: radio
            kind: "sp"
            goal: (tile.chosen ? 2 : 1) * web.rk * web.em
        }
    }

    // `.rz` de un resultado.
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
                    id: campo
                    objectName: "buscar-fondos"
                    width: parent.width
                    h: 2.9
                    pad: 1
                    textSize: 1
                    icon: web.iconos ? "search" : ""
                    placeholder: I18n.t("montañas, ciudad de noche…")
                    text: Settings.webQuery
                    onTextChanged: {
                        if (text === Settings.webQuery)
                            return;
                        Settings.webQuery = text;
                        // En Favoritos filtra enseguida, sin buscar.
                        if (!web.favoritos)
                            espera.restart();
                    }
                    // Sin cambiar lo escrito y con uno marcado, Enter lo toca; si no, busca.
                    onAccepted: {
                        if (web.favoritos) {
                            if (web.cursor >= 0)
                                web.tocarCursor();
                        } else if (web.cursor >= 0 && Settings.webDone === web._pedido())
                            web.tocarCursor();
                        else
                            web.buscar();
                    }

                    // `[data-wclr]`
                    Rectangle {
                        objectName: "borrar-busqueda"
                        visible: campo.text !== ""
                        anchors.verticalCenter: parent.verticalCenter
                        width: 2.4 * web.em
                        height: width
                        radius: width / 2
                        color: borrarArea.containsMouse ? Theme.s3 : "transparent"
                        Accessible.name: I18n.t("Borrar la búsqueda")

                        Loader {
                            anchors.centerIn: parent
                            active: web.iconos
                            source: "../bar/Icon.qml"
                            onLoaded: {
                                item.text = "close";
                                item.color = Qt.binding(() => Theme.dim);
                                item.size = Qt.binding(() => 1.3 * web.em);
                            }
                        }

                        W.Label {
                            anchors.centerIn: parent
                            visible: !web.iconos
                            text: "×"
                            dim: true
                            size: 1.3
                        }

                        MouseArea {
                            id: borrarArea
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: web.borrar()
                        }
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
                onPicked: v => Settings.webRes = v
            }

            // `.fch.fvc`: solo los marcados con el corazón, con cuántos hay.
            Item {
                id: chipFav
                objectName: "mc-fav"

                readonly property bool on: web.favoritos
                readonly property int count: web.favs.length
                readonly property color fg: on ? Theme.onpric : Theme.on

                Accessible.role: Accessible.Button
                Accessible.name: I18n.t("Mostrar solo los que marcaste con el corazón")
                width: filaFav.implicitWidth + (on ? 1.75 : 2) * web.em
                height: 2.75 * web.em

                Rectangle {
                    anchors.fill: parent
                    radius: .9 * web.rk * web.em
                    color: chipFav.on ? Theme.pric : areaFav.containsMouse ? Theme.s2 : "transparent"
                    border.width: chipFav.on ? 0 : 1.5
                    border.color: Theme.s3

                    Behavior on color {
                        ColorAnimation { duration: Motion.still ? 0 : 200 }
                    }
                }

                Row {
                    id: filaFav
                    x: (chipFav.on ? .75 : 1) * web.em
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: .5 * web.em

                    Loader {
                        readonly property bool lleno: chipFav.on

                        function rellenar() {
                            if (item)
                                item.font.variableAxes = { "FILL": lleno ? 1 : 0 };
                        }

                        active: web.iconos
                        visible: active
                        anchors.verticalCenter: parent.verticalCenter
                        source: "../bar/Icon.qml"
                        onLlenoChanged: rellenar()
                        onLoaded: {
                            item.text = "favorite";
                            item.color = Qt.binding(() => chipFav.fg);
                            item.size = Qt.binding(() => 1.15 * web.em);
                            rellenar();
                        }
                    }

                    W.Label {
                        anchors.verticalCenter: parent.verticalCenter
                        text: I18n.t("Favoritos")
                        color: chipFav.fg
                        size: .92
                        weight: 650
                    }

                    // `.mk`
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: chipFav.count > 0
                        width: cuenta.implicitWidth + .8 * web.em
                        height: cuenta.implicitHeight + .1 * web.em
                        radius: .5 * web.em
                        color: chipFav.on ? Theme.onpric : Theme.s3

                        W.Label {
                            id: cuenta
                            objectName: "cuenta-favoritos"
                            anchors.centerIn: parent
                            text: chipFav.count
                            color: chipFav.on ? Theme.pric : Theme.on
                            size: .8
                            weight: 750
                            tabular: true
                        }
                    }
                }

                MouseArea {
                    id: areaFav
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: web.verFavoritos(!web.favoritos)
                }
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
            objectName: "nota"
            width: parent.width - (web.iconos ? 1.6 * web.em : 0)
            text: I18n.t("Fondos de Wallhaven, solo aptos para todo público. Se guardan en tu carpeta de fondos.")
            dim: true
            size: .86
            wrapMode: Text.Wrap
        }
    }

    // Los resultados. Con `alto`, en un lugar fijo que se desplaza adentro; si no, crece y no se
    // desplaza (la rueda sigue de largo a lo que la contiene).
    Flickable {
        id: lista
        objectName: "lista-web"
        width: web.width
        height: web.alto > 0 ? web.alto : contentHeight
        contentWidth: width
        contentHeight: resultadosGrupo.height
        interactive: web.alto > 0
        clip: web.alto > 0
        boundsBehavior: Flickable.StopAtBounds

        W.Group {
            id: resultadosGrupo
            width: web.width

            W.SetRow {
                objectName: "encabezado"
                textFormat: Text.PlainText
                label: web.favoritos ? (web.query.trim() !== "" ? I18n.t("Favoritos con «{0}»", web.query.trim()) : I18n.t("Tus favoritos"))
                    : web.buscada !== "" ? I18n.t("Resultados para «{0}»", web.buscada) : I18n.t("Populares")
                desc: web.favoritos ? (web.favs.length === 0 ? ""
                        : web.favs.length === 1 ? I18n.t("{0} de {1} guardado, de cualquier búsqueda", web.list.length, 1)
                        : I18n.t("{0} de {1} guardados, de cualquier búsqueda", web.list.length, web.favs.length))
                    : web.status.loading ? I18n.t("Buscando…")
                    : web.list.length === 0 ? ""
                    : web.list.length === 1 ? I18n.t("1 fondo de {0} o más", WW.label(web.res))
                    : I18n.t("{0} fondos de {1} o más", web.list.length, WW.label(web.res))
            }

            Repeater {
                model: WW.SOURCES

                W.SetRow {
                    id: falla

                    required property var modelData
                    // La página siguiente que falla se avisa al final.
                    readonly property var error: web.fallaMas.indexOf(modelData[0]) < 0 && web.status.errors.find(e => e[0] === modelData[0]) || null

                    objectName: "error-" + modelData[0]
                    textFormat: Text.PlainText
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
                objectName: "favoritos-llenos"
                visible: web.lleno
                icon: web.iconos ? "heart_broken" : ""
                label: I18n.t("Ya tenés {0} favoritos", WW.FAV_MAX)
                desc: I18n.t("Sacá alguno para guardar otro.")
            }

            W.SetRow {
                objectName: "error-bajada"
                textFormat: Text.PlainText
                // Con alto fijo (el selector) lo dice el resultado: así no queda escondido en la
                // lista ni la agranda.
                visible: web._falla !== "" && web.alto <= 0
                icon: web.iconos ? "cloud_off" : ""
                label: I18n.t("No se pudo bajar el fondo")
                desc: I18n.msg(web._falla)
            }

            W.SetRow {
                full: true
                visible: grilla.total > 0 || web.empty || web.vacioFav !== "" || web.fallaMas.length > 0 || web.parado && web.more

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
                            id: resultadosRep
                            model: modelo

                            Resultado {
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

                        // El núcleo ya filtra por resolución: no se sabe si en otra hay, así que no
                        // se dice nada de eso; solo se ofrece probar con la que sigue.
                        readonly property string title: web.lowerRes === "" ? I18n.t("No se encontró nada")
                            : I18n.t("No se encontró nada en {0}", WW.label(web.res))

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
                                item.text = "image_search";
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
                            objectName: "vacio-texto"
                            width: parent.width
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
                            onClicked: Settings.webRes = web.lowerRes
                        }
                    }

                    // `.wempty` de Favoritos.
                    Column {
                        id: vacioFav

                        readonly property string title: web.vacioFav === "ninguno" ? I18n.t("Todavía no marcaste ninguno")
                            : web.vacioFav === "texto" ? I18n.t("Ningún favorito coincide con «{0}»", web.query.trim())
                            : web.vacioFav === "res" ? I18n.t("Ninguno de tus favoritos es de {0}", WW.label(web.res)) : ""

                        objectName: "vacio-favoritos"
                        visible: web.vacioFav !== ""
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
                                item.text = Qt.binding(() => web.vacioFav === "texto" ? "heart_broken" : web.vacioFav === "res" ? "photo_size_select_large" : "favorite");
                                item.color = Qt.binding(() => Theme.pri);
                                item.size = Qt.binding(() => 2.2 * web.em);
                            }
                        }

                        W.Label {
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            textFormat: Text.PlainText
                            text: vacioFav.title
                            weight: 700
                            wrapMode: Text.Wrap
                        }

                        W.Label {
                            objectName: "vacio-favoritos-texto"
                            width: parent.width
                            visible: text !== ""
                            horizontalAlignment: Text.AlignHCenter
                            text: web.vacioFav === "ninguno" ? I18n.t("Tocá el corazón de un fondo para guardarlo acá sin bajarlo.")
                                : web.vacioFav === "texto" ? I18n.t("La búsqueda filtra por nombre dentro de tus favoritos.")
                                : web.vacioFav === "res" && web.favMasBaja ? I18n.t("Hay {0} en {1} o más.", web.favMasBaja[1], WW.label(web.favMasBaja[0])) : ""
                            dim: true
                            wrapMode: Text.Wrap
                        }

                        Item {
                            width: 1
                            height: .05 * web.em
                        }

                        W.Btn {
                            objectName: "ver-favoritos"
                            visible: web.vacioFav === "ninguno" || web.vacioFav === "res" && web.favMasBaja !== null
                            anchors.horizontalCenter: parent.horizontalCenter
                            kind: "t"
                            text: web.vacioFav === "ninguno" ? I18n.t("Ver todos") : web.favMasBaja ? I18n.t("Ver en {0}", WW.label(web.favMasBaja[0])) : ""
                            onClicked: {
                                if (web.vacioFav === "ninguno")
                                    web.verFavoritos(false);
                                else
                                    Settings.webRes = web.favMasBaja[0];
                            }
                        }
                    }

                    W.Btn {
                        objectName: "seguir-buscando"
                        visible: web.parado && web.more
                        anchors.horizontalCenter: parent.horizontalCenter
                        icon: web.iconos ? "search" : ""
                        text: I18n.t("Seguir buscando")
                        onClicked: web.seguir()
                    }

                    // La página siguiente no llegó: se pide de nuevo, con lo de antes a la vista.
                    Row {
                        objectName: "fallo-mas"
                        visible: web.fallaMas.length > 0
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: .7 * web.em

                        W.Label {
                            anchors.verticalCenter: parent.verticalCenter
                            text: I18n.t("No se pudieron cargar más")
                            dim: true
                            size: .9
                        }

                        W.Btn {
                            objectName: "reintentar-mas"
                            icon: web.iconos ? "refresh" : ""
                            text: I18n.t("Reintentar")
                            onClicked: {
                                for (const s of web.fallaMas)
                                    web.reintentar(s);
                            }
                        }
                    }
                }
            }
        }
    }
}
