pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io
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
                escribir.command = F.typeCommand(text);
                escribir.running = true;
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

    // Escribe lo dictado. Sin wtype, queda copiado y se avisa.
    Process {
        id: escribir
        objectName: "dictado-escribir"
        onExited: code => {
            if (code === 0)
                return;
            Quickshell.execDetached(["wl-copy", "--", root.text]);
            root._fallo(I18n.t("No se pudo escribir con wtype: el texto quedó copiado."));
        }
    }
}
