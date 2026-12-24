import QtQuick
import "../core"
import "../core/spring.js" as S
import "bar.js" as B

// Cómo se mueven las islas cuando cambia la barra, como `bar(true, pop)` del prototipo: cada una
// va de donde estaba a su lugar nuevo con el resorte, las nuevas crecen y las que cambiaron de
// estilo hacen pop. Con movimiento reducido, todo salta.
QtObject {
    id: slide

    // Selector → x de antes; null si no hay nada moviéndose.
    property var from: null
    // Selectores de las islas que cambiaron de estilo.
    property var pops: []
    property real _p: 0

    readonly property var _curve: S.easeCurve("sp", Motion.rebote, Motion.velocidad, Motion.still)
    readonly property real progress: from ? B.sample(_curve.points, _p) : 1
    readonly property bool running: _anim.running

    readonly property NumberAnimation _anim: NumberAnimation {
        target: slide
        property: "_p"
        from: 0
        to: 1
        duration: slide._curve.duration
        onFinished: {
            slide.from = null;
            slide.pops = [];
        }
    }

    // Empieza desde los lugares `antes` (selector → x); `popped`, las que cambiaron de estilo.
    // Si ya se estaba moviendo, `antes` es donde iba cada una: sale de ahí.
    function start(antes, popped) {
        _anim.stop();
        if (Motion.still) {
            from = null;
            pops = [];
            return;
        }
        _p = 0;
        pops = popped;
        from = antes;
        _anim.start();
    }

    // Dónde va ahora una isla que termina en `x`.
    function x(sel, fin) {
        return from && from[sel] !== undefined ? from[sel] + (fin - from[sel]) * progress : fin;
    }

    // Recién aparece: no estaba antes.
    function isNew(sel) {
        return from !== null && from[sel] === undefined;
    }

    function _popped(sel) {
        return from !== null && pops.indexOf(sel) >= 0;
    }

    function scale(sel) {
        return isNew(sel) ? .3 + .7 * progress : _popped(sel) ? B.pop(progress).scale : 1;
    }

    function opacity(sel) {
        return isNew(sel) ? Math.min(1, Math.max(0, progress)) : _popped(sel) ? B.pop(progress).opacity : 1;
    }
}
