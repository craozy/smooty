pragma Singleton
import QtQuick

// Como `Quickshell.Services.Greetd`: el test contesta emitiendo las señales y mira lo que se
// pidió en `sesiones`, `respuestas`, `cancelaciones` y `lanzados`. `state` sigue los valores de
// GreetdState (0 inactivo, 1 autenticando, 2 listo para lanzar, 3 lanzando, 4 lanzado).
QtObject {
    id: greetd

    property bool available: true
    property int state: 0
    property string user: ""

    // Usuarios de cada createSession, en orden.
    property var sesiones: []
    property var respuestas: []
    property int cancelaciones: 0
    // Cada launch: {command, env}.
    property var lanzados: []

    signal authMessage(string message, bool error, bool responseRequired, bool echoResponse)
    signal authFailure(string message)
    signal readyToLaunch
    signal launched
    signal error(string message)

    function createSession(user) {
        sesiones = sesiones.concat([user]);
        greetd.user = user;
        state = 1;
    }

    function respond(text) {
        respuestas = respuestas.concat([text]);
    }

    function cancelSession() {
        cancelaciones++;
        user = "";
        state = 0;
    }

    function launch(command, env) {
        lanzados = lanzados.concat([{ command: command, env: env === undefined ? [] : env }]);
        state = 3;
    }
}
