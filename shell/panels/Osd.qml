import QtQuick
import Quickshell.Services.Pipewire
import "../core"
import "../widgets"
import "../bar/bar.js" as B
import "ctl.js" as K

// El volumen en grande un momento, como `osd()` del prototipo.
Item {
    id: osd

    property var panel

    readonly property real em: Config.em
    readonly property var sink: Pipewire.defaultAudioSink
    readonly property bool ready: sink !== null && sink.audio !== null
    readonly property int percent: ready ? B.volPercent(sink.audio.volume) : 0

    implicitHeight: slider.implicitHeight

    PwObjectTracker {
        objects: osd.sink ? [osd.sink] : []
    }

    Slider {
        id: slider
        objectName: "volumen"
        width: parent.width - value.width - .9 * osd.em
        icon: K.sliderIcon("volume_up", osd.ready && osd.sink.audio.muted)
        value: Math.min(100, osd.percent)
        onMoved: v => {
            // Mover el volumen quita el silencio.
            if (osd.ready) {
                osd.sink.audio.muted = false;
                osd.sink.audio.volume = v / 100;
            }
            // Que no se cierre mientras se usa.
            Panels.flash("osd");
        }
    }

    Label {
        id: value
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        width: 2.6 * osd.em
        horizontalAlignment: Text.AlignRight
        text: K.pct(osd.percent)
        weight: 700
        tabular: true
    }
}
