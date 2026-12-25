import QtQuick
import "../core"
import "../core/rotacion.js" as R
import "../widgets" as W

// El botón de la rotación automática, como `.fch.rch` del prototipo: "Rotación" apagada, "Cada
// 15 min" prendida. Tocarlo la prende o la apaga. Va en el encabezado del fondo y en el selector.
// El ícono da una vuelta al prenderla y con cada cambio de la rotación.
Item {
    id: chip

    readonly property var th: Theme.of(chip)

    readonly property bool on: Config.c.rotar === "si"
    readonly property string text: R.chip(Config.c, I18n.t)
    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    readonly property color fg: on ? chip.th.onpric : chip.th.on
    readonly property bool girando: vuelta.running
    // Icon.qml pide Qt ≥ 6.7: sin él, el botón va sin ícono.
    readonly property Component _icono: Qt.createComponent("../bar/Icon.qml")

    Accessible.name: I18n.t("Rotación automática")
    Accessible.role: Accessible.Button
    implicitHeight: 2.75 * em
    implicitWidth: fila.implicitWidth + 1.8 * em

    function toggle() {
        Config.setAll(R.toggle(Config.c, Date.now()));
        if (on)
            girar();
    }

    // Con movimiento reducido, quieto.
    function girar() {
        if (!Motion.still)
            vuelta.restart();
    }

    Connections {
        target: Ctl

        function onWallRotated() {
            chip.girar();
        }
    }

    Rectangle {
        anchors.fill: parent
        radius: radio.value
        color: chip.on ? chip.th.pric : area.containsMouse ? chip.th.s2 : "transparent"
        border.width: chip.on ? 0 : 1.5
        border.color: chip.th.s3

        Behavior on color {
            ColorAnimation { duration: Motion.still ? 0 : 200 }
        }
    }

    Row {
        id: fila
        anchors.centerIn: parent
        spacing: .5 * chip.em

        Loader {
            id: icono
            visible: item !== null
            anchors.verticalCenter: parent.verticalCenter
            sourceComponent: chip._icono.status === Component.Ready ? chip._icono : null
            onLoaded: {
                item.text = "autorenew";
                item.color = Qt.binding(() => chip.fg);
                item.size = Qt.binding(() => 1.15 * chip.em);
            }
        }

        W.Label {
            anchors.verticalCenter: parent.verticalCenter
            text: chip.text
            color: chip.fg
            size: .92
            weight: 650
        }
    }

    RotationAnimation {
        id: vuelta
        target: icono
        from: 0
        to: 360
        duration: 700
        easing.type: Easing.OutCubic
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: chip.toggle()
    }

    W.Ease {
        id: radio
        goal: .9 * chip.rk * chip.em
    }
}
