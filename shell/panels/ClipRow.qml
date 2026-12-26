import QtQuick
import "../core"
import "../widgets"
import "clip.js" as C

// Una fila del portapapeles, como el `.it` de `clipL()`: círculo, texto con su tipo y el
// botón para fijar.
Item {
    id: row

    readonly property var th: Theme.of(row)

    // Una fila de clip.js: {id, pinned, label, sub, icon, swatch, image}.
    property var item: null
    property bool selected: false
    // Se ve el ✦ de las acciones con IA, y si están abiertas.
    property bool magic: false
    property bool magicOpen: false

    readonly property bool hovered: pointer.hovered
    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100

    signal clicked
    // Se apretó el botón de fijar.
    signal pin
    // Se apretó el ✦: abre o cierra las acciones con IA.
    signal magicClicked

    implicitWidth: 23 * em
    implicitHeight: Math.max(ico.height, texts.height, keep.height) + .9 * em

    Rectangle {
        objectName: "fondo"
        anchors.fill: parent
        radius: radio.value
        // Sin fondo, s2 transparente: así el color aparece sin pasar por negro.
        color: row.selected ? row.th.pric : Qt.rgba(row.th.s2.r, row.th.s2.g, row.th.s2.b, row.hovered ? 1 : 0)

        Behavior on color {
            ColorAnimation { duration: Motion.still ? 0 : 150 }
        }
    }

    HoverHandler {
        id: pointer
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: row.clicked()
    }

    IconCircle {
        id: ico
        objectName: "circulo"
        x: .6 * row.em
        anchors.verticalCenter: parent.verticalCenter
        icon: row.item ? row.item.icon : ""
        source: row.item ? C.url(row.item.image) : ""
        // Un color copiado se ve en su círculo, también en la fila elegida.
        color: row.item && row.item.swatch !== "" ? row.item.swatch : row.selected ? row.th.pri : row.th.pric
        fg: row.selected ? row.th.onpri : row.th.onpric
    }

    Column {
        id: texts
        x: ico.x + ico.width + .8 * row.em
        width: (ia.visible ? ia.x : keep.x) - .8 * row.em - x
        anchors.verticalCenter: parent.verticalCenter

        Label {
            objectName: "texto"
            width: texts.width
            text: row.item ? row.item.label : ""
            // Es lo que se copió: nunca se interpreta como marcado.
            textFormat: Text.PlainText
            color: row.selected ? row.th.onpric : row.th.on
            weight: 600
            elide: Text.ElideRight
        }

        Label {
            objectName: "tipo"
            width: texts.width
            text: row.item ? row.item.sub : ""
            size: .86
            color: row.selected ? row.th.onpric : row.th.dim
            weight: 600
            elide: Text.ElideRight
        }
    }

    Btn {
        id: ia
        objectName: "acciones-ia"
        visible: row.magic
        x: keep.x - width - .25 * row.em
        anchors.verticalCenter: parent.verticalCenter
        square: true
        kind: row.magicOpen ? "t" : ""
        icon: Ia.iconos ? "auto_awesome" : ""
        text: Ia.iconos ? "" : "✦"
        onClicked: row.magicClicked()
    }

    Btn {
        id: keep
        objectName: "fijar"
        x: row.width - width - .3 * row.em
        anchors.verticalCenter: parent.verticalCenter
        square: true
        kind: row.item && row.item.pinned ? "p" : ""
        icon: "keep"
        onClicked: row.pin()
    }

    Ease {
        id: radio
        goal: (row.selected ? row.rk : 1.5 * Math.min(1, row.rk)) * row.em
    }
}
