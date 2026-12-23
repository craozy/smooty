pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io
import "config.js" as C
import "core.js" as K

// Conexión con smooty-core: un JSON por línea en cada sentido.
Singleton {
    id: root

    readonly property string compositor: _estado.compositor
    property var outputs: []
    property string windowTitle: ""
    property var seeds: []
    // Colores del último evento `palette`; los usa Theme.
    property var colors: K.initial().colors

    // Carpeta de los fondos incluidos, terminada en `/`.
    readonly property string fondosDir: K.localPath(Qt.resolvedUrl("../assets/fondos/"))

    property var _estado: K.initial()
    // Espera hasta el próximo intento de lanzar el núcleo.
    property int _espera: K.FIRST_RETRY
    // Cambian solo cuando cambia algo que el núcleo tiene que saber. Hasta leer
    // config.json quedan vacíos: así no se manda lo de fábrica y enseguida lo real.
    readonly property string _paleta: Config.leido ? JSON.stringify(K.paletteRequest(Config.c, fondosDir, C.TH, Config.home)) : ""
    readonly property int _espacios: Config.leido ? Config.c.espacios : 0

    function send(obj) {
        // Si el núcleo no está corriendo, al arrancar recibe lo vigente.
        if (nucleo.running)
            nucleo.write(JSON.stringify(obj) + "\n");
    }

    function focusWorkspace(id) {
        send({ cmd: "focus_workspace", id: String(id) });
    }

    function outputFor(screenName) {
        return K.outputFor(outputs, screenName);
    }

    function _recibir(line) {
        const ev = K.parseLine(line);
        if (!ev)
            return;
        if (ev.ev === "error") {
            console.warn("smooty-core:", ev.msg);
            return;
        }
        const s = K.reduce(_estado, ev);
        const antes = _estado;
        _estado = s;
        // Solo se asigna lo que cambió, para no redibujar de más.
        for (const k of ["outputs", "windowTitle", "seeds", "colors"]) {
            if (s[k] !== antes[k])
                root[k] = s[k];
        }
    }

    on_PaletaChanged: {
        if (_paleta)
            send(JSON.parse(_paleta));
    }
    on_EspaciosChanged: {
        if (_espacios)
            send({ cmd: "workspace_count", n: _espacios });
    }

    Process {
        id: nucleo
        command: [Quickshell.env("SMOOTY_CORE") || "smooty-core", "serve"]
        running: true
        stdinEnabled: true
        stdout: SplitParser {
            onRead: line => root._recibir(line)
        }
        onStarted: {
            root._espera = K.FIRST_RETRY;
            // Si todavía no se leyó config.json, se manda al leerlo.
            if (!Config.leido)
                return;
            for (const cmd of K.startCommands(Config.c, root.fondosDir, C.TH, Config.home))
                root.send(cmd);
        }
        // También cubre el caso en que el binario no arranca (no hay `exited`).
        onRunningChanged: {
            if (!running)
                reintento.start();
        }
    }

    // Sin smooty-core instalado, cada vez espera más para no llenar el log.
    Timer {
        id: reintento
        interval: root._espera
        onTriggered: {
            root._espera = K.nextRetry(root._espera);
            nucleo.running = true;
        }
    }
}
