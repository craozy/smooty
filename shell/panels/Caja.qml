import QtQuick
import "../core"

// Una caja de texto monoespaciado, como `.iacmd` y `.pkpb`. Con `alto` (em) se desplaza.
Rectangle {
    id: caja

    property real alto: 0
    default property alias contenido: dentro.data
    readonly property real lleno: dentro.childrenRect.height + 1.6 * Config.em

    height: alto > 0 ? Math.min(alto * Config.em, lleno) : lleno
    radius: Config.em * Config.c.redondez / 100
    color: Theme.of(caja).surface
    clip: true

    Flickable {
        x: .9 * Config.em
        y: .8 * Config.em
        width: parent.width - 1.8 * Config.em
        height: parent.height - 1.6 * Config.em
        contentWidth: Math.max(width, dentro.childrenRect.width)
        contentHeight: dentro.childrenRect.height
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height || contentWidth > width

        Item {
            id: dentro
        }
    }
}
