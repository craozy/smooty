import QtQuick
import "../core"

// Una tarjeta, como `.card`: el contenido va en una columna. `pad` y `gap` van en em.
Rectangle {
    id: card

    readonly property var th: Theme.of(card)

    property real pad: 1
    property real gap: .5
    default property alias content: col.data

    readonly property real em: Config.em

    color: card.th.s1
    radius: 1.4 * em * Config.c.redondez / 100
    implicitWidth: col.implicitWidth + 2 * pad * em
    implicitHeight: col.implicitHeight + 2 * pad * em

    Column {
        id: col
        x: card.pad * card.em
        y: card.pad * card.em
        width: card.width - 2 * card.pad * card.em
        spacing: card.gap * card.em
    }
}
