import QtQuick
import Quickshell
import "core.js" as K
import "rotacion.js" as R

// La rotación automática de fondos, una sola en la shell: cuando se cumple el plazo pone el fondo
// que sigue de la carpeta, con el círculo desde el centro de cada monitor. Con la sesión bloqueada
// espera a que se desbloquee. Elegir un fondo a mano empieza la cuenta de nuevo.
Scope {
    id: root

    readonly property var c: Config.c
    // Hasta leer config.json no se sabe si está prendida ni cuándo fue el último cambio.
    readonly property bool on: Config.leido && c.rotar === "si"
    readonly property var files: Core.wallpapers.files
    readonly property string actual: K.wallpaperPath(c, Core.fondosDir, Config.home)
    // Cuándo toca el próximo cambio, en ms.
    readonly property real due: R.dueAt(c)
    // Hay un cambio esperando su hora, y cuánto falta para volver a mirar.
    readonly property bool programada: espera.running
    readonly property int intervalo: espera.interval

    // Los que faltan mostrar, al azar.
    property var _mazo: []
    // El fondo lo está poniendo la rotación: no es uno elegido a mano.
    property bool _propio: false
    property bool _mirando: false
    readonly property string _carpeta: c.carpeta

    // Pone el que sigue y empieza la cuenta de nuevo. Con la sesión bloqueada, apagada o con menos
    // de dos fondos, nada.
    function siguiente() {
        if (!on || Ctl.locked)
            return;
        const r = R.next(files, actual, c.orden, _mazo, Math.random);
        if (r.path === "")
            return;
        _mazo = r.bag;
        _propio = true;
        for (let i = 0; i < Quickshell.screens.length; i++) {
            const s = Quickshell.screens[i];
            Ctl.wallFrom(s.name, s.width / 2, s.height / 2);
        }
        _propio = false;
        Config.setAll({ fondoPropio: r.path, semilla: 0, rotado: Date.now() });
    }

    // Si ya es la hora, cambia; si no, vuelve a mirar entonces, o en un minuto como mucho (el
    // reloj puede saltar, por ejemplo al despertar de una suspensión).
    function _revisar() {
        espera.stop();
        if (!on || files.length < 2)
            return;
        const falta = due - Date.now();
        if (falta <= 0) {
            siguiente();
            return;
        }
        espera.interval = Math.min(falta, 60000);
        espera.start();
    }

    // La carpeta se mira mientras está prendida: así se suman los fondos que lleguen.
    function _mirar() {
        if (on === _mirando)
            return;
        _mirando = on;
        if (on) {
            Core.watch("wallpapers");
            Core.wallpaperDir(_carpeta);
        } else {
            Core.unwatch("wallpapers");
            _mazo = [];
        }
    }

    onOnChanged: {
        _mirar();
        Qt.callLater(_revisar);
    }
    onDueChanged: Qt.callLater(_revisar)
    onFilesChanged: Qt.callLater(_revisar)
    on_CarpetaChanged: if (_mirando) Core.wallpaperDir(_carpeta)
    // El que se puso, a mano o por la rotación, ya no sale del mazo.
    onActualChanged: _mazo = R.without(_mazo, actual)

    Component.onCompleted: {
        _mirar();
        _revisar();
    }
    Component.onDestruction: {
        if (_mirando)
            Core.unwatch("wallpapers");
    }

    Timer {
        id: espera
        onTriggered: root._revisar()
    }

    // Al desbloquear, si ya tocaba, cambia apenas se fue la pantalla de bloqueo.
    Timer {
        id: desbloqueo
        interval: Motion.still ? 0 : 350
        onTriggered: root._revisar()
    }

    Connections {
        target: Ctl

        function onLockedChanged() {
            if (Ctl.locked)
                desbloqueo.stop();
            else
                desbloqueo.restart();
        }

        function onWallFrom() {
            if (!root._propio && root.on)
                Config.set("rotado", Date.now());
        }

        function onNextWall() {
            root.siguiente();
        }
    }

    // El núcleo nuevo vuelve a la carpeta de fábrica: se le dice cuál es.
    Connections {
        target: Core

        function onStarted() {
            if (root._mirando)
                Core.wallpaperDir(root._carpeta);
        }
    }
}
