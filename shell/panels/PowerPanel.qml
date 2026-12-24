import QtQuick
import Quickshell
import "../core"
import "../widgets"

// El panel Apagar, como `power()` del prototipo. Bloquear muestra la pantalla de bloqueo de
// la shell; las demás filas corren su comando.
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
