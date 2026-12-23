import QtQuick
import "."
import "spring.js" as S

// Un valor que persigue a `target` con un resorte y conserva la velocidad.
QtObject {
    id: spring

    // 'sp', 'fast' o 'fx'
    property string kind: "sp"
    property real target: 0
    readonly property real value: _x
    readonly property real velocity: _v
    readonly property bool moving: _anim.running

    property real _x: 0
    property real _v: 0
    property bool _ready: false
    readonly property var _s: ({ x: 0, v: 0, t: 0, k: "sp" })

    readonly property FrameAnimation _anim: FrameAnimation {
        onTriggered: spring._step(Math.max(0.001, Math.min(0.034, frameTime)))
    }

    // Deja el resorte quieto en `v`. Para animar desde ahí, cambiar `target` después.
    function jump(v) {
        _anim.running = false;
        _s.x = v;
        _s.t = v;
        _s.v = 0;
        // Solo se asigna si cambia, para no romper un binding que ya vale `v`.
        if (target !== v)
            target = v;
        _anim.running = false;
        _v = 0;
        _x = v;
    }

    function _step(dt) {
        _s.k = kind;
        S.adv(_s, dt, Motion.rebote, Motion.velocidad, Motion.still);
        _v = _s.v;
        _x = _s.x;
        // Se mira el estado actual: publicar `value` puede haber cambiado el destino.
        if (_s.x === _s.t && _s.v === 0)
            _anim.running = false;
    }

    onTargetChanged: {
        if (!_ready)
            return;
        _s.t = target;
        if (Motion.still)
            _step(0);
        else
            _anim.running = true;
    }

    Component.onCompleted: {
        _ready = true;
        jump(target);
    }
}
