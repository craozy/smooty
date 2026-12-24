import QtQuick
import "../core"
import "../core/spring.js" as Sp
import "../bar/bar.js" as B
import "settings.js" as S

// La ventana de Ajustes en la superficie de una barra: dónde va, de qué tamaño, y cómo nace del
// botón de Ajustes y vuelve a él, como `cfg`, `center` y `anim` del prototipo.
Item {
    id: host

    // La barra (Bar) de este monitor.
    property var bar
    // Abierta en este monitor, o cerrándose acá.
    readonly property bool visibleHere: here || _vivo
    // Lo que entra en la máscara de la barra mientras se ve: el lugar final, no la ventana.
    // Quickshell no rehace la máscara cuando cambian `scale` o `transform`: con la ventana
    // quedaría la del principio de la animación, chica y en el botón, y no recibiría clics.
    readonly property Item region: lugar

    readonly property bool here: Settings.shown && !!bar && !!bar.screen && Settings.screen === bar.screen.name
    readonly property var _curva: Sp.easeCurve("sp", Motion.rebote, Motion.velocidad, false)
    readonly property int openDuration: Motion.still ? 0 : _curva.duration
    readonly property int closeDuration: Motion.still ? 0 : 200

    // Se abrió acá y todavía no terminó de cerrarse.
    property bool _vivo: false
    // Cuánto recorrió: 0 en el botón, 1 en su lugar.
    property real _v: 1
    property real _desde: 0
    property real _p: 1
    // Del lugar de la ventana al botón.
    property point _boton
    property bool _cerrando: false

    readonly property var _tam: Settings.max ? S.maxRect(width, height, Config.em, Config.c) : S.size(width, height, Config.em, Config.c)
    readonly property var _lugar: {
        if (Settings.max)
            return _tam;
        if (Settings.moved)
            return S.clampPos(Settings.x, Settings.y, _tam.w, width, height, S.gap(Config.em, Config.c));
        return S.centerPos(width, height, _tam.w, _tam.h, Config.em, Config.c);
    }

    // El centro de la isla de Ajustes; si no se ve, el de la barra.
    function _origen() {
        const e = bar && typeof bar.islands === "function" ? bar.islands().find(i => i.sel === "#p-set") : null;
        if (e && e.island.visible)
            return e.island.mapToItem(host, e.island.width / 2, e.island.height / 2);
        const alto = S.barHeight(Config.em, Config.c), g = Config.c.barra === "notch" ? 0 : S.gap(Config.em, Config.c);
        return Qt.point(width / 2, Config.c.lugar === "abajo" ? height - g - alto / 2 : g + alto / 2);
    }

    function _apuntar() {
        const p = _origen();
        _boton = Qt.point(p.x - ventana.x - ventana.width / 2, p.y - ventana.y - ventana.height / 2);
    }

    function _abrir() {
        anim.stop();
        const desde = _vivo ? _v : 0;
        _vivo = true;
        _cerrando = false;
        if (Motion.still) {
            _v = 1;
            return;
        }
        _apuntar();
        _animar(desde, openDuration);
    }

    function _cerrar() {
        anim.stop();
        if (Motion.still) {
            _vivo = false;
            return;
        }
        _apuntar();
        _cerrando = true;
        _animar(_v, closeDuration);
    }

    function _animar(desde, ms) {
        _desde = desde;
        _v = desde;
        _p = 0;
        anim.duration = ms;
        anim.easing.type = _cerrando ? Easing.BezierSpline : Easing.Linear;
        anim.start();
    }

    onHereChanged: here ? _abrir() : _cerrar()
    Component.onCompleted: _vivo = here

    // Al abrir sigue la curva `sp` (con su rebote); al cerrar, la bezier de `easing`.
    on_PChanged: {
        if (_cerrando)
            _v = _desde * (1 - _p);
        else
            _v = _desde + (1 - _desde) * B.sample(_curva.points, _p);
    }

    // Esc en el buscador o en un campo de la ventana cierra el panel que esté abierto encima:
    // con el foco acá, PanelHost no recibe la tecla.
    Keys.onEscapePressed: Panels.close()

    NumberAnimation {
        id: anim
        target: host
        property: "_p"
        from: 0
        to: 1
        easing.bezierCurve: [.3, 0, .8, .15, 1, 1]
        onFinished: {
            if (host._cerrando)
                host._vivo = false;
        }
    }

    Item {
        id: lugar
        x: ventana.x
        y: ventana.y
        width: ventana.width
        height: ventana.height
    }

    SettingsWindow {
        id: ventana
        objectName: "ventana"

        x: host._lugar.x
        y: host._lugar.y
        width: host._tam.w
        height: host._tam.h
        visible: host.visibleHere
        enabled: host.here
        active: host.visibleHere
        scale: .12 + .88 * host._v
        opacity: host._cerrando ? host._v : Math.max(0, Math.min(1, host._v / .35))
        transform: Translate {
            x: (1 - host._v) * host._boton.x
            y: (1 - host._v) * host._boton.y
        }

        onDragged: (x, y) => {
            const p = S.clampPos(x, y, ventana.width, host.width, host.height, S.gap(Config.em, Config.c));
            Settings.x = p.x;
            Settings.y = p.y;
            Settings.moved = true;
        }
    }
}
