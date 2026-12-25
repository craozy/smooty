pragma Singleton
import QtQuick
import Quickshell
import "iaf.js" as F

// El dictado, siempre local: el núcleo graba el micrófono y lo pasa a texto con whisper.cpp; lo
// dictado se escribe donde está el foco con wtype. Super + H empieza a escuchar y otra vez
// termina, porque no todos los compositores avisan cuando se suelta una tecla (Niri no). Para
// mantener apretado, `dictate start` al apretar y `dictate stop` al soltar.
Singleton {
    id: root

    readonly property bool on: Config.c.ia.funciones.dictado === 1
    // '' (no se ve), 'escuchando', 'procesando', 'listo' o 'error'.
    property string state: ""
    // Los últimos niveles del micrófono (0 a 1), para la onda.
    property var levels: []
    // Lo dictado, y el error.
    property string text: ""
    property string error: ""
    readonly property bool shown: state !== ""
    readonly property bool busy: state === "escuchando" || state === "procesando"
    // Al bloquear se cortó un dictado: su resultado, cuando llegue, no se escribe.
    property bool _descartar: false

    function toggle() {
        if (state === "escuchando")
            stop();
        else
            start();
    }

    function start() {
        if (busy || Ctl.locked)
            return;
        // Lo que ocultaba el dictado anterior no oculta este.
        ocultar.stop();
        levels = [];
        text = "";
        error = "";
        if (!on) {
            _fallo(I18n.t("El dictado está apagado en Ajustes → Inteligencia artificial."));
            return;
        }
        state = "escuchando";
        // Sin núcleo, Core avisa con un `dictated` de error.
        Core.dictate(true);
    }

    // Termina de escuchar y lo pasa a texto.
    function stop() {
        if (state !== "escuchando")
            return;
        state = "procesando";
        Core.dictate(false);
    }

    function _fallo(msg) {
        error = msg;
        state = "error";
        ocultar.interval = 4000;
        ocultar.restart();
    }

    function _evento(ev) {
        // Lo que se cortó al bloquear: ni su paso a texto ni su resultado (que llega antes que
        // cualquier dictado nuevo: el núcleo atiende de a uno).
        if (_descartar) {
            if (ev.state === "listo" || ev.state === "error") {
                _descartar = false;
                descarte.stop();
            }
            if (ev.state !== "escuchando" || state !== "escuchando")
                return;
        } else if (ev.state === "escuchando" && !busy && !Ctl.locked) {
            // El núcleo empezó a escuchar (un pedido que estaba en cola): se ve el OSD.
            ocultar.stop();
            levels = [];
            text = "";
            error = "";
            state = "escuchando";
        }
        if (!busy)
            return;
        switch (ev.state) {
        case "escuchando":
            if (state === "escuchando")
                levels = F.pushLevel(levels, ev.level);
            return;
        case "procesando":
            state = "procesando";
            return;
        case "listo":
            text = F.dictText(ev.text);
            state = "listo";
            if (text !== "") {
                escribir.enviar(F.TYPE, text);
            }
            ocultar.interval = Motion.still ? 1 : 1200;
            ocultar.restart();
            return;
        case "error":
            _fallo(I18n.msg(ev.error || ""));
            return;
        }
    }

    // Al bloquearse la sesión deja de escuchar, y lo que se estaba pasando a texto no se escribe
    // (no hay cómo cancelarlo en el núcleo: se descarta).
    Connections {
        target: Ctl

        function onLockedChanged() {
            if (!Ctl.locked || !root.busy)
                return;
            const escuchaba = root.state === "escuchando";
            root.state = "";
            root._descartar = true;
            descarte.restart();
            if (escuchaba)
                Core.dictate(false);
        }
    }

    Connections {
        target: Core

        function onDictated(ev) {
            root._evento(ev);
        }
    }

    Timer {
        id: ocultar
        onTriggered: root.state = ""
    }

    // Si lo descartado nunca termina (el núcleo se reinició), deja de esperarlo: el núcleo tarda
    // como mucho 2 minutos en pasar a texto.
    Timer {
        id: descarte
        interval: 130000
        onTriggered: root._descartar = false
    }

    // Lo que no se pudo escribir queda copiado, y se avisa. El aviso va antes: si tampoco se
    // puede copiar, el que queda es ese.
    function _copiar() {
        _fallo(I18n.t("No se pudo escribir con wtype: el texto quedó copiado."));
        copiar.enviar(F.COPY, text);
    }

    function _sinCopiar() {
        _fallo(I18n.t("No se pudo escribir con wtype ni copiar con wl-copy."));
    }

    // Escribe lo dictado. Sin wtype (no arranca o falla), queda copiado.
    Entrada {
        id: escribir
        objectName: "dictado-escribir"
        onFallo: root._copiar()
        onExited: code => {
            if (code !== 0)
                root._copiar();
        }
    }

    Entrada {
        id: copiar
        objectName: "dictado-copiar"
        onFallo: root._sinCopiar()
        onExited: code => {
            if (code !== 0)
                root._sinCopiar();
        }
    }
}
