pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io
import "../panels/notifs.js" as N

// Notificaciones y su historial, guardado en ~/.config/smooty/avisos.json.
Singleton {
    id: root

    // Se asigna siempre entera, para que avise el cambio. La más nueva va primero.
    property var list: []
    readonly property int count: list.length
    readonly property bool dnd: Config.c.dnd === 1

    // Los avisos vivos, por clave: con ellos se responde, se invoca y se descarta.
    property var _vivos: ({})
    // Arranca en la hora actual: así las claves no chocan con las del historial.
    property real _seq: Date.now()
    // Lo que tenía avisos.json; null hasta haber intentado leerlo.
    property var _leido: null
    // Recién con avisos.json y config.json leídos se sabe qué guardar.
    property bool _listo: false
    // avisos.json no se pudo leer: hasta el próximo arranque no se guarda encima, para no
    // perder lo que tenía.
    property bool _roto: false
    readonly property bool _puedeCargar: _leido !== null && Config.leido
    readonly property int _hist: Config.c.hist

    on_PuedeCargarChanged: _cargar()
    on_HistChanged: _guardarLuego()
    Component.onCompleted: _cargar()

    // `n`: id, appName, appIcon, image, summary, body, urgent, hasInlineReply y transient.
    // `live` es el Notification, o null. Devuelve la clave de la nota.
    function push(n, live) {
        const nota = N.make(n, Date.now(), _seq++);
        if (live)
            _vivos[nota.key] = live;
        const next = N.add(list, nota);
        // Los que no entran se vencen, para que no queden seguidos para siempre.
        const fuera = list.slice(next.length - 1);
        list = next;
        for (const vieja of fuera) {
            const v = _soltar(vieja.key);
            if (v)
                v.expire();
        }
        _guardarLuego();
        const muda = Config.c.mudas.indexOf(nota.app) >= 0;
        if (N.shouldToast(Config.c.dnd, Config.c.crit, nota.urgent, Panels.current !== "", muda))
            Panels.flash("toast");
        return nota.key;
    }

    function update(key, fields) {
        list = N.update(list, key, fields);
        _guardarLuego();
    }

    // Saca la nota sin avisarle a la app: para los avisos que ya se cerraron.
    function forget(key) {
        _soltar(key);
        list = N.remove(list, key);
        _guardarLuego();
    }

    function dismiss(key) {
        const v = _vivos[key];
        forget(key);
        if (v)
            v.dismiss();
    }

    function clear() {
        for (const n of list.slice())
            dismiss(n.key);
    }

    function reply(key, text) {
        _usar(key, v => v.sendInlineReply(text));
    }

    function invoke(key) {
        _usar(key, v => {
            let accion = v.actions.length > 0 ? v.actions[0] : null;
            for (let i = 0; i < v.actions.length; i++) {
                if (v.actions[i].identifier === "default")
                    accion = v.actions[i];
            }
            if (accion)
                accion.invoke();
        });
    }

    // A mano (Control, Ajustes, la IA). En medio de una concentración del Pomodoro, lo de antes
    // anotado en `pdndAntes` pasa a ser esto: al terminar (o al volver a arrancar) queda lo último
    // que se eligió (ver Temporizador).
    function setDnd(on) {
        const v = on ? 1 : 0;
        if (Config.c.pdndAntes >= 0)
            Config.setAll({ dnd: v, pdndAntes: v });
        else
            Config.set("dnd", v);
    }

    function _soltar(key) {
        const v = _vivos[key];
        delete _vivos[key];
        return v;
    }

    // Hace algo con el aviso vivo y saca la nota. Quickshell cierra solo al que no es
    // residente; al residente hay que descartarlo.
    function _usar(key, f) {
        const v = _vivos[key];
        const residente = !!v && v.resident;
        forget(key);
        if (!v)
            return;
        f(v);
        if (residente)
            v.dismiss();
    }

    function _cargar() {
        if (_listo || !_puedeCargar)
            return;
        // Lo que llegó mientras se leía queda primero.
        const nuevas = list.length;
        if (_hist === 1)
            list = list.concat(_leido).slice(0, N.MAX);
        _listo = true;
        if (nuevas > 0 || _hist === 0)
            _guardarLuego();
    }

    function _guardarLuego() {
        if (_listo && !_roto)
            guardar.restart();
    }

    FileView {
        id: archivo
        path: Config.dir + "/avisos.json"
        // Lo normal la primera vez es que no exista: no hace falta avisarlo.
        printErrors: false
        onLoaded: {
            if (root._leido !== null)
                return;
            const t = text();
            if (N.broken(t)) {
                console.warn("avisos.json no se puede leer: se empieza sin historial y no se guarda encima hasta el próximo arranque.");
                root._roto = true;
            }
            root._leido = N.parse(t);
        }
        onLoadFailed: {
            if (root._leido === null)
                root._leido = [];
        }
        onSaveFailed: error => console.warn("No se pudo guardar avisos.json:", FileViewError.toString(error))
    }

    Timer {
        id: guardar
        interval: 500
        onTriggered: archivo.setText(root._hist === 1 ? N.serialize(root.list) : "[]")
    }
}
