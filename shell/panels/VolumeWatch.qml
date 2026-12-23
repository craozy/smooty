import QtQuick
import Quickshell
import Quickshell.Services.Pipewire
import "../core"
import "ctl.js" as K

// Muestra el OSD cuando cambia el volumen de la salida por defecto. Va una sola vez en la shell.
Scope {
    id: watch

    readonly property var sink: Pipewire.defaultAudioSink
    readonly property bool ready: sink !== null && sink.ready && sink.audio !== null
    // Volumen y silencio juntos, para que silenciar también cuente como cambio.
    readonly property string level: ready ? sink.audio.muted + " " + sink.audio.volume : ""
    // La salida y su nivel juntos: se miran de una sola vez.
    readonly property var reading: ({ sink: ready ? sink.id : -1, level: level })

    property var _st: null

    function _step() {
        const r = K.osdStep(_st, reading.sink, ready, reading.level);
        _st = r.st;
        if (r.show && Panels.current === "")
            Panels.flash("osd");
    }

    onReadingChanged: _step()
    Component.onCompleted: _step()

    PwObjectTracker {
        objects: watch.sink ? [watch.sink] : []
    }
}
