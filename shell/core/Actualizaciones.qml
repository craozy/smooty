pragma Singleton
import QtQuick
import Quickshell
import "actualiz.js" as U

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
    // La actualización: la que corre o la última que terminó; null si no hay. Sigue como una
    // instalación de Paquetes (ver Trabajo): {id, n, kernel, state, phase, pct, error, reboot}.
    property alias job: trabajo.job
    readonly property alias running: trabajo.running
    // La salida, como la de Paquetes: una línea por fila ({line, kind}).
    readonly property ListModel out: trabajo.out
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
        wrongPending = false;
        _aurCmd = cmds.length > 1 ? cmds[1] : "";
        _aur = U.aur(list, Config.c, Core.pkgHelper).length > 0;
        trabajo.start(Core.updRun(password), U.jobFields(count, kernel), cmds[0]);
        return true;
    }

    // El panel está abierto.
    function _aLaVista() {
        return Panels.current === "upd";
    }

    Trabajo {
        id: trabajo
        // Al terminar bien avisa siempre, como el prototipo; si no, solo con el panel cerrado.
        noticeOk: true
        shown: function () {
            return root._aLaVista();
        }
        notice: function (j) {
            return U.notice(j, I18n.t, I18n.msg);
        }
        onWrong: (j, visto) => {
            if (visto)
                root.wrong();
            else
                root.wrongPending = true;
        }
        onUpdated: j => {
            // Empieza lo de AUR: la salida muestra su comando.
            if (root._aurCmd !== "" && U.aurPhase(j.phase)) {
                trabajo.append("$ " + root._aurCmd);
                root._aurCmd = "";
            }
            // Recién actualizado, en 0; lo de AUR queda si no se incluyó (o no había con qué).
            if (j.state === "ok") {
                const l = root.list;
                root._vaciada = Object.assign({}, l, { repo: [], aur: root._aur ? [] : l.aur, download: 0, checked: Date.now(), checking: false, error: "" });
            }
        }
    }

    Connections {
        target: Core

        function onUpdChanged() {
            root._pedido = false;
            root._vaciada = null;
        }
    }
}
