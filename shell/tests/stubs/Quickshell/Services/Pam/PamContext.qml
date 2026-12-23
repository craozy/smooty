import QtQuick

// El test contesta con `completed(...)`, `error(...)` y `pamMessage()`, y mira `arranques` y `respuestas`.
QtObject {
    property string config: "login"
    property bool active: false
    property bool responseRequired: false
    property string message: ""
    property bool messageIsError: false
    property int arranques: 0
    property var respuestas: []

    signal completed(int result)
    // Error interno de PAM (PamError).
    signal error(int error)
    signal pamMessage

    function start() {
        active = true;
        arranques++;
        return true;
    }
    function respond(r) { respuestas = respuestas.concat([r]); }
    function abort() { active = false; }
}
