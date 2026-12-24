import QtQuick
import Quickshell.Services.SystemTray
import Quickshell.Widgets
import "bar.js" as B

// Bandeja del sistema. Clic izquierdo: activa (o abre el menú, si es lo único que
// tiene); clic derecho: abre el menú.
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
                    const item = icono.modelData;
                    const accion = B.trayAction(mouse.button === Qt.RightButton, item.onlyMenu, item.hasMenu);
                    if (accion === "menu") {
                        const p = icono.mapToItem(null, 0, icono.height);
                        item.display(isla.window, p.x, p.y);
                    } else if (accion === "activar") {
                        item.activate();
                    }
                }
            }
        }
    }
}
