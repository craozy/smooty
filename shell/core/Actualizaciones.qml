pragma Singleton
import QtQuick
import Quickshell
import "actualiz.js" as U
import "paquetes.js" as Q

// Las actualizaciones del sistema: la lista que revisa el núcleo y «Actualizar todo», que sigue
// como una instalación de Paquetes (los mismos `pkg_state` y `pkg_out`, la contraseña directo al
// núcleo y la salida embebida) aunque se cierre el panel.
Singleton {
    id: root

    // La última lista (ver `withUpdates` en core.js); null hasta que llega. Recién actualizado
    // queda vacía hasta la próxima.
    readonly property var list: _vaciada !== null ? _vaciada : Core.upd
    readonly property int count: U.count(list, Config.c, Core.pkgHelper)
    readonly property bool kernel: U.hasKernel(list)
    // Se está revisando: se pidió con ↻ o el núcleo lo dice.
    readonly property bool checking: _pedido || (list !== null && list.checking)
    // La actualización: la que corre o la última que terminó; null si no hay.
    // {id, n, kernel, state, phase, pct, error, reboot} (ver U.jobStart).
    property var job: null
    readonly property bool running: U.busy(job)
    // La salida, como la de Paquetes: una línea por fila ({line, kind}).
    property ListModel out: ListModel {}
    // La contraseña no era y el panel no estaba abierto: al volver, lo dice.
    property bool wrongPending: false

    // La contraseña no era (con el panel abierto): no se corrió nada.
    signal wrong

    property bool _pedido: false
    // El comando de AUR de la actualización que corre (vacío: sin AUR), hasta mostrarlo en la
    // salida, y si se actualiza lo de AUR.
    property string _aurCmd: ""
    property bool _aur: false
    property var _vaciada: null

    // Revisa ya, si no se está revisando.
    function check() {
        if (!checking)
            _pedido = Core.updCheck();
    }

    // Actualiza todo con la contraseña de sudo, que va directo al núcleo: acá no se guarda.
    // Devuelve si salió (una a la vez, también con una instalación de Paquetes).
    function run(password) {
        if (running || Core.pkgBusy || count === 0)
            return false;
        const cmds = U.commands(list, Config.c, Core.pkgHelper);
        out.clear();
        out.append({ line: "$ " + cmds[0], kind: "" });
        wrongPending = false;
        _aurCmd = cmds.length > 1 ? cmds[1] : "";
        _aur = U.aur(list, Config.c, Core.pkgHelper).length > 0;
        job = U.jobStart(Core.updRun(password), count, kernel);
        return true;
    }

    // El panel está abierto.
    function _aLaVista() {
        return Panels.current === "upd";
    }

    function _avisar(j) {
        const n = U.notice(j, I18n.t, I18n.msg);
        Notifs.push({ id: "smooty", appName: "Smooty", summary: n.summary, body: n.body, symbol: n.symbol }, null);
    }

    function _estado(ev) {
        if (!job || ev.id !== job.id)
            return;
        if (ev.state === "mal") {
            const j = U.withState(job, ev);
            job = null;
            if (_aLaVista()) {
                wrong();
            } else {
                wrongPending = true;
                _avisar(j);
            }
            return;
        }
        job = U.withState(job, ev);
        // Empieza lo de AUR: la salida muestra su comando.
        if (_aurCmd !== "" && U.aurPhase(job.phase)) {
            out.append({ line: "$ " + _aurCmd, kind: "" });
            _aurCmd = "";
        }
        if (job.state === "ok") {
            // Lo de AUR queda si no se incluyó (o no había con qué).
            const l = list;
            _vaciada = Object.assign({}, l, { repo: [], aur: _aur ? [] : l.aur, download: 0, checked: Date.now(), checking: false, error: "" });
            _avisar(job);
        } else if (job.state === "error" && !_aLaVista()) {
            _avisar(job);
        }
    }

    function _linea(ev) {
        if (!job || ev.id !== job.id)
            return;
        const line = String(ev.line);
        out.append({ line: line, kind: Q.lineKind(line) });
        const sobra = Q.overflow(out.count);
        if (sobra > 0)
            out.remove(0, sobra);
    }

    Connections {
        target: Core

        function onUpdChanged() {
            root._pedido = false;
            root._vaciada = null;
        }

        function onPkg(ev) {
            if (ev.ev === "pkg_state")
                root._estado(ev);
            else if (ev.ev === "pkg_out")
                root._linea(ev);
        }
    }
}
