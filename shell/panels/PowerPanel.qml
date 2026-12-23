import QtQuick
import Quickshell
import "../core"
import "../widgets"

// El panel Apagar, como `power()` del prototipo.
Column {
    id: power

    // Lo pone PanelHost: {name, transient, close}.
    property var panel: null

    readonly property var filas: [
        { icon: "lock", text: "Bloquear", command: ["loginctl", "lock-session"] },
        { icon: "bedtime", text: "Suspender", command: ["systemctl", "suspend"] },
        { icon: "restart_alt", text: "Reiniciar", command: ["systemctl", "reboot"] },
        { icon: "power_settings_new", text: "Apagar", command: ["systemctl", "poweroff"] }
    ]

    spacing: .9 * Config.em

    Head {
        width: power.width
        title: "Apagar"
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
                    Quickshell.execDetached(modelData.command);
                    power.panel.close();
                }
            }
        }
    }
}
