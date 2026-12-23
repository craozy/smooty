import QtQuick

// El test contesta con `completed(...)`, `error(...)` y `pamMessage()`, y mira `arranques`, `respuestas` y `abortos`.
QtObject {
    property string config: "login"
    property bool active: false
    property bool responseRequired: false
    property string message: ""
    property bool messageIsError: false
    property bool responseVisible: false
    // Con `falla`, `start()` no puede arrancar.
    property bool falla: false
    property int arranques: 0
    property var respuestas: []
    property int abortos: 0

    signal completed(int result)
    // Error interno de PAM (PamError).
    signal error(int error)
    signal pamMessage

    function start() {
        arranques++;
        if (falla)
            return false;
        active = true;
        return true;
    }
    function respond(r) { respuestas = respuestas.concat([r]); }
    function abort() {
        active = false;
        abortos++;
    }
}
