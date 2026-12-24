import QtQuick
import Quickshell
import "../core"
import "../core/config.js" as C
import "bar.js" as B
import "islands.js" as I

// Título de la ventana activa ("Ajustes" con esa ventana abierta acá), en el estilo elegido:
// Texto, Con ícono o Píldora (el ícono y el título en una píldora). Se achica hasta lo que
// entre y se recorta con "…".
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    // Estilo; las vistas previas de Ajustes → Módulos lo fijan.
    property string look: Config.c.titulo
    // Datos de muestra {title, icon}: con ellos no se lee la ventana activa.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.titulo, look)
    readonly property bool pildora: style === "pildora"
    readonly property bool conIcono: style !== "texto"
    readonly property bool ajustes: Settings.shown && Settings.screen === isla.output
    readonly property string titulo: sample !== null ? sample.title : ajustes ? I18n.t("Ajustes") : Core.windowTitle || I18n.t("Escritorio vacío")
    // La app de la ventana activa (su .desktop), o null. Se vuelve a buscar si cambian las apps.
    // En Texto el ícono no se dibuja: no se busca.
    readonly property var entrada: {
        if (sample !== null || !conIcono || Core.windowApp === "")
            return null;
        DesktopEntries.applications.values;
        return DesktopEntries.heuristicLookup(Core.windowApp);
    }
    // El ícono, un Material Symbol: el de Ajustes, el del escritorio vacío o el que corresponde
    // a las categorías de la app.
    readonly property string icono: sample !== null ? sample.icon : ajustes ? "tune" : Core.windowTitle ? I.appSymbol(entrada ? entrada.categories : null) : "desktop_windows"
    // Tamaño del ícono y separación hasta el texto.
    readonly property real _icono: (pildora ? .95 : 1.1) * em
    readonly property real _sep: pildora ? .35 * em : .45 * em

    button: false
    pad: pildora ? .3 * em : .85 * em
    // El ancho natural del texto ya cuenta el ícono y los márgenes de la píldora.
    full: Math.min(16 * em, 2 * pad + texto.implicitWidth)
    min: 2 * pad + texto.leftPadding + texto.rightPadding

    // El texto lleva adentro el ícono y, en Píldora, el fondo: así el título sigue siendo lo
    // primero de la isla.
    Text {
        id: texto
        objectName: "texto"
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(0, isla.width - 2 * isla.pad)
        leftPadding: (isla.pildora ? .65 * isla.em : 0) + (isla.conIcono ? isla._icono + isla._sep : 0)
        rightPadding: isla.pildora ? .85 * isla.em : 0
        text: isla.titulo
        elide: Text.ElideRight
        color: isla.pildora ? isla.th.on : isla.th.dim
        font: isla.font(500)

        Rectangle {
            objectName: "pildora"
            z: -1
            width: parent.width
            height: isla.height - .6 * isla.em
            anchors.verticalCenter: parent.verticalCenter
            visible: isla.pildora
            radius: height / 2 * Math.min(1, Config.c.redondez / 100)
            color: isla.th.s3
        }

        Item {
            x: isla.pildora ? .65 * isla.em : 0
            anchors.verticalCenter: parent.verticalCenter
            visible: isla.conIcono
            width: isla._icono
            height: width

            LazyIcon {
                objectName: "icono"
                x: (parent.width - width) / 2
                text: isla.conIcono ? isla.icono : ""
                onLoaded: {
                    item.size = Qt.binding(() => isla._icono);
                    item.color = Qt.binding(() => isla.pildora ? isla.th.on : isla.th.pri);
                }
            }
        }
    }
}
