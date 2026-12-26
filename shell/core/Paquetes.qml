pragma Singleton
import QtQuick
import Quickshell
import "paquetes.js" as Q

// La pestaña Paquetes del lanzador: la búsqueda y la instalación, que siguen aunque el lanzador se
// cierre (al terminar avisa con una notificación si no está abierto). Lo hace el núcleo (ver
// `pkg` en Core y paquetes.js).
Singleton {
    id: root

    // El ayudante de AUR: 'paru', 'yay' o '' (sin él, AUR se ve pero no se instala).
    readonly property string helper: Core.pkgHelper
    // Lo último que se buscó, y lo que llegó ({id, q, repo, aur}; ver Q.searching).
    property string query: ""
    property var search: Q.searching("", 0)
    readonly property var hits: Q.hits(search)
    // La instalación: la que corre o la última que terminó; null si no hay.
    // {id, item, cmd, state, phase, pct, error, apps} (ver Q.jobStart).
    property var job: null
    readonly property bool running: Q.busy(job)
    // La salida de la instalación, una línea por fila ({line, kind}; ver Q.lineKind): hasta
    // Q.MAX_LINES, las más viejas se van.
    property ListModel out: ListModel {}
    // El PKGBUILD pedido: {name, text, error, busy}.
    property var pkgbuild: ({ name: "", text: "", error: "", busy: false })
    // La contraseña no era y la pestaña no estaba a la vista: el paquete, para mostrarlo al volver.
    property var wrongItem: null
    // Cuánto se espera a que se termine de escribir antes de buscar, en ms (los tests lo ponen en 0).
    property int espera: 250
    // Cuántas pestañas Paquetes hay abiertas (las pone PestanaPaquetes): sin ninguna a la vista se
    // avisa con una notificación.
    property int vistas: 0

    // La contraseña no era: no se corrió nada.
    signal wrong

    // Busca `q`: espera un momento a que se termine de escribir. Lo de antes se sigue viendo hasta
    // que llega lo nuevo. Sin texto, no busca.
    function find(q) {
        query = q;
        if (q.trim() !== "") {
            demora.restart();
            return;
        }
        demora.stop();
        search = Q.searching("", 0);
    }

    // Instala `item` con la contraseña de sudo, que va directo al núcleo: acá no se guarda.
    // Devuelve si salió (una a la vez, también con una actualización del sistema en curso).
    function install(item, password) {
        if (running || Core.pkgBusy)
            return false;
        const cmd = Q.command(item, helper);
        out.clear();
        out.append({ line: "$ " + cmd, kind: "" });
        wrongItem = null;
        job = Q.jobStart(Core.pkgInstall(item.name, item.repo === "aur" ? "aur" : "repo", password), item, cmd);
        return true;
    }

    // Se deja de mostrar una instalación que ya terminó.
    function dismiss() {
        if (job && !running)
            job = null;
    }

    function askPkgbuild(name) {
        if (pkgbuild.name === name && (pkgbuild.busy || pkgbuild.text !== ""))
            return;
        pkgbuild = { name: name, text: "", error: "", busy: true };
        Core.pkgPkgbuild(name);
    }

    function _estado(ev) {
        if (!job || ev.id !== job.id)
            return;
        if (ev.state === "mal") {
            const j = job;
            job = null;
            if (_aLaVista()) {
                wrong();
            } else {
                wrongItem = j.item;
                _avisar(Q.withState(j, ev));
            }
            return;
        }
        job = Q.withState(job, ev);
        // Lo instalado puede ser paru o yay.
        if (job.state === "ok")
            Core.pkgHelperCheck();
        if (!running && !_aLaVista())
            _avisar(job);
    }

    // La pestaña Paquetes se ve: el lanzador abierto y en ella.
    function _aLaVista() {
        return vistas > 0 && Panels.current === "run";
    }

    function _avisar(j) {
        const n = Q.notice(j, I18n.t, I18n.msg);
        Notifs.push({ id: "smooty", appName: "Smooty", summary: n.summary, body: n.body, symbol: n.symbol }, null);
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

    Timer {
        id: demora
        interval: root.espera
        onTriggered: root.search = Q.searching(root.query, Core.pkgSearch(root.query), root.search)
    }

    Connections {
        target: Core

        function onPkg(ev) {
            switch (ev.ev) {
            case "pkg_results":
                root.search = Q.withResults(root.search, ev);
                break;
            case "pkg_pkgbuild":
                if (ev.name === root.pkgbuild.name)
                    root.pkgbuild = { name: ev.name, text: ev.text || "", error: ev.error || "", busy: false };
                break;
            case "pkg_state":
                root._estado(ev);
                break;
            case "pkg_out":
                root._linea(ev);
                break;
            }
        }
    }
}
