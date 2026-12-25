import QtQuick
import Quickshell
import "core.js" as K
import "rotacion.js" as R
import "../wallpapers/espacios.js" as E

// La rotación automática de fondos, una sola en la shell: a su hora pone el siguiente de Mis
// fondos, con el círculo desde el centro de cada monitor. Con un fondo por escritorio, solo el
// del espacio actual (Wallpapers se lo guarda). Ver rotacion.js.
Scope {
    id: root

    readonly property var c: Config.c
    // Hasta leer config.json no se sabe si está prendida ni cuándo fue el último cambio.
    readonly property bool on: Config.leido && c.rotar === "si"
    // Lo que recorre; se cuenta recién cuando el núcleo dijo qué hay en la carpeta.
    readonly property var lista: R.pool(K.FONDOS, Core.fondosDir, Core.wallpapers.files)
    readonly property bool listo: Core.wallpapers.dir !== ""
    readonly property string actual: K.wallpaperPath(c, Core.fondosDir, Config.home)
    // Cuándo toca el próximo cambio, en ms.
    readonly property real due: R.dueAt(c)
    // Hay un cambio esperando su hora, y cuánto falta para volver a mirar.
    readonly property bool programada: espera.running
    readonly property int intervalo: espera.interval

    // Los que faltan mostrar, al azar, y la lista con la que se armó.
    property var _mazo: []
    property var _antes: []
    // El fondo lo está poniendo la rotación: no es uno elegido a mano.
    property bool _propio: false
    property bool _mirando: false
    // El espacio con el foco la última vez que se miró: el fondo que aparece al pasar a otro
    // (con un fondo por escritorio) no es uno que se haya puesto.
    property int _visto: 0
    readonly property string _carpeta: c.carpeta

    // Ahora no se cambia: el selector de fondos está abierto o un fondo de la web que se tocó
    // todavía baja (ese gana). Al terminar se vuelve a mirar; la sesión bloqueada, aparte.
    readonly property bool _ocupada: Panels.current === "fondos" || Core.webPending

    // Pone el que sigue y empieza la cuenta de nuevo. Apagada, bloqueada, ocupada, sin la lista de
    // la carpeta o con menos de dos fondos, nada.
    function siguiente() {
        if (!on || !listo || Ctl.locked || _ocupada)
            return;
        const r = R.next(lista, actual, c.orden, _mazo, Math.random);
        if (r.path === "")
            return;
        _mazo = r.bag;
        _propio = true;
        // Con un fondo por escritorio cambia solo el del espacio actual: el del monitor con el foco.
        const foco = c.porEspacio === "si" ? K.focusedOutput(Core.outputs) : "";
        for (let i = 0; i < Quickshell.screens.length; i++) {
            const s = Quickshell.screens[i];
            if (foco === "" || s.name === foco)
                Ctl.wallFrom(s.name, s.width / 2, s.height / 2);
        }
        _propio = false;
        Config.setAll(R.changes(r.path, K.FONDOS, Core.fondosDir, Date.now()));
        Ctl.wallRotated();
    }

    // Si ya es la hora, cambia; si no, vuelve a mirar entonces, o en un minuto como mucho (el
    // reloj puede saltar, por ejemplo al despertar de una suspensión).
    function _revisar() {
        espera.stop();
        if (!on || !listo || lista.length < 2)
            return;
        // Un último cambio en el futuro (el reloj volvió atrás) no deja esperar de más.
        if (c.rotado > Date.now()) {
            Config.set("rotado", Date.now());
            return;
        }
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
        _antes = lista;
    }

    onOnChanged: {
        _mirar();
        Qt.callLater(_revisar);
    }
    onDueChanged: Qt.callLater(_revisar)
    onListaChanged: {
        _mazo = R.grow(_mazo, _antes, lista, Math.random);
        _antes = lista;
        Qt.callLater(_revisar);
    }
    on_OcupadaChanged: Qt.callLater(_revisar)
    onListoChanged: Qt.callLater(_revisar)
    on_CarpetaChanged: if (_mirando) Core.wallpaperDir(_carpeta)
    // El que se puso, a mano o por la rotación, ya no sale del mazo; el de otro espacio al pasar
    // a él, sí.
    onActualChanged: {
        const ws = E.focused(Core.outputs), paso = c.porEspacio === "si" && ws !== _visto;
        _visto = ws;
        if (!paso)
            _mazo = R.without(_mazo, actual);
    }

    Component.onCompleted: {
        _visto = E.focused(Core.outputs);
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

    Connections {
        target: Core

        // Después de que el fondo del espacio nuevo, si lo hay, se puso.
        function onOutputsChanged() {
            Qt.callLater(() => root._visto = E.focused(Core.outputs));
        }

        // El núcleo nuevo vuelve a la carpeta de fábrica: se le dice cuál es.
        function onStarted() {
            if (root._mirando)
                Core.wallpaperDir(root._carpeta);
        }

        // Tocar un fondo de la web es elegirlo a mano, aunque todavía baje.
        function onWebPicked() {
            if (root.on)
                Config.set("rotado", Date.now());
        }
    }
}
