import QtQuick
import "../bar/bar.js" as B

// Un valor que va hacia `goal` con el resorte, como una transición de CSS con linear():
// `fast` es --df/--ef y `sp` es --ds/--es. Sale de donde esté si cambia a mitad de camino.
QtObject {
    id: curva

    property string kind: "fast"
    property real goal: 0
    readonly property real value: _from + (_to - _from) * B.sample(_curve.points, _p)

    property real _from: 0
    property real _to: 0
    property real _p: 1
    property bool _ready: false
    readonly property var _curve: Look.curve(kind)
    readonly property NumberAnimation _anim: NumberAnimation {
        target: curva
        property: "_p"
        from: 0
        to: 1
        duration: curva._curve.duration
    }

    onGoalChanged: {
        if (!_ready)
            return;
        const now = value;
        _anim.stop();
        _p = 0;
        _from = now;
        _to = goal;
        if (Look.still)
            _p = 1;
        else
            _anim.start();
    }

    Component.onCompleted: {
        _from = goal;
        _to = goal;
        _ready = true;
    }
}
