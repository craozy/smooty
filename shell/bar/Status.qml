import QtQuick
import Quickshell.Services.Pipewire
import "../core"
import "bar.js" as B
import "islands.js" as I

// Red y volumen.
Island {
    id: isla

    readonly property var sink: Pipewire.defaultAudioSink
    readonly property bool ready: sink !== null && sink.audio !== null
    readonly property int percent: ready ? B.volPercent(sink.audio.volume) : 0
    readonly property bool withPercent: Config.c.volnum === "si" && ready
    readonly property string net: I.netIcon(Core.net)

    // Si esta isla está pidiendo la red al núcleo.
    property bool _mirando: false

    full: natural([net !== "" ? wifi.width : null, volumen.width, withPercent ? porcentaje.implicitWidth : null])
    parts: withPercent ? { "#volp": porcentaje.implicitWidth + gap } : ({})

    // La red se vigila solo mientras la isla se ve.
    function _mirar(ver) {
        if (ver === _mirando)
            return;
        _mirando = ver;
        if (ver)
            Core.watch("net");
        else
            Core.unwatch("net");
    }

    onVisibleChanged: _mirar(visible)
    Component.onCompleted: _mirar(visible)
    Component.onDestruction: _mirar(false)

    PwObjectTracker {
        objects: isla.sink ? [isla.sink] : []
    }

    Icon {
        id: wifi
        visible: isla.net !== ""
        text: isla.net
    }

    Icon {
        id: volumen
        text: B.volIcon(isla.percent, !isla.ready || isla.sink.audio.muted)
    }

    Text {
        id: porcentaje
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.withPercent && !isla.hides("#volp")
        text: B.volText(isla.percent)
        color: Theme.on
        font: isla.font(600, .94, true)
    }
}
