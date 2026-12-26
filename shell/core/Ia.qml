pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Pipewire
import "ia.js" as A
import "iaf.js" as F
import "core.js" as K
import "apps.js" as Ap
import "rotacion.js" as R
import "../panels/launcher.js" as L
import "../panels/tools.js" as T
import "../wallpapers/wallpapers.js" as W

// El asistente de la isla: la conversación (en memoria, solo durante la sesión), las órdenes que
// entienden las reglas de ia.js y lo que la shell hace por él, con Deshacer. Nunca corre un
// comando libre: solo las acciones de `A.ACCIONES`.
Singleton {
    id: root

    readonly property var ia: Config.c.ia
    readonly property bool on: ia.funciones.asistente === 1
    // Icon.qml pide Qt ≥ 6.7; con menos, lo de la IA va sin íconos.
    readonly property bool iconos: Qt.createComponent("../bar/Icon.qml").status === Component.Ready

    // La conversación. Cada mensaje: `r` ('yo' o 'ia'), `t` (lo escrito), `img` (la captura
    // adjunta, o vacío), `st` (de la IA:
    // 'think', 'stream' o 'done'), `e` (el motor: 'local', 'nube' o 'none'; 'reglas' si lo
    // entendió la shell sin modelo), `out` (la respuesta) y su tarjeta: `card` ('' , 'conf',
    // 'done', 'undone', 'no' o 'cfg'), `ct` (el texto), `ok` (el botón), `ci` (el ícono) y `undo`.
    readonly property ListModel msgs: ListModel {}
    // Las sugerencias que se ven debajo del chat.
    property var sug: A.suggestions([])
    // Se está esperando una respuesta del modelo.
    readonly property bool busy: _ask !== 0
    // Cuándo se apaga el equipo (ms desde 1970), o 0 si no hay apagado programado.
    property real apagado: 0

    // El pedido al modelo que se espera y el mensaje que lo contesta.
    property int _ask: 0
    property int _askMsg: -1
    // Lo que llegó del modelo hasta ahora.
    property string _raw: ""
    // El apagado que se está programando: los minutos y el mensaje que lo pidió (-1: ninguno), y
    // el que estaba antes de cancelar.
    property int _apagarMin: 0
    property int _apagarMsg: -1
    property real _cancelado: 0
    // El mensaje cuya acción se está haciendo (-1: la hace el lanzador).
    property int _msgActual: -1
    // Por mensaje: la acción que espera confirmación y la función de Deshacer.
    property var _acts: ({})
    property var _undos: ({})

    readonly property var sink: Pipewire.defaultAudioSink
    readonly property bool _audio: sink !== null && sink.audio !== null && sink.audio !== undefined
    // El brillo se mira mientras está abierto el asistente o el lanzador, para "subí el brillo".
    readonly property bool _mirarBrillo: on && (Panels.current === "ai" || Panels.current === "run")
    property bool _mirando: false

    on_MirarBrilloChanged: {
        if (_mirarBrillo === _mirando)
            return;
        _mirando = _mirarBrillo;
        if (_mirando)
            Core.watch("brightness");
        else
            Core.unwatch("brightness");
    }

    // Lo que la shell sabe hacer por el asistente (ver `A.execute`).
    readonly property var env: ({
            get: k => Config.c[k],
            set: o => Config.setAll(o),
            brightness: () => Core.brightness.available ? Core.brightness.percent : -1,
            setBrightness: p => Core.setBrightness(p),
            volume: () => root._audio ? Math.round(root.sink.audio.volume * 100) : -1,
            setVolume: p => {
                // Deshacer puede llegar cuando ya no está esa salida.
                if (!root._audio)
                    return;
                root.sink.audio.muted = false;
                root.sink.audio.volume = p / 100;
            },
            getDnd: () => Config.c.dnd === 1,
            setDnd: on => Notifs.setDnd(on),
            nextWall: () => root._siguienteFondo(),
            open: (app, ws) => root._abrir(app, ws),
            shutdown: min => root._apagar(min),
            cancelShutdown: () => root._noApagar(),
            desk: () => root._escritorio(),
            webSearch: q => root._buscarFondos(q),
            now: () => new Date(),
            formato: () => Config.c.formato
        })

    // ---------- lo que usan el panel y el lanzador ----------

    // La acción que entienden las reglas para `text`, con cómo se ve: {a, d}; null si no hay.
    function intentFor(text) {
        const a = A.intent(text, _ctx());
        return a ? { a: a, d: A.describe(a, _descCtx(), I18n.t) } : null;
    }

    // Abre el asistente en el monitor `screen` (vacío: el del lanzador o el del foco) y le
    // pregunta `text`. Apagado, el panel lo dice y no pregunta nada.
    function ask(text, screen) {
        if (Panels.current !== "ai")
            Panels.toggle("ai", screen || Panels.shown.screen || Panels.focusedScreen());
        send(text);
    }

    // Lo que se confirmó en el lanzador: se abre el asistente con el pedido `text` y lo hecho.
    function done(text, a) {
        if (Panels.current !== "ai")
            Panels.toggle("ai", Panels.shown.screen || Panels.focusedScreen());
        msgs.append(_msg({ r: "yo", t: text }));
        msgs.append(_msg({ r: "ia", st: "done", e: "reglas" }));
        const i = msgs.count - 1, r = _hacer(a, i);
        _undos[i] = r.undo;
        msgs.set(i, { out: r.say, card: r.t ? "done" : "", ct: r.t, undo: !!r.undo });
    }

    // Hace `a` sin pasar por el chat (lo que el lanzador hace directo).
    function run(a) {
        return _hacer(a, -1);
    }

    // Hace `a` para el mensaje `i` (-1: ninguno).
    function _hacer(a, i) {
        _msgActual = i;
        const r = A.execute(a, env, I18n.t);
        _msgActual = -1;
        return r;
    }

    // Un mensaje de la persona: lo que entienden las reglas se hace (o se confirma) enseguida;
    // lo demás va al modelo. `orden`, si la hay, es lo mismo en castellano (una sugerencia
    // traducida): las reglas miran esa.
    function send(text, orden) {
        const s = String(text || "").trim();
        if (!s || !on)
            return;
        msgs.append(_msg({ r: "yo", t: s }));
        const a = A.intent(orden || s, _ctx());
        if (a) {
            msgs.append(_msg({ r: "ia", st: "done", e: "reglas" }));
            _actuar(a, msgs.count - 1);
            return;
        }
        _preguntar();
    }

    // Después de capturar un área: abre el asistente en el monitor `screen` y pregunta qué se ve
    // en la imagen `path`, que va adjunta (el modelo tiene que ver imágenes).
    function askShot(path, screen) {
        if (!on || !path)
            return;
        if (Panels.current !== "ai")
            Panels.toggle("ai", screen || Panels.focusedScreen());
        msgs.append(_msg({ r: "yo", t: I18n.t(F.SHOT_Q), img: path }));
        _preguntar();
    }

    // Le pasa la conversación al modelo. Con una captura adjunta, la conversación entera va como
    // `captura`: si es privada, el núcleo la deja en el motor local.
    function _preguntar() {
        _cortar();
        const lista = _lista(), task = lista.some(m => m.img) ? "captura" : "chat";
        msgs.append(_msg({ r: "ia", st: "think" }));
        _askMsg = msgs.count - 1;
        _raw = "";
        // El mensaje que espera no va en la historia: todavía no terminó.
        _ask = Core.aiAsk(task, A.history(lista), A.systemPrompt(), false);
    }

    // La tarjeta de confirmación del mensaje `i`: hacerlo o no.
    function confirm(i, ok) {
        const m = msgs.get(i);
        if (!m || m.card !== "conf")
            return;
        const a = _acts[i];
        delete _acts[i];
        if (!ok) {
            msgs.set(i, { card: "no", undo: false });
            return;
        }
        const r = _hacer(a, i);
        _undos[i] = r.undo;
        msgs.set(i, r.t ? { card: "done", ct: r.t, undo: !!r.undo } : { card: "", out: r.say });
    }

    function undo(i) {
        const m = msgs.get(i), u = _undos[i];
        if (!m || m.card !== "done" || !u)
            return;
        delete _undos[i];
        u();
        msgs.set(i, { card: "undone", undo: false });
    }

    // Deja de esperar la respuesta en curso (el botón Parar).
    function stop() {
        _cortar();
    }

    // Conversación nueva: lo que se esperaba ya no se muestra.
    function reset() {
        _cortar();
        msgs.clear();
        _acts = {};
        _undos = {};
    }

    // Cancela el apagado programado.
    function cancelShutdown() {
        _noApagar();
    }

    // ---------- adentro ----------

    function _msg(o) {
        return Object.assign({ r: "ia", t: "", img: "", st: "done", e: "", out: "", card: "", ct: "", ok: "", ci: "", undo: false }, o);
    }

    function _lista() {
        const out = [];
        for (let i = 0; i < msgs.count; i++) {
            const m = msgs.get(i);
            out.push({ r: m.r, t: m.t, img: m.img, st: m.st, out: m.out });
        }
        return out;
    }

    // Deja de esperar la respuesta en curso: lo que ya llegó queda; si no llegó nada, "Cancelado.".
    function _cortar() {
        if (!_ask)
            return;
        Core.aiCancel(_ask);
        if (_askMsg >= 0 && _askMsg < msgs.count) {
            const m = msgs.get(_askMsg);
            msgs.set(_askMsg, m.out ? { st: "done" } : { st: "done", e: "", out: I18n.t("Cancelado.") });
        }
        _ask = 0;
        _askMsg = -1;
    }

    function _ctx() {
        return { brillo: Core.brightness.percent, volumen: _audio ? Math.round(sink.audio.volume * 100) : 50 };
    }

    function _descCtx() {
        return { now: new Date(), formato: Config.c.formato, libre: _libre().index };
    }

    // La respuesta del mensaje `i` a la acción `a`: la pregunta de confirmación, o lo hecho.
    function _actuar(a, i) {
        const d = A.describe(a, _descCtx(), I18n.t);
        if (A.needsConfirm(a)) {
            _acts[i] = a;
            msgs.set(i, { out: d.ask, card: "conf", ct: d.conf, ok: d.ok, ci: d.i });
            return;
        }
        const r = _hacer(a, i);
        _undos[i] = r.undo;
        msgs.set(i, { out: r.say, card: r.t ? "done" : "", ct: r.t, undo: !!r.undo });
    }

    // Un pedazo de la respuesta. Lo que empieza como JSON (una acción) no se muestra a medias.
    function _pedazo(id, text) {
        if (id !== _ask || _askMsg < 0)
            return;
        _raw += text;
        const s = _raw.replace(/^\s+/, "");
        if (s[0] === "{" || s.startsWith("```"))
            return;
        msgs.set(_askMsg, { st: "stream", out: _raw });
    }

    function _fin(id, engine, text, error) {
        if (id !== _ask || _askMsg < 0)
            return;
        const i = _askMsg;
        _ask = 0;
        _askMsg = -1;
        const e = engine === "local" || engine === "nube" ? engine : "none";
        // Ningún motor: por qué (lo dice el núcleo) y cómo arreglarlo.
        if (engine === "ninguno") {
            const por = error ? I18n.msg(error) : I18n.t("No hay ningún motor disponible: falta Ollama y no hay una clave de API guardada.");
            msgs.set(i, { st: "done", e: e, out: por, card: "cfg", ct: I18n.t("Configurá un motor") });
            return;
        }
        // Se cortó: lo que llegó, si llegó algo, con el error abajo.
        const dicho = text || _raw;
        if (error) {
            msgs.set(i, { st: "done", e: e, out: dicho ? dicho + "\n\n" + I18n.t("(Se cortó: {0})", I18n.msg(error)) : I18n.msg(error) });
            return;
        }
        const j = A.fromModel(text);
        if (!j) {
            msgs.set(i, { st: "done", e: e, out: text });
            return;
        }
        msgs.set(i, { st: "done", e: e, out: "" });
        if (j.action)
            _actuar(j.action, i);
        else
            msgs.set(i, { out: I18n.t("Eso no lo sé hacer: puedo cambiar algunos ajustes, abrir apps y contestar preguntas.") });
    }

    // El monitor con el foco y su espacio activo.
    function _salida() {
        return Core.outputFor(Panels.focusedScreen()) || Core.outputs[0] || null;
    }

    // El primer espacio vacío del monitor con el foco, o el activo: {index, id}.
    function _libre() {
        const o = _salida(), ws = o ? o.workspaces : [];
        const w = ws.find(x => !x.occupied && !x.active) || ws.find(x => x.active);
        return w ? { index: w.index, id: w.id } : { index: 1, id: "" };
    }

    function _activo() {
        const o = _salida(), w = o ? o.workspaces.find(x => x.active) : null;
        return w ? w.index : 1;
    }

    function _irA(index) {
        const o = _salida(), w = o ? o.workspaces.find(x => x.index === index) : null;
        Core.focusWorkspace(w && w.id !== "" ? w.id : index);
    }

    // La app instalada para `name`: las palabras de rol abren la predeterminada; si no, la que
    // tenga ese programa o la primera que encuentra el lanzador.
    function _app(name) {
        const entries = Array.from(DesktopEntries.applications.values).filter(e => !e.noDisplay);
        const rol = { navegador: Gen.browser, terminal: Gen.terminal, archivos: Gen.files, editor: Gen.editor };
        const n = T.nrm(name);
        if (n in rol)
            return rol[n] ? entries.find(e => e.id === rol[n].id) || null : null;
        const prog = entries.find(e => T.nrm(Ap.program(e)) === n);
        if (prog)
            return prog;
        const h = L.hits(L.apps(entries), name).hits[0];
        return h && h.entry ? h.entry : null;
    }

    function _lanzar(e) {
        if (e.runInTerminal)
            Quickshell.execDetached({
                command: L.terminalCommand(e.command, Gen.terminal ? Gen.terminal.command : "kitty"),
                workingDirectory: e.workingDirectory
            });
        else
            e.execute();
    }

    function _abrir(app, ws) {
        const e = _app(app);
        if (!e)
            return null;
        const actual = _activo(), moved = ws > 0 && ws !== actual;
        if (moved)
            _irA(ws);
        _lanzar(e);
        return { name: e.name, ws: moved ? ws : actual, moved: moved };
    }

    // Editor, terminal y navegador juntos en el primer espacio libre.
    function _escritorio() {
        const w = _libre();
        if (w.index !== _activo())
            _irA(w.index);
        for (const app of ["editor", "terminal", "navegador"]) {
            const e = _app(app);
            if (e)
                _lanzar(e);
        }
        return w.index;
    }

    // El fondo nuevo crece desde arriba al centro de cada monitor, como en el prototipo.
    function _desdeArriba() {
        for (let i = 0; i < Quickshell.screens.length; i++)
            Ctl.wallFrom(Quickshell.screens[i].name, Quickshell.screens[i].width / 2, 0);
    }

    function _siguienteFondo() {
        const lista = R.pool(K.FONDOS, Core.fondosDir, Core.wallpapers.files);
        const r = R.next(lista, K.wallpaperPath(Config.c, Core.fondosDir, Config.home), "orden", [], Math.random);
        if (r.path === "")
            return null;
        const c = Config.c, antes = { fondo: c.fondo, fondoPropio: c.fondoPropio, semilla: c.semilla };
        _desdeArriba();
        Config.setAll(R.changes(r.path, K.FONDOS, Core.fondosDir, Date.now()));
        return {
            name: W.label(r.path),
            undo: () => {
                root._desdeArriba();
                Config.setAll(antes);
            }
        };
    }

    function _buscarFondos(q) {
        Panels.close();
        Settings.webQuery = q;
        Settings.open("apariencia", "");
        Settings.jump = "mc-web";
    }

    // Programa el apagado (logind, con `shutdown`) y devuelve cómo deshacerlo. Queda programado
    // recién cuando `shutdown` termina bien (ver `_programado`).
    function _apagar(min) {
        _apagarMin = min;
        _apagarMsg = _msgActual;
        programar.command = ["shutdown", "-h", "+" + min];
        programar.running = true;
        return () => root._noApagar();
    }

    function _programado(ok, err) {
        if (ok) {
            apagado = Date.now() + _apagarMin * 60000;
            Notifs.push({
                id: "smooty",
                appName: "Smooty",
                summary: I18n.t("Apagado programado"),
                body: I18n.t("A las {0}. Lo cancelás desde Apagar.", A.hhmm(new Date(apagado), Config.c.formato, I18n.t)),
                symbol: "schedule"
            }, null);
            return;
        }
        const motivo = err.trim() || I18n.t("shutdown no respondió");
        const i = _apagarMsg;
        if (i >= 0 && i < msgs.count) {
            delete _undos[i];
            msgs.set(i, { card: "", ct: "", undo: false, out: I18n.t("No se pudo programar el apagado: {0}", motivo) });
        } else {
            Notifs.push({ id: "smooty", appName: "Smooty", summary: I18n.t("No se pudo programar el apagado"), body: motivo, symbol: "error" }, null);
        }
    }

    // Cancela el apagado: siempre se lo pide a logind. Devuelve cómo volver a programarlo, o null
    // si la shell no sabía de ninguno.
    function _noApagar() {
        const antes = apagado;
        _cancelado = antes;
        cancelar.running = true;
        apagado = 0;
        if (!antes)
            return null;
        return () => {
            const min = Math.ceil((antes - Date.now()) / 60000);
            if (min > 0)
                root._apagar(min);
        };
    }

    function _cancelacion(ok, err) {
        // Si no había nada programado, que falle no importa.
        if (ok || !_cancelado)
            return;
        apagado = _cancelado;
        Notifs.push({ id: "smooty", appName: "Smooty", summary: I18n.t("No se pudo cancelar el apagado"), body: err.trim(), symbol: "error" }, null);
    }

    Process {
        id: programar
        objectName: "programar-apagado"
        stderr: StdioCollector {
            id: errProgramar
        }
        onExited: code => root._programado(code === 0, errProgramar.text)
    }

    Process {
        id: cancelar
        objectName: "cancelar-apagado"
        command: ["shutdown", "-c"]
        stderr: StdioCollector {
            id: errCancelar
        }
        onExited: code => root._cancelacion(code === 0, errCancelar.text)
    }

    // Al arrancar, el apagado que ya tenga programado logind (por ejemplo, antes de recargar la shell).
    Process {
        id: leer
        objectName: "leer-apagado"
        command: ["busctl", "get-property", "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager", "ScheduledShutdown"]
        running: true
        stdout: StdioCollector {
            id: salidaLeer
        }
        onExited: code => {
            if (code === 0)
                root.apagado = A.scheduled(salidaLeer.text, Date.now());
        }
    }

    // El apagado ya pasó (o el equipo sigue prendido después de la hora): no se muestra más.
    Timer {
        interval: Math.max(1000, root.apagado - Date.now() + 60000)
        running: root.apagado > 0
        onTriggered: root.apagado = 0
    }

    Connections {
        target: root.msgs

        function onCountChanged() {
            root.sug = A.suggestions(root._lista(), I18n.t);
        }

        function onDataChanged() {
            root.sug = A.suggestions(root._lista(), I18n.t);
        }
    }

    Connections {
        target: Core

        function onAiDelta(id, text) {
            root._pedazo(id, text);
        }

        function onAiDone(id, engine, text, error) {
            root._fin(id, engine, text, error);
        }
    }

    // El volumen se lee y se cambia en la salida por defecto.
    PwObjectTracker {
        objects: root.sink ? [root.sink] : []
    }
}
