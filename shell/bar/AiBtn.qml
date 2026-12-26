import QtQuick
import "../core"

// El asistente: un ✦ en pri que abre el chat en la isla (también con Super + A), como `#p-ai` del
// prototipo. Se esconde con el asistente apagado en Ajustes → Inteligencia artificial.
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    shown: Config.c.ia.funciones.asistente === 1
    full: natural([Ia.iconos ? icono.width : estrella.implicitWidth])

    LazyIcon {
        id: icono
        objectName: "icono"
        text: Ia.iconos ? "auto_awesome" : ""
        onLoaded: item.color = Qt.binding(() => isla.th.pri)
    }

    // Sin Material Symbols (Qt < 6.7), la estrella como texto.
    Text {
        id: estrella
        anchors.verticalCenter: parent.verticalCenter
        visible: !Ia.iconos
        text: "✦"
        color: isla.th.pri
        font: isla.font(700, 1.1)
    }
}
