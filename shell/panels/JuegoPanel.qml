import QtQuick
import "../core"
import "../widgets"
import "../core/juego.js" as J
import "../wallpapers"
import "../wallpapers/wallpapers.js" as W

// El panel del modo juego, como `gmP()` del prototipo: qué cambió mientras está prendido, una
// nota de cómo se apaga y el botón para apagarlo. Sale de la píldora junto al reloj.
Column {
    id: root

    // Lo pone PanelHost: {name, transient, close}.
    property var panel: null

    readonly property real em: Config.em
    readonly property var c: Config.c
    readonly property string pantalla: Panels.shown.screen || Panels.focusedScreen()
    readonly property var monitor: Core.display.outputs.find(o => o.name === pantalla) || Core.display.outputs[0] || null
    readonly property var power: Core.power

    // [clave, ícono, nombre, valor], como las filas del prototipo.
    readonly property var filas: [
        ["dnd", "do_not_disturb_on", I18n.t("No molestar"), Notifs.dnd ? I18n.t("Encendido") : I18n.t("Apagado")],
        ["fondos", "pause_circle", I18n.t("Fondos animados"), W.animated(Wallpapers.pathOn(pantalla)) ? I18n.t("En pausa") : I18n.t("En pausa, si ponés uno")],
        ["animaciones", "animation", I18n.t("Animaciones y desenfoque"), c.calma === "si" && c.blur === "no" ? I18n.t("Apagados") : I18n.t("Como los dejaste")],
        ["perfil", "speed", I18n.t("Perfil de energía"), _perfil()],
        ["vrr", "monitor", I18n.t("Frecuencia variable"), monitor ? I18n.t(J.VRR[monitor.vrr] || "Nunca") : "—"],
        ["barra", "visibility_off", I18n.t("Barra en juegos de pantalla completa"), c.jBarra === "si" ? I18n.t("Se oculta") : I18n.t("Queda a la vista")]
    ]

    function _perfil() {
        if (!power)
            return "—";
        if (power.available.length === 0)
            return power.error ? I18n.msg(power.error) : "—";
        const p = J.PERFILES.find(x => x[0] === power.current);
        return p ? I18n.t(p[1]) : "—";
    }

    spacing: .9 * em

    Head {
        width: root.width
        title: I18n.t("Modo juego")

        Btn {
            objectName: "ajustes"
            square: true
            icon: "tune"
            onClicked: {
                Settings.open("energia", root.pantalla);
                Settings.jump = "mc-gm";
            }
        }
    }

    // Las filas juntas, como `.gml`: una tarjeta con líneas finas entre fila y fila.
    Rectangle {
        width: root.width
        height: lista.height
        radius: 1.2 * root.em * root.c.redondez / 100
        color: Theme.of(root).s1

        Column {
            id: lista
            width: parent.width

            Repeater {
                model: root.filas

                Item {
                    id: fila

                    required property var modelData
                    required property int index

                    objectName: "fila-" + modelData[0]
                    width: lista.width
                    height: Math.max(2.9 * root.em, nombre.implicitHeight + 1.2 * root.em)

                    Rectangle {
                        visible: fila.index > 0
                        width: parent.width
                        height: 3
                        color: Theme.of(fila).panel
                    }

                    Loader {
                        id: icono
                        x: .9 * root.em
                        anchors.verticalCenter: parent.verticalCenter
                        source: "../bar/Icon.qml"
                        onLoaded: {
                            item.text = Qt.binding(() => fila.modelData[1]);
                            item.color = Qt.binding(() => Theme.of(fila).pri);
                            item.size = Qt.binding(() => 1.2 * root.em);
                        }
                    }

                    Label {
                        id: nombre
                        x: 2.85 * root.em
                        width: valor.x - x - .6 * root.em
                        anchors.verticalCenter: parent.verticalCenter
                        text: fila.modelData[2]
                        size: .92
                        weight: 600
                        wrapMode: Text.Wrap
                    }

                    Label {
                        id: valor
                        objectName: "valor"
                        x: parent.width - width - .9 * root.em
                        width: Math.min(implicitWidth, .45 * parent.width)
                        anchors.verticalCenter: parent.verticalCenter
                        horizontalAlignment: Text.AlignRight
                        text: fila.modelData[3]
                        size: .86
                        weight: 600
                        dim: true
                        wrapMode: Text.Wrap
                    }
                }
            }
        }
    }

    Label {
        objectName: "nota"
        width: root.width
        text: ModoJuego.auto ? I18n.t("Se encendió solo porque abriste un juego: se apaga cuando lo cerrás.") : I18n.t("Al apagarlo todo vuelve a como estaba, salvo lo que cambies a mano mientras tanto.")
        size: .86
        dim: true
        wrapMode: Text.Wrap
    }

    Btn {
        objectName: "apagar"
        visible: ModoJuego.on
        kind: "p"
        icon: "stop_circle"
        text: I18n.t("Apagar el modo juego")
        onClicked: {
            if (root.panel)
                root.panel.close();
            ModoJuego.set(false);
        }
    }
}
