import QtQuick
import "../core"
import "../widgets" as W
import "../bar/bar.js" as B

// El chip de un módulo en el editor de la barra, como `.chip`. Solo dibuja: el mouse y el
// lugar los pone BarEditor.
Item {
    id: chip

    // Clave de `MO`.
    property string mod: ""
    property bool selected: false
    property bool hovered: false
    // Se está arrastrando: queda apagado en su lugar.
    property bool hold: false
    // La copia que vuela no tiene transiciones (`.chip.fly`).
    property bool fly: false
    // Comparte isla con el de arriba / el de abajo: esas esquinas van más chicas (`.cg>.chip`).
    property bool joinTop: false
    property bool joinBottom: false
    // Se le está soltando otro encima para agrupar (`.chip.tgt`); en la copia que vuela, que
    // va a agruparse (`.chip.fly.jn`).
    property bool target: false
    property bool joining: false

    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    readonly property real radius: fly ? radio.goal : radio.value
    readonly property real radiusTop: joinTop ? .45 * rk * em : radius
    readonly property real radiusBottom: joinBottom ? .45 * rk * em : radius
    readonly property var _info: B.LABEL[mod] || ["", ""]
    property color fg: selected && !target ? Theme.onpri : Theme.on

    implicitHeight: 2.9 * em
    opacity: hold ? .3 : 1

    Behavior on fg {
        enabled: !chip.fly
        ColorAnimation { duration: Motion.still ? 0 : 200 }
    }

    property color _bg: target ? Theme.s3 : selected ? Theme.pri : hovered ? Theme.s3 : Theme.s2

    Behavior on _bg {
        enabled: !chip.fly
        ColorAnimation { duration: Motion.still ? 0 : 200 }
    }

    // El fondo, con las esquinas de arriba y de abajo por separado: el radio por esquina pide
    // Qt ≥ 6.7. Las mitades se pisan; apagado, se dibuja en una capa para que no se note.
    Item {
        anchors.fill: parent
        layer.enabled: chip.hold && (chip.joinTop || chip.joinBottom)

        Rectangle {
            anchors.fill: parent
            radius: chip.radius
            color: chip._bg
        }

        Rectangle {
            visible: chip.joinTop
            width: parent.width
            height: parent.height / 2
            radius: chip.radiusTop
            color: chip._bg
        }

        Rectangle {
            visible: chip.joinBottom
            y: parent.height / 2
            width: parent.width
            height: parent.height / 2
            radius: chip.radiusBottom
            color: chip._bg
        }
    }

    // El anillo del destino y de la copia que se va a agrupar.
    Rectangle {
        visible: chip.target || chip.joining
        anchors.fill: parent
        anchors.margins: -2.5
        radius: chip.radius + 2.5
        color: "transparent"
        border.width: 2.5
        border.color: Theme.pri
    }

    // Icon.qml pide Qt ≥ 6.7: con un Qt más viejo (el de los tests) el chip queda sin íconos.
    readonly property Component _icon: Qt.createComponent("../bar/Icon.qml")

    Loader {
        id: icono

        x: .9 * chip.em
        width: 1.35 * chip.em
        anchors.verticalCenter: parent.verticalCenter
        sourceComponent: chip._icon.status === Component.Ready ? chip._icon : null
        onLoaded: {
            item.text = Qt.binding(() => chip._info[1]);
            item.size = Qt.binding(() => 1.35 * chip.em);
            item.color = Qt.binding(() => chip.selected && !chip.target ? chip.fg : Theme.pri);
        }
    }

    W.Label {
        x: icono.x + icono.width + .6 * chip.em
        width: Math.max(0, asa.x - .6 * chip.em - x)
        anchors.verticalCenter: parent.verticalCenter
        text: I18n.t(chip._info[0])
        color: chip.fg
        size: .92
        weight: 650
        elide: Text.ElideRight
    }

    Loader {
        id: asa

        x: chip.width - width - .7 * chip.em
        width: 1.1 * chip.em
        anchors.verticalCenter: parent.verticalCenter
        opacity: .5
        sourceComponent: chip._icon.status === Component.Ready ? chip._icon : null
        onLoaded: {
            item.text = "drag_indicator";
            item.size = Qt.binding(() => 1.1 * chip.em);
            item.color = Qt.binding(() => chip.fg);
        }
    }

    W.Ease {
        id: radio
        kind: "sp"
        goal: (chip.selected ? .9 * chip.rk : 1.45 * Math.min(1, chip.rk)) * chip.em
    }
}
