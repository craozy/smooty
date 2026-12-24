import QtQuick
import Quickshell.Widgets
import "../core"
import "../widgets"
import "settings.js" as S

// La ventana de Ajustes, como `#cfg` del prototipo: el costado con el buscador y la navegación,
// y la sección elegida. El tamaño y el lugar los pone SettingsHost. Es un FocusScope para saber
// si el foco del teclado está adentro.
FocusScope {
    id: win

    // Se ve: recién ahí se carga la sección.
    property bool active: false
    // La capa donde las secciones abren sus listas.
    readonly property Item overlay: capa
    readonly property real em: Config.em
    readonly property real radio: 1.9 * Config.c.redondez / 100 * em

    // La cabecera se arrastra: dónde quedaría la esquina, en coordenadas del padre.
    signal dragged(real x, real y)

    // La sombra pide QtQuick.Effects (Qt ≥ 6.5). Si no está, la ventana va sin sombra;
    // cualquier otro error de Shadow.qml se avisa.
    readonly property Component shadow: {
        const c = Qt.createComponent("../panels/Shadow.qml");
        if (c.status === Component.Error && !/QtQuick\.Effects/.test(c.errorString()))
            console.warn("Shadow.qml:", c.errorString());
        return c.status === Component.Ready ? c : null;
    }

    // Icon.qml pide Qt ≥ 6.7; con menos, la ventana va sin íconos (así los tests salen limpios).
    // Cualquier otro error del archivo se avisa.
    readonly property bool iconos: {
        const c = Qt.createComponent("../bar/Icon.qml");
        if (c.status === Component.Error && !/variableAxes/.test(c.errorString()))
            console.warn("Icon.qml:", c.errorString());
        return c.status === Component.Ready;
    }

    // Saca el foco del campo de la ventana que lo tenga: así entrega lo escrito (TextBox avisa al
    // perderlo). Si el foco está en otro lado, por ejemplo en un panel, no se toca.
    function _soltar() {
        if (win.activeFocus)
            sumidero.forceActiveFocus();
    }

    function subir() {
        cuerpo.contentY = 0;
    }

    function _cargar() {
        if (active)
            seccion.setSource(Qt.resolvedUrl(S.FILES[Settings.tab]), { win: win });
        else
            seccion.source = "";
    }

    // Baja hasta la parte pedida de la sección.
    function _saltar() {
        if (!active || Settings.jump === "" || !seccion.item)
            return;
        const parte = _buscar(seccion.item, Settings.jump);
        if (parte) {
            const y = parte.mapToItem(cuerpo.contentItem, 0, 0).y - seccion.y + .2 * em;
            cuerpo.contentY = Math.max(0, Math.min(y, cuerpo.contentHeight - cuerpo.height));
        }
        Settings.jump = "";
    }

    function _buscar(item, nombre) {
        // Las posiciones de una Column recién armada todavía no están puestas.
        if (typeof item.forceLayout === "function")
            item.forceLayout();
        // Con índice: en Qt 6.4 `children` no se puede recorrer con for-of.
        for (let i = 0; i < item.children.length; i++) {
            const c = item.children[i];
            if (c.objectName === nombre)
                return c;
            const dentro = _buscar(c, nombre);
            if (dentro)
                return dentro;
        }
        return null;
    }

    onActiveChanged: {
        subir();
        _cargar();
        if (active) {
            Qt.callLater(_saltar);
            Qt.callLater(nav.showCurrent);
        }
    }

    Connections {
        target: Settings

        function onTabChanged() {
            // Antes de cargar la otra: la sección que se va todavía está entera.
            win._soltar();
            Qt.callLater(nav.showCurrent);
            win.subir();
            win._cargar();
        }

        function onClosing() {
            win._soltar();
        }

        function onOpened() {
            Qt.callLater(nav.showCurrent);
        }

        function onJumpChanged() {
            Qt.callLater(win._saltar);
        }

        function onQueryChanged() {
            if (buscar.text !== Settings.query)
                buscar.text = Settings.query;
        }
    }

    // A donde va el foco cuando se suelta.
    Item {
        id: sumidero
    }

    // `0 1.6rem 4rem #0008` del prototipo.
    Loader {
        anchors.fill: parent
        sourceComponent: win.shadow
        onLoaded: {
            item.radius = Qt.binding(() => win.radio);
            item.offset = Qt.binding(() => 1.6 * win.em);
            item.blur = Qt.binding(() => 4 * win.em);
            item.color = "#88000000";
        }
    }

    // El borde de 2 px, por fuera como en el CSS.
    Rectangle {
        anchors.fill: parent
        anchors.margins: -2
        radius: win.radio > 0 ? win.radio + 2 : 0
        color: Theme.s3
    }

    ClippingRectangle {
        anchors.fill: parent
        radius: win.radio
        color: Theme.surface

        // La ventana se queda con los clics, el puntero y la rueda que sus controles no toman.
        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.AllButtons
            onPressed: sumidero.forceActiveFocus()
            onWheel: wheel => wheel.accepted = true
        }

        Rectangle {
            id: costado
            width: 16.5 * win.em
            height: parent.height
            color: Theme.s1

            Field {
                id: buscar
                objectName: "buscar"
                x: .75 * win.em
                y: win.em
                width: parent.width - 1.5 * win.em
                h: 2.9
                pad: 1
                textSize: 1
                icon: win.iconos ? "search" : ""
                placeholder: I18n.t("Buscar un ajuste")
                text: Settings.query
                onTextChanged: Settings.query = text
            }

            Nav {
                id: nav
                objectName: "nav"
                x: buscar.x
                y: buscar.y + buscar.height + .7 * win.em
                width: buscar.width
                height: parent.height - y - win.em
                iconos: win.iconos
                onPicked: win.subir()
            }
        }

        Item {
            x: costado.width
            width: parent.width - x
            height: parent.height

            Item {
                id: cabecera
                objectName: "cabecera"
                width: parent.width
                height: 4.55 * win.em

                // Debajo de los botones: arrastrar el resto mueve la ventana.
                MouseArea {
                    // Dónde se agarró, desde la esquina de la ventana.
                    property point agarre

                    anchors.fill: parent
                    enabled: !Settings.max
                    preventStealing: true
                    cursorShape: Settings.max ? Qt.ArrowCursor : pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                    onPressed: mouse => {
                        sumidero.forceActiveFocus();
                        const p = mapToItem(win.parent, mouse.x, mouse.y);
                        agarre = Qt.point(p.x - win.x, p.y - win.y);
                    }
                    onPositionChanged: mouse => {
                        const p = mapToItem(win.parent, mouse.x, mouse.y);
                        win.dragged(p.x - agarre.x, p.y - agarre.y);
                    }
                }

                Label {
                    objectName: "titulo"
                    x: 1.6 * win.em
                    y: win.em + (2.75 * win.em - height) / 2
                    width: botones.x - x - .4 * win.em
                    text: I18n.t(S.section(Settings.tab)[1])
                    size: 1.75
                    weight: 750
                    lineHeight: 1.1
                    elide: Text.ElideRight
                }

                Row {
                    id: botones
                    anchors.right: parent.right
                    anchors.rightMargin: win.em
                    y: win.em
                    spacing: .4 * win.em

                    Btn {
                        objectName: "maximizar"
                        square: true
                        icon: win.iconos ? "open_in_full" : ""
                        onClicked: Settings.max = !Settings.max
                    }

                    Btn {
                        objectName: "cerrar"
                        square: true
                        icon: win.iconos ? "close" : ""
                        onClicked: Settings.close()
                    }
                }
            }

            Flickable {
                id: cuerpo
                objectName: "cuerpo"
                y: cabecera.height
                width: parent.width
                height: parent.height - y - (keep.visible ? keep.height + 1.2 * win.em : 0)
                contentWidth: width
                contentHeight: seccion.height + 1.8 * win.em
                boundsBehavior: Flickable.StopAtBounds
                clip: true

                // El Flickable se queda con los clics del cuerpo: el fondo va adentro.
                MouseArea {
                    width: cuerpo.width
                    height: Math.max(cuerpo.height, cuerpo.contentHeight)
                    onPressed: sumidero.forceActiveFocus()
                }

                Loader {
                    id: seccion
                    objectName: "seccion"
                    x: 1.6 * win.em
                    y: .2 * win.em
                    width: cuerpo.width - 3.2 * win.em
                    onLoaded: {
                        // Los grupos de la sección van separados, como el `gap` de `#setb`.
                        if ("spacing" in item)
                            item.spacing = Qt.binding(() => 1.4 * win.em);
                        Qt.callLater(win._saltar);
                    }
                }
            }

            KeepBar {
                id: keep
                objectName: "keep"
                x: 1.2 * win.em
                y: parent.height - height - 1.2 * win.em
                width: parent.width - 2.4 * win.em
                height: implicitHeight
            }
        }

        Overlay {
            id: capa
            objectName: "capa"
            anchors.fill: parent
        }
    }
}
