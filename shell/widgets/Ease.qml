import QtQuick
import "../core"
import "../core/spring.js" as S
import "../bar/bar.js" as B

// Un valor que va hacia `goal` con una curva del prototipo, como una transición de CSS con linear():
// `fast` es --df/--ef y `sp` es --ds/--es.
QtObject {
    id: ease

    property string kind: "fast"
    property real goal: 0
    readonly property real value: _from + (_to - _from) * B.sample(_curve.points, _p)

    property real _from: 0
    property real _to: 0
    property real _p: 1
    property bool _ready: false
    readonly property var _curve: S.easeCurve(kind, Motion.rebote, Motion.velocidad, Motion.still)
    readonly property NumberAnimation _anim: NumberAnimation {
        target: ease
        property: "_p"
        from: 0
        to: 1
        duration: ease._curve.duration
    }

    onGoalChanged: {
        if (!_ready)
            return;
        // Sale de donde esté, como una transición de CSS interrumpida.
        const now = value;
        _anim.stop();
        _p = 0;
        _from = now;
        _to = goal;
        if (Motion.still)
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
