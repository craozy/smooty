import QtQuick
import "../core"
import "../widgets"
import "../core/juego.js" as J

// El mosaico ancho del modo juego en el Centro de control, como `gmTile` del prototipo: el ícono,
// el nombre y cómo está. Un clic lo prende o lo apaga.
Item {
    id: tile

    readonly property var th: Theme.of(tile)
    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    readonly property bool checked: ModoJuego.on
    readonly property bool pressed: area.pressed
    readonly property color fg: checked ? tile.th.onpri : tile.th.on
    // El perfil de energía de ahora (el núcleo puede no haberlo cambiado todavía); vacío sin
    // power-profiles-daemon.
    readonly property string perfil: {
        const p = Core.power ? J.PERFILES.find(x => x[0] === Core.power.current) : null;
        return p ? I18n.t(p[1]) : "";
    }

    implicitHeight: Math.max(3.7 * em, textos.implicitHeight + 1.2 * em)
    scale: escala.value

    Rectangle {
        anchors.fill: parent
        radius: radio.value
        color: tile.checked ? tile.th.pri : tile.th.s2

        Behavior on color {
            ColorAnimation { duration: Motion.still ? 0 : 200 }
        }
    }

    Loader {
        id: glyph
        x: 1.2 * tile.em
        anchors.verticalCenter: parent.verticalCenter
        source: "../bar/Icon.qml"
        onLoaded: {
            item.text = "sports_esports";
            item.color = Qt.binding(() => tile.fg);
            item.size = Qt.binding(() => 1.35 * tile.em);
        }
    }

    Column {
        id: textos
        x: 1.2 * tile.em + 1.35 * tile.em + .8 * tile.em
        width: tile.width - x - 1.2 * tile.em
        anchors.verticalCenter: parent.verticalCenter

        Label {
            width: parent.width
            text: I18n.t("Modo juego")
            color: tile.fg
            size: .9
            weight: 650
            elide: Text.ElideRight
        }

        Label {
            objectName: "estado"
            width: parent.width
            text: ModoJuego.on ? (ModoJuego.auto ? I18n.t("Encendido con el juego") : tile.perfil ? I18n.t("Encendido · {0}", tile.perfil) : I18n.t("Encendido"))
                : Config.c.jAuto === "si" ? I18n.t("Se enciende solo con un juego") : I18n.t("Apagado")
            color: tile.fg
            opacity: .8
            size: .82
            weight: 600
            elide: Text.ElideRight
        }
    }

    MouseArea {
        id: area
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: ModoJuego.toggle()
    }

    // Como Tile: el radio con la curva `sp` y la escala, la `fast`.
    Ease {
        id: radio
        kind: "sp"
        goal: (tile.pressed ? .8 * tile.rk : tile.checked ? 1.1 * tile.rk : 2.3 * Math.min(1, tile.rk)) * tile.em
    }

    Ease {
        id: escala
        goal: tile.pressed ? .94 : 1
    }
}
