import QtQuick
import Quickshell.Services.Pipewire
import "../core"
import "bar.js" as B

// Red y volumen. El wifi es fijo hasta la etapa 2.
Island {
    id: isla

    readonly property var sink: Pipewire.defaultAudioSink
    readonly property bool ready: sink !== null && sink.audio !== null
    readonly property int percent: ready ? B.volPercent(sink.audio.volume) : 0
    readonly property bool withPercent: Config.c.volnum === "si" && ready

    full: natural([wifi.width, volumen.width, withPercent ? porcentaje.implicitWidth : null])
    parts: withPercent ? { "#volp": porcentaje.implicitWidth + gap } : ({})

    PwObjectTracker {
        objects: isla.sink ? [isla.sink] : []
    }

    Icon {
        id: wifi
        text: "wifi"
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
