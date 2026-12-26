import QtQuick
import Quickshell
import "../core"
import "../widgets"
import "../core/ia.js" as A

// El panel Apagar, como `power()` del prototipo. Bloquear muestra la pantalla de bloqueo de
// la shell; las demás filas corren su comando. Si el asistente programó un apagado, arriba dice a
// qué hora y se puede cancelar (`sdRow`).
Column {
    id: power

    // Lo pone PanelHost: {name, transient, close}.
    property var panel: null

    readonly property var filas: [
        { icon: "lock", text: I18n.t("Bloquear") },
        { icon: "bedtime", text: I18n.t("Suspender"), command: ["systemctl", "suspend"] },
        { icon: "restart_alt", text: I18n.t("Reiniciar"), command: ["systemctl", "reboot"] },
        { icon: "power_settings_new", text: I18n.t("Apagar"), command: ["systemctl", "poweroff"] }
    ]

    spacing: .9 * Config.em

    Head {
        width: power.width
        title: I18n.t("Apagar")
    }

    Rectangle {
        objectName: "programado"
        width: power.width
        height: Math.max(cancelar.height, aviso.implicitHeight) + Config.em
        visible: Ia.apagado > 0
        radius: Config.em * Config.c.redondez / 100
        color: Theme.of(power).s2

        Label {
            id: aviso
            objectName: "programado-texto"
            x: .85 * Config.em
            width: cancelar.x - x - .6 * Config.em
            anchors.verticalCenter: parent.verticalCenter
            text: I18n.t("Se apaga a las {0}", A.hhmm(new Date(Ia.apagado), Config.c.formato, I18n.t))
            weight: 650
            wrapMode: Text.Wrap
        }

        Btn {
            id: cancelar
            objectName: "programado-cancelar"
            anchors.right: parent.right
            anchors.rightMargin: .5 * Config.em
            anchors.verticalCenter: parent.verticalCenter
            kind: "t"
            text: I18n.t("Cancelar")
            onClicked: Ia.cancelShutdown()
        }
    }

    Column {
        width: power.width
        spacing: .2 * Config.em

        Repeater {
            model: power.filas

            ListItem {
                required property var modelData

                width: power.width
                icon: modelData.icon
                text: modelData.text
                onClicked: {
                    // Bloquear ya cierra el panel.
                    if (!modelData.command) {
                        Ctl.lock();
                        return;
                    }
                    Quickshell.execDetached(modelData.command);
                    power.panel.close();
                }
            }
        }
    }
}
