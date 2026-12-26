import QtQuick
import "paquetes.js" as Q

// Una instalación de Paquetes o la actualización del sistema: las dos las hace el núcleo y siguen
// igual (los `pkg_state` y `pkg_out` de `Core.pkg` con su `id`, la salida embebida y el aviso al
// terminar si no se ve). La usan los singletons Paquetes y Actualizaciones.
QtObject {
    id: root

    // La que corre o la última que terminó; null si no hay. Lo del dueño más {id, state, phase,
    // pct, error, apps, reboot} (ver `withState` en paquetes.js).
    property var job: null
    readonly property bool running: Q.busy(job)
    // La salida, una línea por fila ({line, kind}; ver Q.lineKind): hasta Q.MAX_LINES, las más
    // viejas se van.
    property ListModel out: ListModel {}
    // Los pone el dueño: si lo suyo está a la vista y el aviso de una que terminó o de una
    // contraseña mala ({summary, body, symbol}).
    property var shown: function () {
        return false;
    }
    property var notice: function (j) {
        return null;
    }
    // Avisa al terminar bien aunque se vea (la actualización, como el prototipo).
    property bool noticeOk: false

    // La contraseña no era: no se corrió nada y `job` ya es null. `visto`: estaba a la vista (si no,
    // ya avisó).
    signal wrong(var job, bool visto)
    // Llegó un estado (`job` ya lo tiene).
    signal updated(var job)

    // Empieza el pedido `id` (de Core) con lo del dueño en `fields`; la salida arranca con `cmd`.
    function start(id, fields, cmd) {
        out.clear();
        out.append({ line: "$ " + cmd, kind: "" });
        job = Object.assign({ id: id }, fields);
    }

    // Se deja de mostrar una que ya terminó.
    function dismiss() {
        if (job && !running)
            job = null;
    }

    // Una línea más en la salida.
    function append(line) {
        out.append({ line: line, kind: Q.lineKind(line) });
        const sobra = Q.overflow(out.count);
        if (sobra > 0)
            out.remove(0, sobra);
    }

    function avisar(j) {
        const n = notice(j);
        Notifs.push({ id: "smooty", appName: "Smooty", summary: n.summary, body: n.body, symbol: n.symbol }, null);
    }

    function _estado(ev) {
        if (!job || ev.id !== job.id)
            return;
        const j = Q.withState(job, ev);
        if (ev.state === "mal") {
            job = null;
            const visto = shown();
            if (!visto)
                avisar(j);
            wrong(j, visto);
            return;
        }
        job = j;
        updated(j);
        if (!running && ((j.state === "ok" && noticeOk) || !shown()))
            avisar(j);
    }

    property Connections _nucleo: Connections {
        target: Core

        function onPkg(ev) {
            if (ev.ev === "pkg_state")
                root._estado(ev);
            else if (ev.ev === "pkg_out" && root.job && ev.id === root.job.id)
                root.append(String(ev.line));
        }
    }
}
