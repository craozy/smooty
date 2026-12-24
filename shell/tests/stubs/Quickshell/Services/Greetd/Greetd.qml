pragma Singleton
import QtQuick

// Como `Quickshell.Services.Greetd`: el test contesta con `pedir`, `aprobar`, `rechazar`, `fallar`
// y `confirmar` (o emitiendo las señales) y mira lo que se pidió en `sesiones`, `respuestas`,
// `cancelaciones` y `lanzados`. `state` sigue los valores de GreetdState. Como el real, `launch`
// solo vale en ReadyToLaunch, y `respond` solo si greetd pidió una respuesta.
QtObject {
    id: greetd

    property bool available: true
    property int state: 0
    property string user: ""

    // Usuarios de cada createSession, en orden.
    property var sesiones: []
    property var respuestas: []
    property int cancelaciones: 0
    // Cada launch: {command, env, quit}.
    property var lanzados: []
    // Llamadas que el real rechaza (launch fuera de ReadyToLaunch, respond sin pregunta).
    property int rechazadas: 0
    property bool _pregunta: false

    signal authMessage(string message, bool error, bool responseRequired, bool echoResponse)
    signal authFailure(string message)
    signal readyToLaunch
    signal launched
    signal error(string message)

    // Vuelve al principio, entre tests.
    function reiniciar() {
        available = true;
        state = 0;
        user = "";
        sesiones = [];
        respuestas = [];
        cancelaciones = 0;
        lanzados = [];
        rechazadas = 0;
        _pregunta = false;
    }

    function createSession(name) {
        sesiones = sesiones.concat([name]);
        greetd.user = name;
        state = 1;
    }

    function respond(text) {
        if (!_pregunta) {
            rechazadas++;
            return;
        }
        _pregunta = false;
        respuestas = respuestas.concat([text]);
    }

    function cancelSession() {
        cancelaciones++;
        _pregunta = false;
        state = 0;
    }

    function launch(command, env, quit) {
        if (state !== 2) {
            rechazadas++;
            return;
        }
        lanzados = lanzados.concat([{ command: command, env: env === undefined ? [] : env, quit: quit === undefined ? true : quit }]);
        state = 3;
    }

    // greetd pregunta algo: `visible` es una pregunta que se contesta a la vista.
    function pedir(texto, visible) {
        _pregunta = true;
        authMessage(texto, false, true, visible === true);
    }

    // La contraseña es correcta.
    function aprobar() {
        state = 2;
        readyToLaunch();
    }

    // La contraseña no es correcta: como el real, avisa y después termina la sesión.
    function rechazar(texto) {
        authFailure(texto === undefined ? "pam_authenticate: AUTH_ERR" : texto);
        _pregunta = false;
        state = 0;
    }

    // Un error de greetd: termina la sesión.
    function fallar(texto) {
        error(texto === undefined ? "error" : texto);
        _pregunta = false;
        state = 0;
    }

    // greetd aceptó la sesión.
    function confirmar() {
        state = 4;
        launched();
    }
}
