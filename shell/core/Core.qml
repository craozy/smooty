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
    // Etapa 4, para Ajustes: el último evento de cada trabajador del núcleo, sin `ev`.
    property var greeter: null
    property var caps: null
    property var display: K.initial().display
    property var compositorConfig: null
    property var binds: []
    property var keyboard: null
    property var themes: []
    property var zen: K.initial().zen
    property var nvim: K.initial().nvim
    property var ruido: K.initial().ruido
    property var wallpapers: K.initial().wallpapers

    // El núcleo avisa que se bloqueó la sesión, que se va a suspender o que se despertó:
    // `lock`, `sleep` o `wake`.
    signal logind(string event)
    // Arrancó el proceso del núcleo (también al volver a lanzarlo).
    signal started
    // Cada `error` del núcleo; `source` vacío si no es de ninguna fuente.
    signal failed(string source, string msg)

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
    // Pantalla: monitor → frecuencia variable pedida, desde que hay algo pendiente. Se guarda
    // al confirmar (el compositor solo dice si está prendida).
    property var _pedidos: ({})
    // "Conservar" esperando la respuesta del núcleo: los monitores tocados y cómo los mostró el
    // núcleo por última vez con el cambio pendiente. null: no se espera nada.
    property var _confirmando: null
    // Las claves del estado que se copian a las propiedades del mismo nombre.
    readonly property var _claves: ["outputs", "windowTitle", "seeds", "colors", "sys", "net", "brightness", "night", "weather", "clip", "rec", "greeter", "caps", "display", "compositorConfig", "binds", "keyboard", "themes", "zen", "nvim", "ruido", "wallpapers"]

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

    // Configuración del compositor: `settings` es lo que arma Gen; `force` la reemplaza aunque
    // tenga cambios de la persona (con copia).
    function writeConfig(settings, force) {
        send({ cmd: "write_config", settings: settings, force: !!force });
    }

    function captureBinds(on) {
        send({ cmd: "capture_binds", on: on });
    }

    function switchLayout() {
        send({ cmd: "switch_layout" });
    }

    // Pantalla: lo aplicado vuelve atrás solo si no se confirma.
    function queryDisplay() {
        send({ cmd: "display_query" });
    }

    function setDisplay(output, mode) {
        const pedidos = Object.assign({}, _pedidos);
        pedidos[output] = mode.vrr || "";
        _pedidos = pedidos;
        send({ cmd: "set_display", output: output, mode: mode });
    }

    // Lo pendiente se guarda en `pantallas` recién cuando el núcleo responde que lo conservó
    // (ver _pantalla): si ya había vuelto atrás, no se guarda nada.
    function confirmDisplay() {
        send({ cmd: "confirm_display" });
        if (display.pending === "")
            return;
        const nombres = Object.keys(_pedidos);
        if (nombres.indexOf(display.pending) < 0)
            nombres.push(display.pending);
        _confirmando = { nombres: nombres, pedidos: _pedidos, antes: display.outputs };
    }

    function revertDisplay() {
        send({ cmd: "revert_display" });
    }

    function screenPower(on) {
        send({ cmd: "screen_power", on: on });
    }

    // Temas para otras apps.
    function setThemes(apps, custom) {
        send({ cmd: "themes", apps: apps, custom: custom });
    }

    function themeLink(id) {
        send({ cmd: "theme_link", id: id });
    }

    // La contraseña va directo al núcleo: no se guarda.
    function zenInstall(password) {
        send({ cmd: "zen_install", password: password });
    }

    function nvimInstall(force) {
        send({ cmd: "nvim_install", force: force });
    }

    // Ya se bloqueó: el núcleo suelta el inhibidor y deja suspender.
    function sleepReady() {
        send({ cmd: "sleep_ready" });
    }

    function setRuido(on) {
        send({ cmd: "ruido", on: on });
    }

    function wallpaperDir(path) {
        send({ cmd: "wallpaper_dir", path: path });
    }

    // Pantalla de inicio: el aspecto, y "Entrar sin contraseña" (la contraseña no se guarda).
    function greeterSync(look) {
        send({ cmd: "greeter_sync", look: look });
    }

    function greeterAuto(on, user, session, password) {
        send({ cmd: "greeter_auto", on: on, user: user, session: session, password: password });
    }

    // Antes de que `ev` (un evento `display`) reemplace a `display`. El núcleo responde a
    // "Conservar" con los monitores y nada pendiente; pero si el plazo venció justo antes,
    // ese evento es el de su vuelta atrás. Por eso se guarda solo el monitor que quedó igual
    // a como estaba pendiente.
    function _pantalla(ev) {
        const c = _confirmando;
        if (c && ev.pending !== "") {
            // Lo que el núcleo mandó antes de recibir la confirmación: es lo pendiente.
            _confirmando = Object.assign({}, c, { antes: ev.outputs });
            return;
        }
        if (ev.pending !== "")
            return;
        if (c) {
            _confirmando = null;
            const forma = m => m ? JSON.stringify([m.mode.width, m.mode.height, m.mode.hz, m.scale, m.transform, m.vrr]) : "";
            let pantallas = Config.c.pantallas;
            for (const nombre of c.nombres) {
                const ahora = ev.outputs.find(o => o.name === nombre);
                const antes = c.antes.find(o => o.name === nombre);
                if (ahora && forma(ahora) === forma(antes))
                    pantallas = K.savedDisplays(pantallas, ahora, c.pedidos[nombre]);
            }
            if (pantallas !== Config.c.pantallas)
                Config.set("pantallas", pantallas);
        }
        // Se conservó o se volvió atrás: lo pedido ya no está pendiente.
        if (display.pending !== "")
            _pedidos = {};
    }

    function _recibir(line) {
        _espera = K.FIRST_RETRY;
        const ev = K.parseLine(line);
        if (!ev)
            return;
        if (ev.ev === "error") {
            console.warn("smooty-core:", ev.msg);
            failed(ev.source || "", ev.msg);
            // "Conservar" sin respuesta de la pantalla (por ejemplo, ya no había nada
            // pendiente): no se guarda y se vuelve a leer cómo quedó.
            if (ev.source === "display" && _confirmando) {
                _confirmando = null;
                queryDisplay();
            }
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
        if (ev.ev === "display")
            _pantalla(ev);
        if (ev.ev === "logind") {
            logind(ev.event);
            return;
        }
        const s = K.reduce(_estado, ev);
        const antes = _estado;
        _estado = s;
        // Solo se asigna lo que cambió, para no redibujar de más.
        for (const k of _claves) {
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
            if (Config.leido) {
                for (const cmd of K.startCommands(Config.c, root.fondosDir, C.TH, Config.home, root.compositor))
                    root.send(cmd);
            }
            root.started();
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
