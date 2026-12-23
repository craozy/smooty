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
    // Uso del sistema, red, brillo, luz cálida y clima: el último evento de cada uno, sin `ev`.
    property var sys: null
    property var net: K.initial().net
    property var brightness: K.initial().brightness
    property var night: K.initial().night
    property var weather: null
    // Historial del portapapeles (solo mientras se mira) y estado de la grabación.
    property var clip: null
    property var rec: K.initial().rec

    // Carpeta de los fondos incluidos, terminada en `/`.
    readonly property string fondosDir: K.localPath(Qt.resolvedUrl("../assets/fondos/"))

    property var _estado: K.initial()
    // Espera hasta el próximo intento de lanzar el núcleo. Vuelve a la primera cuando el
    // núcleo dice algo: `sh` arranca siempre, aunque no esté smooty-core.
    property int _espera: K.FIRST_RETRY
    // Cambian solo cuando cambia algo que el núcleo tiene que saber. Hasta leer
    // config.json quedan vacíos: así no se manda lo de fábrica y enseguida lo real.
    readonly property string _paleta: Config.leido ? JSON.stringify(K.paletteRequest(Config.c, fondosDir, C.TH, Config.home)) : ""
    readonly property int _espacios: Config.leido ? Config.c.espacios : 0
    readonly property string _noche: Config.leido ? JSON.stringify(K.nightRequest(Config.c)) : ""
    // Cuántos miran cada fuente del núcleo (`sys`, `net`, `brightness`).
    property var _vistas: ({})
    // Llegó un error de la luz cálida y todavía ningún evento `night`.
    property bool _fallo: false

    // Devuelve si se mandó. Si el núcleo no está corriendo, al arrancar recibe lo vigente.
    function send(obj) {
        if (!nucleo.running)
            return false;
        nucleo.write(JSON.stringify(obj) + "\n");
        return true;
    }

    function focusWorkspace(id) {
        send({ cmd: "focus_workspace", id: String(id) });
    }

    function outputFor(screenName) {
        return K.outputFor(outputs, screenName);
    }

    // Las fuentes del núcleo corren solo mientras alguien las mira: cada watch() lleva su unwatch().
    function watch(source) {
        _mirar(source, 1);
    }

    function unwatch(source) {
        _mirar(source, -1);
    }

    function _mirar(source, delta) {
        const r = K.watchStep(_vistas, source, delta);
        _vistas = r.counts;
        if (r.cmd)
            send(r.cmd);
    }

    // El valor nuevo se ve enseguida, sin esperar al núcleo.
    function setBrightness(p) {
        const percent = Math.round(Math.max(0, Math.min(100, p)));
        send({ cmd: "set_brightness", percent: percent });
        brightness = Object.assign({}, brightness, { percent: percent });
    }

    function wifiRadio(on) {
        send({ cmd: "wifi_radio", on: on });
    }

    function wifiConnect(ssid, password) {
        send({ cmd: "wifi_connect", ssid: ssid, password: password ? password : null });
    }

    function wifiDisconnect() {
        send({ cmd: "wifi_disconnect" });
    }

    // Sin ciudad no se consulta.
    function refreshWeather() {
        const r = K.weatherRequest(Config.c);
        if (r)
            send(r);
    }

    // Portapapeles: `pinned` dice si `id` es un fijado o una entrada del historial.
    function clipCopy(id, pinned) {
        send({ cmd: "clip_copy", id: id, pinned: pinned });
    }

    function clipDelete(id, pinned) {
        send({ cmd: "clip_delete", id: id, pinned: pinned });
    }

    function clipPin(id, pinned) {
        send({ cmd: "clip_pin", id: id, pinned: pinned });
    }

    // Empieza o para la grabación del monitor `output` en el archivo `path`. Devuelve si el
    // pedido salió.
    function record(on, output, path) {
        return send({ cmd: "rec", on: on, output: output, path: path });
    }

    function _recibir(line) {
        _espera = K.FIRST_RETRY;
        const ev = K.parseLine(line);
        if (!ev)
            return;
        if (ev.ev === "error") {
            console.warn("smooty-core:", ev.msg);
            // Los de la luz cálida nombran su programa o a ella (sys/night.rs y serve.rs).
            if (/wlsunset|hyprsunset|la luz cálida/.test(ev.msg))
                _fallo = true;
            return;
        }
        // Si la luz cálida falló, el ajuste vuelve a apagado. Sin un error antes, un `off`
        // con el ajuste prendido es la respuesta a un pedido anterior.
        if (ev.ev === "night") {
            if (_fallo && !ev.on && Config.c.night === 1)
                Config.set("night", 0);
            _fallo = false;
        }
        const s = K.reduce(_estado, ev);
        const antes = _estado;
        _estado = s;
        // Solo se asigna lo que cambió, para no redibujar de más.
        for (const k of ["outputs", "windowTitle", "seeds", "colors", "sys", "net", "brightness", "night", "weather", "clip", "rec"]) {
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
    on_NocheChanged: {
        if (_noche)
            send(JSON.parse(_noche));
    }

    Process {
        id: nucleo
        // A través de `sh`, para que al cerrar o recargar la shell el núcleo cierre bien lo suyo.
        command: K.coreCommand(Quickshell.env("SMOOTY_CORE"))
        running: true
        stdinEnabled: true
        stdout: SplitParser {
            onRead: line => root._recibir(line)
        }
        onStarted: {
            // Las fuentes que se miran no dependen de config.json.
            for (const cmd of K.watchCommands(root._vistas))
                root.send(cmd);
            // Si todavía no se leyó config.json, se manda al leerlo.
            if (!Config.leido)
                return;
            for (const cmd of K.startCommands(Config.c, root.fondosDir, C.TH, Config.home))
                root.send(cmd);
        }
        // `sh` sale con 127 si no encuentra el núcleo y con 126 si no lo puede ejecutar.
        onExited: code => {
            if (code === 127)
                console.warn("no se encontró smooty-core (PATH o SMOOTY_CORE)");
            else if (code === 126)
                console.warn("no se puede ejecutar smooty-core (¿SMOOTY_CORE sin permiso de ejecución?)");
        }
        // Al terminar, y también si ni `sh` arranca (no hay `exited`), se reintenta.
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
