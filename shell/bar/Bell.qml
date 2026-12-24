import QtQuick
import "../core"
import "../widgets"
import "islands.js" as I

// Notificaciones: la campana y cuántas hay.
Island {
    id: isla

    readonly property string cuenta: I.badge(Notifs.count)

    full: natural([campana.width, cuenta !== "" ? insignia.width : null])

    Icon {
        id: campana
        text: I.bellIcon(Notifs.dnd)
    }

    // La insignia, como `.badge`.
    Rectangle {
        id: insignia
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.cuenta !== ""
        width: Math.max(height, numero.implicitWidth + .6 * isla.em)
        height: 1.25 * isla.em
        radius: Math.min(height / 2, isla.em)
        color: Theme.ter

        Label {
            id: numero
            anchors.centerIn: parent
            text: isla.cuenta
            color: Theme.onter
            size: .8
            weight: 750
        }
    }
}
