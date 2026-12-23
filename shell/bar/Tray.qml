import QtQuick
import Quickshell.Services.SystemTray
import Quickshell.Widgets

// Bandeja del sistema. Clic izquierdo: activa; clic derecho: abre el menú.
Island {
    id: isla

    button: false
    shown: SystemTray.items.values.length > 0

    Repeater {
        model: SystemTray.items.values

        Item {
            id: icono

            required property var modelData

            anchors.verticalCenter: parent.verticalCenter
            width: 1.2 * isla.em
            height: width

            IconImage {
                anchors.fill: parent
                source: icono.modelData.icon
            }

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                cursorShape: Qt.PointingHandCursor
                onClicked: mouse => {
                    if (mouse.button === Qt.RightButton) {
                        const p = icono.mapToItem(null, 0, icono.height);
                        icono.modelData.display(isla.window, p.x, p.y);
                    } else {
                        icono.modelData.activate();
                    }
                }
            }
        }
    }
}
