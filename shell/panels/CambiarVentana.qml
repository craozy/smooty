import QtQuick
import Quickshell
import Quickshell.Widgets
import "../core"
import "../widgets"
import "../wallpapers"
import "../bar/islands.js" as I
import "../core/core.js" as K
import "../wallpapers/espacios.js" as E
import "../settings/keys.js" as KS
import "../core/juego.js" as J
import "alttab.js" as A

// Alt + Tab, como `atP` del prototipo: las ventanas en Vista previa (la miniatura en vivo sobre
// el fondo de su escritorio), Íconos o Lista, con el número del escritorio en las de otros. Lo que
// está elegido y lo que hace cada tecla lo lleva AltTab.
Item {
    id: view

    // Lo pone PanelHost: {name, transient, close}.
    property var panel: null

    readonly property var th: Theme.of(view)
    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    readonly property string style: Config.c.altab
    readonly property var list: AltTab.list
    // El ancho que pide al panel, en rem.
    readonly property real ancho: A.width(style, list.length)
    // La imagen en vivo de cada ventana (Captura.qml). Si Quickshell no trae ScreencopyView, va el
    // ícono de la app; cualquier otro error del archivo se avisa.
    readonly property Component captura: {
        const c = Qt.createComponent("Captura.qml");
        if (c.status === Component.Error && !/ScreencopyView/.test(c.errorString()))
            console.warn("Captura.qml:", c.errorString());
        return c.status === Component.Ready ? c : null;
    }
    // Los modificadores de la fila `alttab` de Ajustes → Atajos (Alt, de fábrica): mientras siguen
    // apretados no se va; soltar uno, sí.
    readonly property var mods: A.mods(J.atajo(Core.binds, Config.c.atajos, "alttab", "Alt + Tab"))
    // Icon.qml pide Qt ≥ 6.7: sin él van solo las imágenes de las apps.
    readonly property bool iconos: Ia.iconos

    // Dónde estaba el puntero la última vez, o null.
    property var _raton: null

    // Tuvo el foco: si lo pierde (otra superficie se quedó con el teclado), se cierra y lo suelta.
    property bool _tuvo: false

    implicitHeight: columna.implicitHeight
    focus: true

    // El ícono de la app de `w`: su imagen (o "") y un Material Symbol por sus categorías.
    function iconOf(w) {
        DesktopEntries.applications.values;
        const e = w.app ? DesktopEntries.heuristicLookup(w.app) : null;
        return { src: e && e.icon ? Quickshell.iconPath(e.icon, true) : "", sym: I.appSymbol(e ? e.categories : null) };
    }

    // El fondo del escritorio de `w`, quieto, como URL.
    function fondoOf(w) {
        if (!Config.leido)
            return "";
        const actual = K.wallpaperPath(Config.c, Core.fondosDir, Config.home);
        const p = Wallpapers.still(E.wallOf(Config.c, typeof w.num === "number" ? w.num : 0, actual, K.FONDOS, Core.fondosDir, Config.home));
        return p ? "file://" + p.split("/").map(encodeURIComponent).join("/") : "";
    }

    // Si el puntero llegó a `p` (en este Item) desde otro lado: lo primero que llega es dónde estaba.
    function movido(p) {
        const antes = _raton;
        _raton = { x: p.x, y: p.y };
        if (antes)
            AltTab.touch();
        return !!antes && (Math.abs(antes.x - p.x) > .5 || Math.abs(antes.y - p.y) > .5);
    }

    // Uno que ya se va (el fantasma de un panel que se volvió a abrir enseguida) está apagado: ese
    // no cierra el nuevo.
    function _perdio() {
        if (!view.activeFocus && view.enabled && AltTab.open)
            AltTab.cancel();
    }

    // Las ventanas de la lista, por clave: el modelo las sigue sin volver a crearlas (ni sus
    // miniaturas) cuando el núcleo manda otra lista.
    readonly property var claves: AltTab.todo.claves

    function _sincronizar() {
        const antes = [];
        for (let i = 0; i < modelo.count; i++)
            antes.push(modelo.get(i).k);
        for (const op of A.sync(antes, claves)) {
            if (op[0] === "remove")
                modelo.remove(op[1]);
            else if (op[0] === "move")
                modelo.move(op[1], op[2], 1);
            else
                modelo.insert(op[1], { k: op[2] });
        }
        Qt.callLater(_mostrar);
    }

    // Desliza hasta que la elegida se vea entera.
    function _mostrar() {
        const fila = Math.floor(AltTab.sel / grilla.cols);
        const arriba = fila * (grilla.itemH + grilla.gap), abajo = arriba + grilla.itemH;
        if (arriba < desliza.contentY)
            desliza.contentY = arriba;
        else if (abajo > desliza.contentY + desliza.height)
            desliza.contentY = abajo - desliza.height;
    }

    onClavesChanged: _sincronizar()
    Component.onCompleted: {
        _sincronizar();
        _mostrar();
        forceActiveFocus();
    }

    Connections {
        target: AltTab

        function onSelChanged() {
            view._mostrar();
        }
    }

    ListModel {
        id: modelo
    }
    onActiveFocusChanged: {
        if (activeFocus)
            _tuvo = true;
        else if (_tuvo)
            Qt.callLater(_perdio);
    }

    Keys.onPressed: event => {
        // Abierto con Alt + Tab, una tecla sin Alt (o los modificadores de la fila) quiere decir
        // que Alt ya se soltó (antes de que la shell tomara el teclado): es soltar Alt, y la tecla
        // no hace lo suyo. Esc sí cancela.
        if (AltTab.kb && !A.held(view.mods, event.modifiers) && !KS.isModifier(event.key)) {
            event.accepted = true;
            if (event.key === Qt.Key_Escape)
                AltTab.cancel();
            else
                AltTab.go(AltTab.sel);
            return;
        }
        AltTab.touch();
        const k = event.key, atras = (event.modifiers & Qt.ShiftModifier) !== 0;
        if (k === Qt.Key_Tab)
            AltTab.step(atras ? -1 : 1);
        else if (k === Qt.Key_Backtab || k === Qt.Key_Left || k === Qt.Key_Up)
            AltTab.step(-1);
        else if (k === Qt.Key_Right || k === Qt.Key_Down)
            AltTab.step(1);
        else if (k === Qt.Key_Return || k === Qt.Key_Enter || k === Qt.Key_Space)
            AltTab.go(AltTab.sel);
        else if (k === Qt.Key_Escape)
            AltTab.cancel();
        else if (k === Qt.Key_Delete || k === Qt.Key_Q)
            AltTab.closeSelected();
        else
            return;
        event.accepted = true;
    }
    Keys.onReleased: event => {
        AltTab.touch();
        if (A.isRelease(view.mods, event.key)) {
            event.accepted = true;
            AltTab.released();
        }
    }

    // Debajo de todo: el puntero que se mueve entre las ventanas también cuenta (ver `movido`).
    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.NoButton
        onPositionChanged: mouse => view.movido(mapToItem(view, mouse.x, mouse.y))
    }

    Column {
        id: columna
        width: view.width
        spacing: .9 * view.em

        Empty {
            objectName: "vacio"
            width: view.width
            visible: view.list.length === 0
            text: I18n.t("No hay ventanas abiertas.")
        }

        // Las ventanas: en Vista previa e Íconos, en filas centradas; en Lista, una debajo de otra.
        // Con muchas, se desliza (hasta la elegida, ver `_mostrar`).
        Flickable {
            id: desliza
            objectName: "desliza"
            width: view.width
            height: Math.min(grilla.height, grilla.maxRows * (grilla.itemH + grilla.gap) - grilla.gap)
            contentWidth: width
            contentHeight: grilla.height
            visible: view.list.length > 0
            clip: true
            interactive: contentHeight > height
            boundsBehavior: Flickable.StopAtBounds

            Item {
                id: grilla
                objectName: "ventanas"

                readonly property bool lista: view.style === "lista"
                readonly property real gap: (lista ? .15 : .5) * view.em
                readonly property real itemW: lista ? width : (view.style === "iconos" ? 5.6 : 12) * view.em
                readonly property real itemH: (lista ? 3.5 : view.style === "iconos" ? 5.5 : 9.7) * view.em
                readonly property int cols: lista ? 1 : Math.max(1, Math.floor((width + gap) / (itemW + gap)))
                readonly property int rows: Math.ceil(view.list.length / cols)
                // Las filas que se ven sin deslizar.
                readonly property int maxRows: lista ? 8 : 3

                width: view.width
                height: Math.max(0, rows * (itemH + gap) - gap)

                Repeater {
                    model: modelo

                    Ficha {
                        required property string k

                        // Su lugar en la lista de ahora, la ventana y su Toplevel, de una vez.
                        readonly property var info: {
                            const t = AltTab.todo, i = t.claves.indexOf(k);
                            return { pos: i, w: t.list[i] || {}, top: t.tops[i] || null };
                        }
                        readonly property int pos: info.pos
                        readonly property int fila: Math.floor(pos / grilla.cols)
                        readonly property int enFila: Math.min(grilla.cols, view.list.length - fila * grilla.cols)

                        objectName: "ventana-" + k
                        w: info.w
                        n: pos
                        toplevel: info.top
                        selected: pos === AltTab.sel
                        // Solo las que se ven tienen la imagen en vivo.
                        enVista: y + height > desliza.contentY && y < desliza.contentY + desliza.height
                        x: (grilla.width - enFila * grilla.itemW - (enFila - 1) * grilla.gap) / 2 + (pos % grilla.cols) * (grilla.itemW + grilla.gap)
                        y: fila * (grilla.itemH + grilla.gap)
                        width: grilla.itemW
                        height: grilla.itemH
                    }
                }
            }
        }

        // En Íconos, el nombre de la elegida, como `atcap`.
        Row {
            id: nombre

            readonly property var w: view.list[AltTab.sel] || null

            objectName: "nombre"
            anchors.horizontalCenter: parent.horizontalCenter
            visible: view.style === "iconos" && w !== null
            spacing: .3 * view.em

            Label {
                width: Math.min(implicitWidth, view.width - (donde.visible ? donde.implicitWidth + nombre.spacing : 0))
                text: nombre.w ? A.name(nombre.w) : ""
                elide: Text.ElideRight
                weight: 650
            }

            Label {
                id: donde
                visible: !!nombre.w && !nombre.w.here
                text: nombre.w ? "· " + I18n.t(...A.where(nombre.w)) : ""
                dim: true
                weight: 650
            }
        }

        Teclas {
            objectName: "pie"
            width: view.width
            tokens: A.hint(AltTab.kb, view.mods)
        }
    }

    // Una ventana, como `.ati`.
    component Ficha: Item {
        id: ficha

        property var w: ({})
        property int n: 0
        property var toplevel: null
        property bool selected: false
        property bool enVista: true

        readonly property var icono: view.iconOf(w)
        readonly property color fg: selected ? view.th.onpric : view.th.on
        readonly property bool vista: view.style === "vista"
        readonly property bool lista: view.style === "lista"

        Rectangle {
            objectName: "fondo"
            anchors.fill: parent
            radius: (ficha.selected ? .8 : 1.3) * view.em * view.rk
            // Sin fondo, s1 transparente: así el color aparece sin pasar por negro.
            color: ficha.selected ? view.th.pric : Qt.rgba(view.th.s1.r, view.th.s1.g, view.th.s1.b, raton.containsMouse ? 1 : 0)

            Behavior on color {
                ColorAnimation { duration: Motion.still ? 0 : 150 }
            }
        }

        // Vista previa: la miniatura y, debajo, el ícono y el nombre.
        Item {
            id: caja
            objectName: "miniatura"
            visible: ficha.vista
            x: .5 * view.em
            y: .5 * view.em
            width: 11 * view.em
            height: 6.9 * view.em

            // El aro: 1,5 px de s3, o 3 px del primario en la elegida.
            Rectangle {
                readonly property real m: ficha.selected ? 3 : 1.5

                anchors.fill: parent
                anchors.margins: -m
                radius: recorte.radius + m
                color: ficha.selected ? view.th.pri : view.th.s3
            }

            ClippingRectangle {
                id: recorte
                anchors.fill: parent
                radius: (ficha.selected ? .6 : .9) * view.em * view.rk
                color: view.th.s1

                Image {
                    anchors.fill: parent
                    source: ficha.vista ? view.fondoOf(ficha.w) : ""
                    fillMode: Image.PreserveAspectCrop
                    sourceSize.width: 400
                    asynchronous: true
                }

                // La ventana en vivo, achicada como en `atThumb`.
                Loader {
                    id: vivo
                    objectName: "vivo"

                    readonly property bool listo: !!item && item.hasContent && item.sourceSize.width > 0
                    readonly property real k: listo ? Math.min(caja.width / item.sourceSize.width, caja.height / item.sourceSize.height) * .9 : 0

                    anchors.centerIn: parent
                    width: listo ? item.sourceSize.width * k : caja.width
                    height: listo ? item.sourceSize.height * k : caja.height
                    active: ficha.vista && ficha.enVista && view.captura !== null && ficha.toplevel !== null
                    sourceComponent: view.captura
                    visible: listo
                    onLoaded: item.captureSource = Qt.binding(() => ficha.toplevel)
                }

                // Sin captura, el ícono grande de la app.
                Rectangle {
                    objectName: "icono-grande"
                    anchors.centerIn: parent
                    width: 4 * view.em
                    height: width
                    radius: 1.2 * view.em * view.rk
                    color: view.th.s2
                    visible: !vivo.listo

                    Icono {
                        anchors.centerIn: parent
                        info: ficha.icono
                        size: 2.6 * view.em
                        color: view.th.pri
                    }
                }
            }
        }

        Row {
            visible: ficha.vista
            anchors.horizontalCenter: parent.horizontalCenter
            y: caja.y + caja.height + .45 * view.em
            spacing: .4 * view.em

            Icono {
                anchors.verticalCenter: parent.verticalCenter
                info: ficha.icono
                size: 1.1 * view.em
                color: ficha.selected ? ficha.fg : view.th.pri
            }

            Label {
                objectName: "titulo"
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, 11 * view.em - 1.5 * view.em)
                text: A.name(ficha.w)
                elide: Text.ElideRight
                size: .9
                weight: 650
                color: ficha.fg
            }
        }

        // Íconos: el ícono grande, sobre una forma en la elegida.
        Item {
            visible: view.style === "iconos"
            anchors.horizontalCenter: parent.horizontalCenter
            y: .55 * view.em
            width: 4.4 * view.em
            height: width

            Rectangle {
                anchors.fill: parent
                radius: 1.3 * view.em * view.rk
                color: view.th.s2
                visible: !ficha.selected
            }

            Blob {
                objectName: "forma"
                anchors.fill: parent
                anchors.margins: -.2 * view.em
                visible: ficha.selected
                n: ficha.n % 7
                color: view.th.pri
            }

            Icono {
                anchors.centerIn: parent
                info: ficha.icono
                size: 2.1 * view.em
                color: ficha.selected ? view.th.onpri : view.th.pri
            }
        }

        // Lista: el círculo con el ícono, el nombre y en qué escritorio está.
        Row {
            visible: ficha.lista
            x: .6 * view.em
            anchors.verticalCenter: parent.verticalCenter
            spacing: .8 * view.em

            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: 2.6 * view.em
                height: width
                radius: width / 2
                color: ficha.selected ? view.th.pri : view.th.pric

                Icono {
                    anchors.centerIn: parent
                    info: ficha.icono
                    size: 1.35 * view.em
                    color: ficha.selected ? view.th.onpri : view.th.onpric
                }
            }

            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: ficha.width - 2.6 * view.em - 2.6 * view.em - (marca.visible ? marca.width : 0)

                Label {
                    width: parent.width
                    text: A.name(ficha.w)
                    elide: Text.ElideRight
                    weight: 650
                    color: ficha.fg
                }

                Label {
                    objectName: "donde"
                    width: parent.width
                    text: I18n.t(...A.where(ficha.w))
                    size: .86
                    color: ficha.selected ? Qt.alpha(ficha.fg, .8) : view.th.dim
                    elide: Text.ElideRight
                }
            }
        }

        // El número del escritorio de las de otros, como `.atb` (las de fuera de los espacios, sin).
        Rectangle {
            id: marca
            objectName: "numero"
            visible: !ficha.w.here && ficha.w.num !== ""
            x: ficha.lista ? ficha.width - width - .6 * view.em : ficha.width - width - (view.style === "iconos" ? .35 : .9) * view.em
            y: ficha.lista ? (ficha.height - height) / 2 : (view.style === "iconos" ? .3 : .9) * view.em
            width: Math.max(1.45 * view.em, numero.implicitWidth + .7 * view.em)
            height: 1.45 * view.em
            radius: height / 2
            color: view.th.ter
            border.width: ficha.lista ? 0 : 2
            border.color: view.th.surface

            Label {
                id: numero
                anchors.centerIn: parent
                text: String(ficha.w.num)
                size: .78
                weight: 800
                color: view.th.onter
            }
        }

        MouseArea {
            id: raton
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.LeftButton | Qt.MiddleButton
            cursorShape: Qt.PointingHandCursor
            // Solo si el puntero se movió de verdad: al abrir, la ventana que quedó debajo no se elige.
            onPositionChanged: mouse => {
                if (view.movido(mapToItem(view, mouse.x, mouse.y)) && AltTab.sel !== ficha.n)
                    AltTab.select(ficha.n);
            }
            onClicked: mouse => {
                if (mouse.button === Qt.MiddleButton) {
                    AltTab.select(ficha.n);
                    AltTab.closeSelected();
                } else {
                    AltTab.go(ficha.n);
                }
            }
        }
    }

    // El ícono de una app: su imagen o, sin ella, el Material Symbol (si Icon.qml carga).
    component Icono: Item {
        id: icono

        property var info: ({ src: "", sym: "" })
        property real size: view.em
        property color color: view.th.on

        width: size
        height: size

        Image {
            id: imagen
            anchors.fill: parent
            source: icono.info.src
            sourceSize: Qt.size(Math.ceil(2 * icono.size), Math.ceil(2 * icono.size))
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            visible: status === Image.Ready
        }

        Loader {
            anchors.centerIn: parent
            active: view.iconos && imagen.status !== Image.Ready
            source: "../bar/Icon.qml"
            onLoaded: {
                item.text = Qt.binding(() => icono.info.sym);
                item.size = Qt.binding(() => icono.size);
                item.color = Qt.binding(() => icono.color);
            }
        }
    }
}
