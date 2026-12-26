pragma Singleton
import QtQuick
import Quickshell
import "tempo.js" as T

// El temporizador y el Pomodoro, todo en la shell: siguen con el panel cerrado (no después de
// reiniciar la shell). Al terminar una etapa, avisa y la siguiente queda en pausa. Con «No molestar
// durante la concentración», No molestar se prende mientras corre una concentración y después
// vuelve a como estaba. Lo de antes queda en `pdndAntes` de la config: si la shell se cierra en
// medio, al volver a arrancar (shell.qml lo crea) No molestar vuelve igual.
Singleton {
    id: root

    readonly property var c: Config.c
    // La etapa del Pomodoro y el temporizador (ver tempo.js). Se asignan siempre enteros.
    property var pomo: T.load("foco", 1, c)
    property var timer: ({ run: false, tot: 0, left: 0, set: 300 })
    // La pestaña del panel: 'pomo' o 'tim'.
    property string tab: "pomo"
    // El que se ve en la isla: 'P', 'T' o ''; y el suyo ({run, tot, left}), o null.
    readonly property string active: T.active(pomo, timer)
    readonly property var clock: active === "P" ? pomo : active === "T" ? timer : null
    // Lo que se ve en la isla es un descanso.
    readonly property bool resting: active === "P" && pomo.ph !== "foco"

    // Terminó el temporizador ('T') o una etapa del Pomodoro ('P'): la isla late.
    signal ended(string kind)

    property real _last: 0
    // Cambia si cambian los minutos o los ciclos.
    readonly property string _durs: [c.foco, c.corto, c.largo, c.ciclos].join()
    readonly property string _pdnd: c.pdnd

    // Iniciar, Pausar o Seguir.
    function pomoGo() {
        const P = pomo.tot ? pomo : T.load("foco", 1, c);
        _set({ pomo: Object.assign({}, P, { run: !P.run }) });
    }

    // Salta a la etapa siguiente, en pausa.
    function pomoSkip() {
        _set({ pomo: T.next(pomo, c).P });
    }

    function pomoReset() {
        _set({ pomo: T.load("foco", 1, c) });
    }

    function timerGo() {
        const t = timer.tot ? timer : Object.assign({}, timer, { tot: timer.set, left: timer.set });
        _set({ timer: Object.assign({}, t, { run: !t.run }) });
    }

    function timerCancel() {
        _set({ timer: Object.assign({}, timer, { run: false, tot: 0, left: 0 }) });
    }

    // Un minuto más: al que corre o a lo elegido.
    function timerPlus() {
        const t = timer;
        _set({ timer: t.tot ? Object.assign({}, t, { tot: t.tot + 60, left: t.left + 60 }) : Object.assign({}, t, { set: Math.min(999 * 60, t.set + 60) }) });
    }

    // Lo elegido, en segundos.
    function timerSet(s) {
        _set({ timer: Object.assign({}, timer, { set: s }) });
    }

    function _set(cambios) {
        _last = Date.now();
        if ("pomo" in cambios)
            pomo = cambios.pomo;
        if ("timer" in cambios)
            timer = cambios.timer;
        _noMolestar();
    }

    // Hasta leer config.json no se sabe qué había antes.
    function _noMolestar() {
        if (!Config.leido)
            return;
        const quiere = c.pdnd === "si" && pomo.run && pomo.ph === "foco";
        if (quiere && c.pdndAntes < 0)
            Config.setAll({ pdndAntes: c.dnd, dnd: 1 });
        else if (!quiere && c.pdndAntes >= 0)
            Config.setAll({ dnd: c.pdndAntes, pdndAntes: -1 });
    }

    // Pasa el tiempo, como `tmTick` del prototipo: de a 2 s como mucho por vuelta.
    function _tick() {
        const ya = Date.now(), dt = _last ? Math.min(2, (ya - _last) / 1000) : 0;
        _last = ya;
        if (timer.run) {
            const left = Math.max(0, timer.left - dt);
            timer = Object.assign({}, timer, { left: left });
            if (left === 0)
                _fin("T");
        }
        if (pomo.run) {
            const left = Math.max(0, pomo.left - dt);
            pomo = Object.assign({}, pomo, { left: left });
            if (left === 0)
                _fin("P");
        }
    }

    // Termina: la etapa siguiente queda en pausa, No molestar vuelve y después avisa.
    function _fin(kind) {
        const n = T.ended(kind, pomo, c, I18n.t, timer.set);
        if (kind === "T")
            _set({ timer: Object.assign({}, timer, { run: false, tot: 0, left: 0 }) });
        else
            _set({ pomo: T.next(pomo, c).P });
        Notifs.push({ id: "smooty", appName: "Smooty", summary: n.summary, body: n.body, symbol: "timer" }, null);
        ended(kind);
    }

    // Otros minutos o ciclos: la etapa que no empezó toma lo nuevo.
    on_DursChanged: {
        let P = pomo;
        if (P.n > c.ciclos)
            P = Object.assign({}, P, { n: c.ciclos });
        if (!P.run && P.left === P.tot && P.tot !== T.secs(P.ph, c))
            P = T.load(P.ph, P.n, c);
        if (P !== pomo)
            pomo = P;
    }

    // Después: No molestar también es de la config. Al leer config.json, una marca que quedó de
    // antes (la shell se cerró en medio de una concentración) devuelve No molestar.
    on_PdndChanged: Qt.callLater(_noMolestar)
    readonly property bool _leido: Config.leido
    on_LeidoChanged: Qt.callLater(_noMolestar)
    Component.onCompleted: Qt.callLater(_noMolestar)

    Timer {
        interval: 250
        repeat: true
        running: root.pomo.run || root.timer.run
        onTriggered: root._tick()
    }
}
