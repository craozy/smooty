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
    // Inteligencia artificial (ver ia.js y core.js): el último `ai_status`, cada clave guardada
    // ({saved, last4, error}: la clave nunca vuelve entera) y la última prueba de cada motor.
    property var ai: K.initial().ai
    property var aiKeys: K.initial().aiKeys
    property var aiTests: K.initial().aiTests
    // El ayudante de AUR que hay: 'paru', 'yay' o '' (ninguno).
    property string pkgHelper: K.initial().pkgHelper
    // Hay una instalación o una actualización que todavía no terminó: una a la vez.
    readonly property bool pkgBusy: _pkgInst !== 0
    // Tanda 3: la última lista de actualizaciones (ver `withUpdates` en core.js) y la última
    // muestra de la velocidad de internet; null hasta que llegan.
    property var upd: K.initial().upd
    property var netSpeed: K.initial().netSpeed
    // Tanda 4: las ventanas abiertas ({id, app, title, workspace, output, focused, fullscreen,
    // used}) y el perfil de energía ({current, available, error}; null hasta que llega).
    property var windows: K.initial().windows
    property var power: K.initial().power
    // Alguien mira la velocidad de internet (ver `netWatch`): el núcleo la mide.
    readonly property bool netWatching: _netVistas > 0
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
    // Lo que contesta la IA al pedido `id` de `aiAsk`: pedazos del texto mientras llega, y al
    // final el texto completo, el motor que respondió ('local', 'nube' o 'ninguno') y el error.
    // Cada pedido termina siempre con un `aiDone`: si el núcleo no está o se reinicia, sin motor
    // (vacío) y con el error.
    signal aiDelta(int id, string text)
    signal aiDone(int id, string engine, string text, string error)
    // Cómo va una imagen de `aiImage` y el dictado: el evento del núcleo, sin cambios.
    signal aiImaged(var ev)
    signal dictated(var ev)
    // El texto entero de una entrada del portapapeles (`clipText`): el evento, sin cambios.
    signal clipTexted(var ev)
    // Paquetes: cada `pkg_results`, `pkg_pkgbuild`, `pkg_state` y `pkg_out`, sin cambios. Lo
    // pedido termina siempre: si el núcleo no está o se reinicia, con error (ver `_pkgCortado`).
    signal pkg(var ev)
    // El último error de cada fuente ({source: msg}), para que la sección lo muestre al abrirse
    // aunque haya llegado con ella cerrada (S4-R10). Se borra con el próximo pedido de ese tipo
    // (K.errorSource) o al cerrar el aviso (clearError).
    property var errores: ({})

    // Carpeta de los fondos incluidos, terminada en `/`.
    readonly property string fondosDir: K.localPath(Qt.resolvedUrl("../assets/fondos/"))

    property var _estado: K.initial()
    // El `id` de la última búsqueda de fondos en la web.
    property int _webId: 0
    // El `id` del último pedido a la IA, y los que esperan su `ai_done` (id → true).
    property int _aiId: 0
    property var _aiPend: ({})
    // Las imágenes de `aiImage` que todavía no terminaron (id → true) y si se está dictando: si
    // el núcleo se reinicia, terminan con error.
    property var _imgPend: ({})
    // Los textos del portapapeles pedidos a `clipText` que todavía no llegaron ("[id,pinned]").
    property var _clipPend: ({})
    property bool _dictando: false
    // Paquetes: el `id` del último pedido, la búsqueda que espera resultados ({id, falta:
    // [orígenes]}), la instalación que no terminó (su `id`, 0 si ninguna) y el PKGBUILD pedido.
    property int _pkgId: 0
    property var _pkgBusca: null
    property int _pkgInst: 0
    // Ya llegó algún estado de esa instalación: el núcleo leyó el pedido.
    property bool _pkgInstOido: false
    // Esa es una actualización del sistema (`updRun`), no un paquete.
    property bool _pkgUpd: false
    // Cuántos miran la velocidad de internet (la isla en cada barra y el panel): la única cuenta.
    property int _netVistas: 0
    property string _pkgPkgb: ""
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
    readonly property var _claves: ["outputs", "windowTitle", "windowApp", "seeds", "colors", "dark", "rounding", "preview", "imageSeeds", "sys", "net", "brightness", "night", "weather", "clip", "rec", "greeter", "caps", "display", "compositorConfig", "binds", "keyboard", "themes", "zen", "nvim", "cursor", "ruido", "wallpapers", "web", "webDl", "webNew", "ai", "aiKeys", "aiTests", "pkgHelper", "upd", "netSpeed", "windows", "power"]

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

    // Enfoca la ventana `id` (de `windows`), cambiando de escritorio si hace falta. Devuelve si
    // se mandó.
    function focusWindow(id) {
        return send({ cmd: "focus_window", id: String(id) });
    }

    function closeWindow(id) {
        return send({ cmd: "close_window", id: String(id) });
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

    // 'power-saver', 'balanced' o 'performance'; el núcleo contesta con `power_profile`.
    function setPowerProfile(profile) {
        send({ cmd: "power_profile", set: profile });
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

    // Pide el texto entero de una entrada (la lista trae una vista de 100 letras); contesta
    // `clipTexted`. Sin núcleo, enseguida y con el error.
    function clipText(id, pinned) {
        _clipPend = Object.assign({}, _clipPend, { [JSON.stringify([id, pinned])]: true });
        if (!send({ cmd: "clip_text", id: id, pinned: pinned }))
            Qt.callLater(_clipTextoFin, id, pinned, I18n.t("El núcleo de Smooty no está corriendo."));
    }

    // El texto pedido a `clipText` no va a llegar: termina con el error `msg`.
    function _clipTextoFin(id, pinned, msg) {
        _clipTexto({ ev: "clip_text", id: id, pinned: pinned, text: "", error: msg });
    }

    function _clipTexto(ev) {
        const k = JSON.stringify([ev.id, ev.pinned]);
        if (!_clipPend[k])
            return;
        const p = Object.assign({}, _clipPend);
        delete p[k];
        _clipPend = p;
        clipTexted(ev);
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
        _setEstado({ web: K.webSearching(_estado.web, id, request.sources, request.page) });
        if (send(Object.assign({ cmd: "web_search", id: id }, request)))
            return;
        for (const source of request.sources)
            _recibir(JSON.stringify({ ev: "web_results", id: id, source: source, page: request.page, items: [], more: false, error: I18n.t("El núcleo de Smooty no está corriendo.") }));
    }

    // Baja un resultado de `webSearch` a la carpeta de fondos.
    function webDownload(item) {
        _setEstado({ webDl: K.webDownloading(_estado.webDl, item) });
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
        _setEstado({ web: s.web, webDl: s.webDl });
    }

    // Cambia esas claves del estado y sus propiedades.
    function _setEstado(cambios) {
        _estado = Object.assign({}, _estado, cambios);
        for (const k in cambios)
            root[k] = _estado[k];
    }

    // ---------- inteligencia artificial ----------

    // Le pide algo a la IA (`task`: chat, clip, avisos, captura, paleta o cmd; `messages`:
    // [{role, text, image}]). Devuelve el `id` de las señales `aiDelta` y `aiDone`. Sin núcleo,
    // termina enseguida, sin motor y con el error.
    function aiAsk(task, messages, system, json) {
        const id = ++_aiId;
        _aiPend = Object.assign({}, _aiPend, { [id]: true });
        if (!send(K.aiAskRequest(id, task, messages, system, json)))
            Qt.callLater(_aiFin, id, I18n.t("El núcleo de Smooty no está corriendo."));
        return id;
    }

    // Ya no interesa la respuesta de `id`: no llega nada más de él.
    function aiCancel(id) {
        if (!_aiPend[id])
            return;
        _aiSoltar(id);
        send({ cmd: "ai_cancel", id: id });
    }

    function aiStatus() {
        send({ cmd: "ai_status" });
    }

    // Guarda la clave de `provider` en el llavero (vacía: la borra). No se guarda en ningún otro
    // lado: vuelve solo si se guardó y cómo termina.
    function aiKey(provider, key) {
        if (!send({ cmd: "ai_key", provider: provider, key: key }))
            _setEstado({ aiKeys: Object.assign({}, aiKeys, { [provider]: Object.assign({ saved: false, last4: "" }, aiKeys[provider], { error: I18n.t("El núcleo de Smooty no está corriendo.") }) }) });
    }

    // Prueba un motor: 'local' o 'nube'.
    function aiTest(engine) {
        _setEstado({ aiTests: K.aiTesting(_estado.aiTests, engine) });
        if (!send({ cmd: "ai_test", engine: engine }))
            _recibir(JSON.stringify({ ev: "ai_test", engine: engine, ok: false, ms: 0, error: I18n.t("El núcleo de Smooty no está corriendo.") }));
    }

    // Crea `n` fondos de `w` × `h` con la descripción `prompt`; avisa con `aiImaged`. Sin núcleo
    // (o si se reinicia), termina con error.
    function aiImage(prompt, w, h, n) {
        const id = ++_aiId;
        _imgPend = Object.assign({}, _imgPend, { [id]: true });
        if (!send({ cmd: "ai_image", id: id, prompt: prompt, w: w, h: h, n: n }))
            Qt.callLater(_imgFin, id, I18n.t("El núcleo de Smooty no está corriendo."));
        return id;
    }

    // Empieza a escuchar, o termina y pasa a texto; avisa con `dictated`. Sin núcleo (o si se
    // reinicia mientras dicta), termina con error.
    function dictate(on) {
        _dictando = on;
        if (!send({ cmd: "dictate", on: on }))
            Qt.callLater(_dictadoFin, I18n.t("El núcleo de Smooty no está corriendo."));
    }

    // Ya no interesan las imágenes de `aiImage` con ese `id`: no llega nada más de ellas.
    function aiImageCancel(id) {
        if (!_imgPend[id])
            return;
        const p = Object.assign({}, _imgPend);
        delete p[id];
        _imgPend = p;
        send({ cmd: "ai_cancel", id: id });
    }

    function _imgFin(id, msg) {
        if (!_imgPend[id])
            return;
        const p = Object.assign({}, _imgPend);
        delete p[id];
        _imgPend = p;
        aiImaged({ ev: "ai_image", id: id, state: "error", paths: [], error: msg });
    }

    function _dictadoFin(msg) {
        _dictando = false;
        dictated({ ev: "dictate", state: "error", level: 0, text: "", error: msg });
    }

    function _aiSoltar(id) {
        const p = Object.assign({}, _aiPend);
        delete p[id];
        _aiPend = p;
    }

    // El pedido `id` termina sin respuesta, con el error `msg`.
    function _aiFin(id, msg) {
        if (!_aiPend[id])
            return;
        _aiSoltar(id);
        aiDone(id, "", "", msg);
    }

    // El núcleo se reinició: lo que esperaba respuesta ya no la va a tener.
    function _aiCortado() {
        const msg = I18n.t("Se reinició el núcleo de Smooty. Probá de nuevo.");
        for (const id in _aiPend)
            _aiFin(Number(id), msg);
        for (const id in _imgPend)
            _imgFin(Number(id), msg);
        if (_dictando)
            _dictadoFin(msg);
        for (const k in _clipPend) {
            const [id, pinned] = JSON.parse(k);
            _clipTextoFin(id, pinned, msg);
        }
        const t = _estado.aiTests;
        for (const e in t) {
            if (t[e].busy)
                _recibir(JSON.stringify({ ev: "ai_test", engine: e, ok: false, ms: 0, error: I18n.t("Se reinició el núcleo de Smooty. Probá de nuevo.") }));
        }
    }

    function _aiEvento(ev) {
        switch (ev.ev) {
        case "ai_delta":
            if (_aiPend[ev.id])
                aiDelta(ev.id, ev.text || "");
            return true;
        case "ai_done":
            if (_aiPend[ev.id]) {
                _aiSoltar(ev.id);
                aiDone(ev.id, ev.engine || "ninguno", ev.text || "", ev.error || "");
            }
            return true;
        case "ai_image":
            if (ev.state !== "generando" && _imgPend[ev.id]) {
                const p = Object.assign({}, _imgPend);
                delete p[ev.id];
                _imgPend = p;
            }
            aiImaged(ev);
            return true;
        case "dictate":
            // Terminado (listo o con error) ya no se está dictando.
            if (ev.state === "listo" || ev.state === "error")
                _dictando = false;
            dictated(ev);
            return true;
        }
        return false;
    }

    // ---------- paquetes ----------

    // Busca `q` en los repos oficiales y en AUR: los resultados llegan por `pkg` con el `id` que
    // devuelve, primero los oficiales.
    function pkgSearch(q) {
        const id = ++_pkgId;
        _pkgBusca = { id: id, falta: ["repo", "aur"] };
        if (!send({ cmd: "pkg_search", id: id, q: q }))
            Qt.callLater(_pkgBuscaFin, id, I18n.t("El núcleo de Smooty no está corriendo."));
        return id;
    }

    function pkgPkgbuild(name) {
        _pkgPkgb = name;
        if (!send({ cmd: "pkg_pkgbuild", name: name }))
            Qt.callLater(_pkgPkgbFin, name, I18n.t("El núcleo de Smooty no está corriendo."));
    }

    // Vuelve a preguntar qué ayudante de AUR hay (llega a `pkgHelper`): paru o yay se pueden
    // instalar sin reiniciar.
    function pkgHelperCheck() {
        send({ cmd: "pkg_helper" });
    }

    // Instala `name` (`origin`: 'repo' o 'aur'). La contraseña va directo al núcleo: no se guarda.
    function pkgInstall(name, origin, password) {
        const id = ++_pkgId;
        _pkgInst = id;
        _pkgInstOido = false;
        _pkgUpd = false;
        if (!send({ cmd: "pkg_install", id: id, name: name, origin: origin, password: password }))
            Qt.callLater(_pkgInstFin, id, I18n.t("El núcleo de Smooty no está corriendo."));
        return id;
    }

    // ---------- actualizaciones y velocidad de internet ----------

    // Revisa ya si hay actualizaciones: la lista llega a `upd`. Devuelve si se pidió.
    function updCheck() {
        return send({ cmd: "upd_check" });
    }

    // Actualiza todo el sistema. Sigue como una instalación de Paquetes (los mismos `pkg_state` y
    // `pkg_out` por `pkg`, con el `id` que devuelve, y una a la vez). La contraseña va directo al
    // núcleo: no se guarda. `aur`: si la tarjeta que se confirmó incluía lo de AUR (si no, el
    // núcleo no lo corre).
    function updRun(password, aur) {
        const id = ++_pkgId;
        _pkgInst = id;
        _pkgInstOido = false;
        _pkgUpd = true;
        if (!send({ cmd: "upd_run", id: id, password: password, aur: !!aur }))
            Qt.callLater(_pkgInstFin, id, I18n.t("El núcleo de Smooty no está corriendo."));
        return id;
    }

    // La velocidad de internet se mide solo mientras alguien la mira (`on`); cada netWatch(true)
    // lleva su netWatch(false). Las muestras llegan a `netSpeed`.
    function netWatch(on) {
        const r = K.netWatchStep(_netVistas, on ? 1 : -1);
        _netVistas = r.count;
        if (r.cmd)
            send(r.cmd);
    }

    // Los orígenes de la búsqueda `id` que no llegaron terminan vacíos y con el error `msg`.
    function _pkgBuscaFin(id, msg) {
        const b = _pkgBusca;
        if (!b || b.id !== id)
            return;
        for (const origin of b.falta)
            _pkgEvento({ ev: "pkg_results", id: id, origin: origin, items: [], error: msg });
    }

    function _pkgPkgbFin(name, msg) {
        if (_pkgPkgb === name)
            _pkgEvento({ ev: "pkg_pkgbuild", name: name, text: "", error: msg });
    }

    function _pkgInstFin(id, msg) {
        if (_pkgInst === id)
            _pkgEvento({ ev: "pkg_state", id: id, state: "error", phase: "", pct: 0, error: msg, apps: [] });
    }

    // El núcleo se reinició: lo que esperaba ya no llega. Una instalación a medias no se sabe cómo
    // terminó.
    function _pkgCortado() {
        const msg = I18n.t("Se reinició el núcleo de Smooty. Probá de nuevo.");
        if (_pkgBusca)
            _pkgBuscaFin(_pkgBusca.id, msg);
        if (_pkgPkgb)
            _pkgPkgbFin(_pkgPkgb, msg);
        if (_pkgInst)
            _pkgInstFin(_pkgInst, _pkgUpd ? I18n.t("Se reinició el núcleo de Smooty y no se sabe cómo terminó la actualización.")
                : I18n.t("Se reinició el núcleo de Smooty y no se sabe cómo terminó la instalación."));
    }

    // Solo pasa lo que se espera: lo de una búsqueda vieja, un PKGBUILD que ya no se pide o una
    // instalación que ya terminó (también la que se dio por terminada al reiniciarse) no llega.
    function _pkgEvento(ev) {
        switch (ev.ev) {
        case "pkg_results": {
            const b = _pkgBusca;
            if (!b || b.id !== ev.id || b.falta.indexOf(ev.origin) < 0)
                return true;
            const falta = b.falta.filter(o => o !== ev.origin);
            _pkgBusca = falta.length ? { id: b.id, falta: falta } : null;
            break;
        }
        case "pkg_pkgbuild":
            if (_pkgPkgb !== ev.name)
                return true;
            _pkgPkgb = "";
            break;
        case "pkg_state":
            if (_pkgInst !== ev.id)
                return true;
            _pkgInstOido = true;
            if (["ok", "error", "mal"].indexOf(ev.state) >= 0)
                _pkgInst = 0;
            break;
        case "pkg_out":
            if (_pkgInst !== ev.id)
                return true;
            break;
        default:
            return false;
        }
        pkg(ev);
        return true;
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
            // Un pedido que el núcleo no pudo leer (no dice cuál) con una instalación de la que
            // no llegó nada: es ella, y si no termina queda probando la contraseña para siempre.
            if (!ev.source && /^pedido inválido/.test(ev.msg) && _pkgInst && !_pkgInstOido)
                _pkgInstFin(_pkgInst, _pkgUpd ? I18n.t("El núcleo de Smooty no entendió el pedido de actualización.")
                    : I18n.t("El núcleo de Smooty no entendió el pedido de instalación."));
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
        if (_aiEvento(ev) || _pkgEvento(ev))
            return;
        if (ev.ev === "clip_text") {
            _clipTexto(ev);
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
            root._aiCortado();
            root._pkgCortado();
            // Las fuentes que se miran no dependen de config.json.
            for (const cmd of K.watchCommands(root._vistas))
                root.send(cmd);
            if (root._netVistas > 0)
                root.send({ cmd: "net_watch", on: true });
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
