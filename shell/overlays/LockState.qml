import QtQuick
import Quickshell.Services.Pam
import "../core"
import "lock.js" as L

// Lo que pasa en la pantalla de bloqueo, sin Wayland: lo escrito, sus formas y la consulta a PAM.
// Solo un `PamResult.Success` desbloquea; con cualquier otra cosa la sesión sigue bloqueada.
// La contraseña vive solo en `pw`: no se guarda en ningún archivo ni sale en un log.
QtObject {
    id: st

    property string pw: ""
    // Una forma por carácter, como `keys()` del prototipo.
    property var shapes: []
    // PAM está verificando: las teclas no hacen nada.
    property bool busy: false
    // El último error de PAM, como el de faillock.
    property string msg: ""
    // Intentos fallidos: cada uno hace temblar las formas.
    property int bad: 0

    signal unlocked

    function _set(p) {
        pw = p;
        shapes = L.grow(shapes, Math.min(pw.length, L.MAX));
    }

    function type(text) {
        if (!busy)
            _set(L.edit(pw, "text", text));
    }

    function back() {
        if (!busy)
            _set(L.edit(pw, "back"));
    }

    // Esc: borra lo escrito. Mientras PAM verifica, corta la consulta (no cuenta como intento).
    // Si PAM ya terminó (Success, la pantalla se está yendo), no hace nada.
    function clear() {
        if (!busy) {
            _set(L.edit(pw, "clear"));
            return;
        }
        if (!pam.active)
            return;
        pam.abort();
        _fail("", false);
    }

    function submit() {
        if (busy || pw === "")
            return;
        busy = true;
        msg = "";
        if (!pam.start())
            _fail(_noPam);
    }

    // Vuelve al principio, para el próximo bloqueo.
    function reset() {
        _vaciar.stop();
        if (pam.active)
            pam.abort();
        pw = "";
        shapes = [];
        busy = false;
        msg = "";
    }

    readonly property string _noPam: I18n.t("No se pudo verificar la contraseña.")

    // Cualquier final que no sea Success: se borra lo escrito y las formas se van un rato después.
    // `why` va al mensaje si PAM no dejó uno propio; `counts` (por defecto sí) lo cuenta como
    // intento fallido, y eso hace temblar las formas.
    function _fail(why, counts) {
        if (!busy)
            return;
        if (why && msg === "")
            msg = why;
        busy = false;
        if (counts !== false)
            bad++;
        pw = "";
        _vaciar.restart();
    }

    // Usa la configuración `login` del sistema, la de fábrica de PamContext.
    readonly property PamContext _pam: PamContext {
        id: pam
        objectName: "pam"

        onPamMessage: {
            if (!st.busy)
                return;
            if (pam.messageIsError)
                st.msg = pam.message;
            if (!pam.responseRequired)
                return;
            // Una pregunta que se contesta a la vista (un usuario, un código) no es la contraseña:
            // no se le manda y la consulta se corta.
            if (pam.responseVisible) {
                pam.abort();
                st._fail(st._noPam);
            } else {
                pam.respond(st.pw);
            }
        }

        onCompleted: result => {
            if (!st.busy)
                return;
            if (result === PamResult.Success)
                st.unlocked();
            else
                st._fail();
        }

        // No pudo ni preguntar (PAM roto o mal configurado): sigue bloqueada y se puede reintentar.
        onError: () => st._fail(st._noPam)
    }

    readonly property Timer _vaciar: Timer {
        interval: 350
        onTriggered: st.shapes = L.grow(st.shapes, Math.min(st.pw.length, L.MAX))
    }
}
