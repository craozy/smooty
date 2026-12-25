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
    property string windowApp: ""
    property var seeds: []
    // Colores del último evento `palette`; los usa Theme.
    property var colors: K.initial().colors
    // Los mismos en modo oscuro, para lo que va sobre el notch negro.
    property var dark: K.initial().dark
    // El radio de las ventanas del compositor, en px; -1 si no lo dice.
    property int rounding: -1
    // Vista previa de otro fondo y los colores de cada imagen; los pide `shell/wallpapers`.
    property var preview: null
    property var imageSeeds: ({})
    // Los colores que se ven: los de la vista previa mientras hay una.
    readonly property var look: _mirando && preview ? preview : { colors: colors, dark: dark }
    // Se está viendo cómo quedaría otro fondo.
    property bool _mirando: false
    // Se eligió ese fondo: la vista previa sigue hasta que llegue su paleta.
    property bool _esperando: false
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
    property var cursor: K.initial().cursor
    property var ruido: K.initial().ruido
    property var wallpapers: K.initial().wallpapers
    // Fondos de la web: lo de cada fuente, cada bajada (por `fuente:id`) y los bajados en esta
    // sesión. Ver core.js.
    property var web: K.initial().web
    property var webDl: K.initial().webDl
    property var webNew: K.initial().webNew
    // `fuente:id` del último resultado que se tocó.
    property string webLast: ""
    // Ese resultado todavía baja y se va a poner de fondo al terminar.
    readonly property bool webPending: _eleccion !== null

    // El núcleo avisa que se bloqueó la sesión, que se va a suspender o que se despertó:
    // `lock`, `sleep` o `wake`.
    signal logind(string event)
    // Arrancó el proceso del núcleo (también al volver a lanzarlo).
    signal started
    // Hay que poner de fondo `path`, un fondo de la web que se tocó en el monitor `screen`, en
    // `point` ({x, y}; null si ya no está la miniatura). Lo pone Ctl: Core no lo usa, porque Ctl
    // usa a Core y los dos quedarían en un ciclo.
    signal webChosen(string screen, var point, string path)
    // Se tocó un fondo de la web para ponerlo (ya esté en la carpeta o todavía baje).
    signal webPicked
    // Cada `error` del núcleo; `source` vacío si no es de ninguna fuente.
    signal failed(string source, string msg)
    // El último error de cada fuente ({source: msg}), para que la sección lo muestre al abrirse
    // aunque haya llegado con ella cerrada (S4-R10). Se borra con el próximo pedido de ese tipo
    // (K.errorSource) o al cerrar el aviso (clearError).
    property var errores: ({})

    // Carpeta de los fondos incluidos, terminada en `/`.
    readonly property string fondosDir: K.localPath(Qt.resolvedUrl("../assets/fondos/"))

    property var _estado: K.initial()
    // El `id` de la última búsqueda de fondos en la web.
    property int _webId: 0
    // El último resultado que se tocó y todavía baja: {key, screen, punto}; `punto` es null si ya
    // no está su miniatura. Al terminar se pone de fondo; uno anterior, no.
    property var _eleccion: null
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
    // Las claves del estado que se copian a las propiedades del mismo nombre.
    readonly property var _claves: ["outputs", "windowTitle", "windowApp", "seeds", "colors", "dark", "rounding", "preview", "imageSeeds", "sys", "net", "brightness", "night", "weather", "clip", "rec", "greeter", "caps", "display", "compositorConfig", "binds", "keyboard", "themes", "zen", "nvim", "cursor", "ruido", "wallpapers", "web", "webDl", "webNew"]

    // Devuelve si se mandó. Si el núcleo no está corriendo, al arrancar recibe lo vigente.
    function send(obj) {
        if (!nucleo.running)
            return false;
        nucleo.write(JSON.stringify(obj) + "\n");
        clearError(K.errorSource(obj.cmd));
        return true;
    }

    function clearError(source) {
        errores = K.withoutError(errores, source);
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
        send({ cmd: "set_display", output: output, mode: mode });
    }

    // Lo pendiente se guarda en `pantallas` recién cuando el núcleo responde que lo conservó
    // (ver _pantalla): si ya había vuelto atrás, no se guarda nada.
    function confirmDisplay() {
        send({ cmd: "confirm_display" });
    }

    function revertDisplay() {
        send({ cmd: "revert_display" });
    }

    function screenPower(on) {
        send({ cmd: "screen_power", on: on });
    }

    // Temas para otras apps.
    function setThemes(apps, custom, terminal) {
        send({ cmd: "themes", apps: apps, custom: custom, terminal: terminal });
    }

    // Un pedido de `K.cursorRequest`.
    function setCursor(request) {
        send(request);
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

    // Muestra en toda la shell los colores del pedido de paleta `request`, sin aplicarlos.
    function showPreview(request) {
        _esperando = false;
        // Hasta que llegue la respuesta quedan los de ahora, no los de una vista previa vieja.
        if (!_mirando) {
            _estado = Object.assign({}, _estado, { preview: null });
            preview = null;
        }
        _mirando = send(Object.assign({}, request, { cmd: "preview" }));
    }

    // Vuelve a los colores de siempre. Con `wait`, recién cuando lleguen los del fondo que se
    // acaba de elegir, para no pasar por los de antes.
    function endPreview(wait) {
        _esperando = wait === true && _mirando;
        if (!_esperando)
            _mirando = false;
    }

    // Pide los colores de estas imágenes: llegan de a uno a `imageSeeds`.
    function askSeeds(paths) {
        send({ cmd: "image_seeds", paths: paths });
    }

    function wallpaperDir(path) {
        send({ cmd: "wallpaper_dir", path: path });
    }

    // Busca fondos en la web: `request` es el de `webwall.js`. Cada búsqueda lleva un `id` nuevo, y
    // lo que llegue de una anterior no pisa esta. Sin núcleo, esas fuentes dan error.
    function webSearch(request) {
        const id = ++_webId;
        _setWeb({ web: K.webSearching(_estado.web, id, request.sources, request.page) });
        if (send(Object.assign({ cmd: "web_search", id: id }, request)))
            return;
        for (const source of request.sources)
            _recibir(JSON.stringify({ ev: "web_results", id: id, source: source, page: request.page, items: [], more: false, error: I18n.t("El núcleo de Smooty no está corriendo.") }));
    }

    // Baja un resultado de `webSearch` a la carpeta de fondos.
    function webDownload(item) {
        _setWeb({ webDl: K.webDownloading(_estado.webDl, item) });
        if (!send({ cmd: "web_download", source: item.source, id: item.id, full: item.full, ext: item.ext }))
            _recibir(JSON.stringify({ ev: "web_download", source: item.source, id: item.id, state: "error", progress: 0, path: "", msg: I18n.t("El núcleo de Smooty no está corriendo.") }));
    }

    // Pone de fondo un resultado de `webSearch` que se tocó en el monitor `screen`, en `punto`: si
    // ya está en la carpeta (`path`), enseguida; si no, cuando termina de bajar, y solo si sigue
    // siendo el último que se tocó. `owner` es lo que muestra la miniatura (Ajustes o el
    // selector): si se cierra, el fondo crece desde el centro del monitor.
    function webPick(item, path, screen, punto, owner) {
        const key = item.source + ":" + item.id;
        webLast = key;
        webPicked();
        if (path !== "") {
            _eleccion = null;
            webChosen(screen, punto, path);
            return;
        }
        _eleccion = { key: key, screen: screen, punto: punto ? { x: punto.x, y: punto.y } : null, owner: owner || null };
        const d = webDl[key];
        if (!d || d.state !== "bajando")
            webDownload(item);
    }

    // Se eligió otro fondo por otro camino: la bajada pendiente ya no se pone al terminar.
    function webDropPick() {
        _eleccion = null;
    }

    // Se cerró `owner`, lo que mostraba la miniatura.
    function webForgetPoint(owner) {
        if (_eleccion && _eleccion.owner === owner)
            _eleccion = Object.assign({}, _eleccion, { punto: null, owner: null });
    }

    function _webBajada(ev) {
        const e = _eleccion;
        if (!e || e.key !== ev.source + ":" + ev.id || ev.state === "bajando")
            return;
        _eleccion = null;
        if (ev.state === "listo" && ev.path)
            webChosen(e.screen, e.punto, ev.path);
    }

    function _webCortado() {
        const s = K.webAbort(_estado, I18n.t("Se reinició el núcleo de Smooty. Probá de nuevo."));
        if (s === _estado)
            return;
        _eleccion = null;
        _setWeb({ web: s.web, webDl: s.webDl });
    }

    function _setWeb(cambios) {
        _estado = Object.assign({}, _estado, cambios);
        for (const k in cambios)
            root[k] = _estado[k];
    }

    // Pantalla de inicio: el aspecto, y "Entrar sin contraseña" (la contraseña no se guarda).
    function greeterSync(look) {
        send({ cmd: "greeter_sync", look: look });
    }

    // Devuelve si se mandó (con el núcleo caído, no).
    function greeterAuto(on, user, session, password) {
        return send({ cmd: "greeter_auto", on: on, user: user, session: session, password: password });
    }

    // El núcleo responde a "Conservar" nombrando en `confirmed` los monitores que conservó,
    // con su estado en `outputs` (la frecuencia variable dice "juego" si es la elegida, aunque
    // el compositor la dé apagada; también después de reiniciar el núcleo, que la toma de
    // `pantallas`). Solo esos se guardan: una vuelta atrás, un error o cualquier otra respuesta
    // traen `confirmed` vacío.
    function _pantalla(ev) {
        let pantallas = Config.c.pantallas;
        for (const nombre of ev.confirmed || []) {
            const m = (ev.outputs || []).find(o => o.name === nombre);
            if (m)
                pantallas = K.savedDisplays(pantallas, m, "");
        }
        if (pantallas !== Config.c.pantallas)
            Config.set("pantallas", pantallas);
    }

    function _recibir(line) {
        _espera = K.FIRST_RETRY;
        const ev = K.parseLine(line);
        if (!ev)
            return;
        if (ev.ev === "error") {
            console.warn("smooty-core:", ev.msg);
            errores = K.withError(errores, ev.source || "", ev.msg);
            failed(ev.source || "", ev.msg);
            if (ev.source === "palette" && _esperando)
                endPreview();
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
        if (ev.ev === "palette" && _esperando)
            endPreview();
        if (ev.ev === "web_download")
            _webBajada(ev);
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
            // Lo que se le pidió al núcleo anterior ya no va a llegar: queda con error.
            root._webCortado();
            // Las fuentes que se miran no dependen de config.json.
            for (const cmd of K.watchCommands(root._vistas))
                root.send(cmd);
            // Si todavía no se leyó config.json, se manda al leerlo.
            if (Config.leido) {
                for (const cmd of K.startCommands(Config.c, root.fondosDir, C.TH, Config.home, root.compositor, I18n.lang))
                    root.send(cmd);
            }
            root.started();
        }
        // `sh` sale con 127 si no encuentra el núcleo y con 126 si no lo puede ejecutar.
        onExited: code => {
            root.endPreview();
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
