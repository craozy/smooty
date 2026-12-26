pragma Singleton
import QtQuick
import Quickshell
import "juego.js" as J
import "../settings/display.js" as D

// El modo juego (Super + G, el mosaico del Centro de control o Ajustes → Energía), como `gmSet`
// del prototipo: prende No molestar, pausa los fondos animados, apaga el desenfoque y las
// animaciones, pide el perfil Rendimiento y la frecuencia variable Siempre, y con un juego en
// pantalla completa esconde la barra. Al apagarse devuelve lo que nadie cambió mientras tanto.
//
// Lo de antes queda en `gmPrev` de la config (ver juego.js): si la shell se cierra con el modo
// prendido, al volver a arrancar (shell.qml lo crea) se devuelve todo. El perfil de energía y la
// frecuencia variable son del núcleo: se piden cuando se saben (`power_profile` y `display`).
Singleton {
    id: root

    readonly property var c: Config.c
    // Prendido en esta sesión.
    property bool on: false
    // Se prendió solo, con un juego: se apaga al cerrarlo.
    readonly property bool auto: on && !!c.gmPrev && c.gmPrev.auto === 1
    // Hay un juego en pantalla completa (Steam, gamescope o una app de `juegos`).
    readonly property bool hayJuego: J.hayJuego(Core.windows, c.juegos)

    // Mientras está prendido: el perfil ya se pidió (o ya estaba) y los monitores ya vistos
    // (nombre → frecuencia variable de entonces). Lo que se cambie a mano después no se pisa.
    property bool _perfilVisto: false
    property var _vrrVistos: ({})
    // Lo que falta devolver del núcleo después de apagar ({perfil, vrr}, como la marca), hasta
    // saber cómo está; null si nada.
    property var _vuelta: null
    // La última marca mientras estuvo prendido: si se borra de la config (Restablecer), se
    // devuelve con ella.
    property var _marca: null
    readonly property var _gmPrev: c.gmPrev
    readonly property string _jAuto: c.jAuto
    readonly property bool _leido: Config.leido

    function toggle() {
        set(!on, false);
    }

    // Prende o apaga; `auto` es que lo prendió un juego. Hasta leer config.json no hace nada.
    function set(prender, auto) {
        if (!!prender === on || !Config.leido)
            return;
        if (prender) {
            // Lo que todavía no había vuelto de la vez anterior es lo de antes.
            const pend = _vuelta || {};
            _vuelta = null;
            const cambios = J.prender(c, auto);
            if (pend.perfil)
                cambios.gmPrev.perfil = pend.perfil;
            if (pend.vrr)
                cambios.gmPrev.vrr = pend.vrr;
            _perfilVisto = false;
            _vrrVistos = {};
            on = true;
            _marca = cambios.gmPrev;
            Config.setAll(cambios);
            Core.queryDisplay();
            _alNucleo();
            Panels.tip("sports_esports", auto ? I18n.t("Modo juego: se encendió con el juego") : I18n.t("Modo juego encendido"));
        } else {
            _apagar(c.gmPrev || _marca);
            Panels.tip("sports_esports", I18n.t("Modo juego apagado: todo vuelve a como estaba"));
        }
    }

    // Vuelve lo de la marca `prev`: lo de la config ya, lo del núcleo cuando se sepa.
    function _apagar(prev) {
        on = false;
        _marca = null;
        _vuelta = prev && (prev.perfil || prev.vrr) ? { perfil: prev.perfil || "", vrr: prev.vrr || null } : null;
        Config.setAll(Object.assign(c.gmPrev ? J.apagar(c) : {}, { gmPrev: _marcaVuelta() }));
        if (_vuelta && _vuelta.vrr && Core.display.outputs.length === 0)
            Core.queryDisplay();
        _alNucleo();
    }

    // Mientras falta devolver lo del núcleo, la marca se queda con eso (sin lo de la config, que
    // ya volvió): si la shell se reinicia antes de que el núcleo conteste, se devuelve igual.
    function _marcaVuelta() {
        if (!_vuelta)
            return null;
        const m = { auto: 0 };
        if (_vuelta.perfil)
            m.perfil = _vuelta.perfil;
        if (_vuelta.vrr)
            m.vrr = _vuelta.vrr;
        return m;
    }

    // Si la barra del monitor `screen` se esconde: con el modo prendido, «Ocultar la barra en
    // juegos de pantalla completa» y una ventana en pantalla completa a la vista.
    function ocultaBarra(screen) {
        return on && c.jBarra === "si" && J.completaEn(Core.windows, Core.outputs, screen);
    }

    // Pide al núcleo lo que falta: con el modo prendido, Rendimiento y la frecuencia variable de
    // los monitores nuevos; apagado, lo de antes (si sigue como lo dejó el modo juego).
    function _alNucleo() {
        if (on) {
            _prenderPerfil();
            _prenderVrr();
        } else if (_vuelta) {
            _devolver();
        }
    }

    function _prenderPerfil() {
        const p = Core.power;
        // Sin saber o sin power-profiles-daemon, se espera: puede aparecer después.
        if (_perfilVisto || !p || p.available.length === 0)
            return;
        _perfilVisto = true;
        const quiere = J.perfilPrender(p);
        if (!quiere)
            return;
        if (!("perfil" in c.gmPrev))
            _marcar({ perfil: p.current });
        Core.setPowerProfile(quiere);
    }

    // Con un cambio de Ajustes → Pantalla esperando confirmación no se toca: confirmar lo propio
    // confirmaría también ese (el núcleo confirma todo lo pendiente). Se aplica cuando el núcleo
    // avisa que ya no queda nada pendiente.
    function _pantallaLibre() {
        return Core.display.pending === "";
    }

    function _prenderVrr() {
        if (!_pantallaLibre())
            return;
        const outputs = Core.display.outputs;
        const pedir = J.vrrPrender(outputs, _vrrVistos);
        const vistos = Object.assign({}, _vrrVistos);
        for (const m of outputs)
            if (!(m.name in vistos))
                vistos[m.name] = m.vrr;
        _vrrVistos = vistos;
        const nombres = Object.keys(pedir);
        if (nombres.length === 0)
            return;
        _marcar({ vrr: Object.assign({}, pedir, c.gmPrev.vrr || {}) });
        _vrr(outputs, nombres.map(n => [n, "si"]));
    }

    function _devolver() {
        const v = Object.assign({}, _vuelta);
        if (v.perfil && Core.power) {
            const p = J.perfilVuelta(v, Core.power);
            if (p)
                Core.setPowerProfile(p);
            v.perfil = "";
        }
        if (v.vrr && Core.display.outputs.length > 0 && _pantallaLibre()) {
            const vuelta = J.vrrVuelta(v, Core.display.outputs);
            _vrr(Core.display.outputs, Object.keys(vuelta).map(n => [n, vuelta[n]]));
            v.vrr = null;
        }
        _vuelta = v.perfil || v.vrr ? v : null;
        const marca = _marcaVuelta();
        if (JSON.stringify(marca) !== JSON.stringify(c.gmPrev))
            Config.set("gmPrev", marca);
    }

    // Cambia la frecuencia variable de cada [monitor, valor] como Ajustes → Pantalla y lo confirma
    // enseguida (el núcleo lo guarda en `pantallas`).
    function _vrr(outputs, cambios) {
        if (cambios.length === 0)
            return;
        for (const [nombre, vrr] of cambios) {
            const m = outputs.find(o => o.name === nombre);
            if (m)
                Core.setDisplay(nombre, D.request(m, { vrr: vrr }));
        }
        Core.confirmDisplay();
    }

    function _marcar(cambios) {
        const marca = Object.assign({}, c.gmPrev, cambios);
        _marca = marca;
        Config.set("gmPrev", marca);
    }

    // Al leer config.json: una marca de antes (la shell se cerró con el modo prendido) devuelve
    // todo, y con «Encender solo» y un juego abierto, se prende.
    function _arrancar() {
        if (!Config.leido)
            return;
        if (!on && c.gmPrev) {
            _apagar(c.gmPrev);
            Core.queryDisplay();
        }
        _auto();
    }

    function _auto() {
        if (hayJuego && c.jAuto === "si" && !on)
            set(true, true);
        else if (!hayJuego && auto)
            set(false, false);
    }

    // Después: cambiar la config mientras avisa un cambio de la config la deja a medias.
    onHayJuegoChanged: Qt.callLater(_auto)
    on_JAutoChanged: Qt.callLater(_auto)
    on_LeidoChanged: Qt.callLater(_arrancar)
    // La marca se borró por otro lado (Restablecer): se apaga y vuelve lo del núcleo.
    on_GmPrevChanged: {
        if (on && !c.gmPrev) {
            on = false;
            const marca = _marca;
            // Después: cambiar la config mientras avisa un cambio de la config la deja a medias.
            Qt.callLater(() => _apagar(marca));
        }
    }
    Component.onCompleted: Qt.callLater(_arrancar)

    Connections {
        target: Core

        function onPowerChanged() {
            root._alNucleo();
        }

        function onDisplayChanged() {
            root._alNucleo();
        }

        // El núcleo volvió a arrancar (y empieza sin monitores): se los vuelve a pedir.
        function onStarted() {
            if (root.on || root._vuelta)
                Core.queryDisplay();
        }
    }
}
