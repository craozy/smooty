import QtQuick
import "../core"
import "bar.js" as B

// Fecha y hora. Se actualiza cada segundo si se ven los segundos; si no, cada minuto.
Island {
    id: isla

    readonly property var c: Config.c
    readonly property bool withDate: c.fecha === "si"
    property var now: B.clock(new Date(), c)

    full: natural([withDate ? fecha.implicitWidth : null, hora.implicitWidth])
    parts: withDate ? { "#cdate": fecha.implicitWidth + gap } : ({})

    // Solo corre mientras la isla se ve.
    function tick() {
        reloj.stop();
        if (!visible)
            return;
        const d = new Date();
        now = B.clock(d, c);
        reloj.interval = B.nextTick(d, c.segundos === "si");
        reloj.start();
    }

    onCChanged: tick()
    onVisibleChanged: tick()
    Component.onCompleted: tick()

    Text {
        id: fecha
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.withDate && !isla.hides("#cdate")
        text: isla.now.date
        color: Theme.on
        font: isla.font()
    }

    Text {
        id: hora
        anchors.verticalCenter: parent.verticalCenter
        text: isla.now.time
        color: Theme.on
        font: isla.font(600, .94, true)
    }

    Timer {
        id: reloj
        onTriggered: isla.tick()
    }
}
