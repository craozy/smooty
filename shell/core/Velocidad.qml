pragma Singleton
import QtQuick
import Quickshell
import "velocidad.js" as V

// La velocidad de internet: la mide el núcleo, una muestra por segundo, solo mientras alguien la
// mira (la isla en la barra o su panel abierto; ver `watch`). Acá queda el último minuto.
Singleton {
    id: root

    // Bytes por segundo de ahora y de los últimos 60 s.
    property real down: 0
    property real up: 0
    property var downs: []
    property var ups: []
    // La interfaz por la que sale la ruta por defecto y lo de hoy (desde la medianoche, en bytes).
    readonly property string iface: Core.netSpeed ? Core.netSpeed.iface : ""
    readonly property real todayDown: Core.netSpeed ? Core.netSpeed.today_rx : 0
    readonly property real todayUp: Core.netSpeed ? Core.netSpeed.today_tx : 0

    property int _vistas: 0

    // Cada watch(true) lleva su watch(false). Al empezar a mirar, el último minuto empieza de cero.
    function watch(on) {
        const antes = _vistas;
        _vistas = Math.max(0, _vistas + (on ? 1 : -1));
        if (antes === 0 && _vistas > 0) {
            down = 0;
            up = 0;
            downs = [];
            ups = [];
            Core.netWatch(true);
        } else if (antes > 0 && _vistas === 0) {
            Core.netWatch(false);
        }
    }

    Connections {
        target: Core

        function onNetSpeedChanged() {
            const s = Core.netSpeed;
            if (!s || root._vistas === 0)
                return;
            root.down = s.rx;
            root.up = s.tx;
            root.downs = V.push(root.downs, s.rx, 60);
            root.ups = V.push(root.ups, s.tx, 60);
        }
    }
}
