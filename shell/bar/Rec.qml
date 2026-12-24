import QtQuick
import "../core"
import "bar.js" as B

// Grabando: cuánto lleva la grabación. Un clic la detiene. La pone Bar en el centro mientras se graba.
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    readonly property color ink: "#2b0805"
    // El momento que muestra; el Timer lo avanza mientras la isla se ve.
    property real now: Date.now()

    shown: Ctl.rec !== 0
    tint: isla.th.err
    full: natural([icono.item ? icono.width : null, tiempo.implicitWidth])

    onActivated: Ctl.toggleRec()

    Connections {
        target: Ctl

        function onRecChanged() {
            isla.now = Date.now();
        }
    }

    Timer {
        objectName: "segundero"
        interval: 1000
        repeat: true
        triggeredOnStart: true
        running: isla.visible && isla.shown
        onTriggered: isla.now = Date.now()
    }

    // Icon.qml pide Qt ≥ 6.7: con un Qt más viejo (el de los tests) la isla queda sin ícono.
    // Si Icon.qml tuviera otro error, ya lo avisan las demás islas, que lo usan directo.
    Loader {
        id: icono

        readonly property Component icon: Qt.createComponent("Icon.qml")

        sourceComponent: icon.status === Component.Ready ? icon : null
        anchors.verticalCenter: parent.verticalCenter
        onLoaded: {
            item.text = "stop_circle";
            item.color = Qt.binding(() => isla.ink);
        }
    }

    Text {
        id: tiempo
        objectName: "tiempo"
        anchors.verticalCenter: parent.verticalCenter
        text: B.mmss((isla.now - Ctl.rec) / 1000)
        color: isla.ink
        font: isla.font(600, .94, true)
    }
}
