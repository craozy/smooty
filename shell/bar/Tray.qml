import QtQuick
import Quickshell.Services.SystemTray
import "../core"
import "../core/config.js" as C
import "bar.js" as B

// Bandeja del sistema, en el estilo elegido: Íconos, Recuadros (cada ícono en un recuadro) o
// Plegada (una flecha que abre los íconos al pasar el puntero). Clic izquierdo: activa (o
// abre el menú, si es lo único que tiene); clic derecho: abre el menú. Los íconos de las apps
// van con el color de los demás de la barra (TrayIcon).
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    // Estilo; las vistas previas de Ajustes → Módulos lo fijan.
    property string look: Config.c.bandeja
    // Datos de muestra {items: [ícono de Material Symbols]}: con ellos no se lee la bandeja.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.bandeja, look)
    readonly property bool recuadros: style === "recuadros"
    readonly property bool plegada: style === "plegada"
    readonly property var items: sample !== null ? sample.items : SystemTray.items.values
    // Plegada: abierta con el puntero encima; la vista previa se abre y se cierra sola.
    readonly property bool open: plegada && (encima.hovered || _abierta)
    property bool _abierta: false

    button: false
    shown: items.length > 0
    pad: recuadros ? .3 * em : plegada ? .55 * em : .85 * em
    gap: plegada ? 0 : .5 * em
    // Lo que miden los íconos uno al lado del otro.
    readonly property real _lado: recuadros ? implicitHeight - .6 * em : 1.2 * em
    readonly property real _sep: recuadros ? .25 * em : .5 * em
    readonly property real _todos: items.length * _lado + Math.max(0, items.length - 1) * _sep
    // Lo que ocupan los íconos: en Plegada, lo abierto (6 em como mucho, y su margen).
    readonly property real _iconos: plegada ? Math.max(0, abrir.value) * (Math.min(6 * em, _todos) + .45 * em) : _todos
    full: natural([_iconos, plegada ? flecha.width : null])
    // Plegada se puede achicar hasta cerrada, y antes que las demás islas (`cede`, ver
    // `B.place` y `B.fit`, también desde el centro): abrirla nunca hace que la barra esconda otra
    // isla (ni a esta, que se cerraría y volvería a abrir).
    min: plegada ? natural([0, flecha.width]) : full
    readonly property bool cede: plegada

    Island.Ease {
        id: abrir
        kind: "sp"
        goal: isla.open ? 1 : 0
    }

    // Para saber si el puntero está encima de toda la isla, sin quitarles el clic a los íconos.
    Item {
        parent: isla
        anchors.fill: parent

        HoverHandler {
            id: encima
        }
    }

    // Los íconos; en Plegada se recortan hasta abrirse (6 em como mucho, y su margen).
    Item {
        id: caja
        objectName: "iconos"
        anchors.verticalCenter: parent.verticalCenter
        clip: isla.plegada
        // Si la barra le da menos lugar que lo abierto, se recorta hasta lo que entre.
        width: isla.plegada ? Math.max(0, Math.min(isla._iconos, isla.width - 2 * isla.pad - flecha.width)) : isla._todos
        height: isla._lado
        opacity: isla.plegada ? Math.min(1, Math.max(0, abrir.value)) : 1

        Row {
            id: fila
            spacing: isla._sep

            Repeater {
                model: isla.items

                Item {
                    id: icono

                    required property var modelData

                    objectName: "item"
                    width: isla._lado
                    height: width

                    Rectangle {
                        objectName: "recuadro"
                        anchors.fill: parent
                        visible: isla.recuadros
                        radius: .7 * isla.em * Config.c.redondez / 100
                        color: Qt.rgba(isla.th.on.r, isla.th.on.g, isla.th.on.b, .11)
                    }

                    // La vista previa muestra íconos de Material Symbols.
                    LazyIcon {
                        objectName: "simbolo"
                        x: (parent.width - width) / 2
                        text: isla.sample !== null ? icono.modelData : ""
                        onLoaded: item.size = Qt.binding(() => (isla.recuadros ? 1.05 : 1.2) * isla.em)
                    }

                    TrayIcon {
                        objectName: "propio"
                        anchors.centerIn: parent
                        visible: isla.sample === null
                        width: (isla.recuadros ? 1.05 : 1.2) * isla.em
                        height: width
                        source: isla.sample === null ? icono.modelData.icon : ""
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: isla.sample === null
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        cursorShape: Qt.PointingHandCursor
                        onClicked: mouse => {
                            const item = icono.modelData;
                            const accion = B.trayAction(mouse.button === Qt.RightButton, item.onlyMenu, item.hasMenu);
                            if (accion === "menu") {
                                const p = icono.mapToItem(null, 0, icono.height);
                                item.display(isla.window, p.x, p.y);
                            } else if (accion === "activar") {
                                item.activate();
                            }
                        }
                    }
                }
            }
        }
    }

    // Plegada: la flecha, que da media vuelta al abrirse.
    LazyIcon {
        id: flecha
        objectName: "flecha"
        visible: isla.plegada
        text: isla.plegada ? "chevron_left" : ""
        rotation: 180 * abrir.value
    }

    Timer {
        objectName: "abrirSola"
        interval: 2200
        repeat: true
        running: isla.sample !== null && isla.plegada && !Motion.still && isla.visible
        onTriggered: isla._abierta = !isla._abierta
        onRunningChanged: isla._abierta = false
    }
}
