import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Greetd
import "greeter.js" as G
import "../overlays/lock.js" as L

// Lo que pasa en la pantalla de inicio, sin Wayland: quién entra, con qué sesión, lo escrito y la
// consulta a greetd. Las mismas reglas que el bloqueo (LockState): solo arranca una sesión si
// greetd dice que la contraseña es correcta (`readyToLaunch` de un intento propio), y la
// contraseña vive solo en `pw`, no se guarda en ningún archivo ni sale en un log, y se borra
// apenas se le manda a greetd (y en cualquier final del intento).
QtObject {
    id: st

    // Vista previa (Ajustes, `SMOOTY_GREETER_PREVIEW=1`): no le habla a greetd ni escribe nada.
    property bool preview: false

    // Las personas que pueden entrar (`G.users`) y las sesiones instaladas (`G.sessions`).
    property var users: []
    property var sessions: []
    // La sesión predeterminada (la de Ajustes) y si se recuerda la última persona y su sesión.
    property string defaultSession: Look.session
    property bool remember: Look.remember
    // Lo leído de `state.json`.
    property var saved: G.readState("")
    // Las personas con foto en AccountsService.
    property var photos: []

    property int userIndex: -1
    readonly property var current: userIndex >= 0 && userIndex < users.length ? users[userIndex] : null
    readonly property string user: current ? current.name : ""
    // Lo que se muestra: el nombre completo, o el de usuario.
    readonly property string userLabel: current ? current.gecos || current.name : ""
    property string session: ""

    property string pw: ""
    // Una forma por carácter, como `lkeys()` del prototipo.
    property var shapes: []
    // greetd está verificando (o la sesión se está por lanzar): las teclas no escriben.
    property bool busy: false
    // Intentos fallidos: cada uno hace temblar el campo.
    property int bad: 0
    property string msg: ""
    // greetd aceptó la contraseña: la tarjeta se achica y se desvanece (`.go`).
    property bool leaving: false

    // Hay que cerrar Quickshell: Esc en la vista previa, o greetd ya tiene la sesión.
    signal quit

    readonly property string cache: "/var/cache/smooty-greeter"
    readonly property string _noVerify: Look.t("No se pudo verificar la contraseña.")

    // Ya se le contestó a greetd en este intento: una segunda pregunta secreta no se contesta.
    property bool _answered: false
    // `msg` es un aviso informativo de PAM (no un error): el final del intento lo reemplaza.
    property bool _info: false
    property bool _launching: false
    property bool _closing: false
    property bool _userChosen: false
    property bool _sessionChosen: false

    // Vuelve a elegir persona y sesión con lo que se leyó, salvo lo que ya se eligió a mano. Con
    // algo escrito no cambia de persona.
    function refresh() {
        if (busy)
            return;
        const memory = remember ? saved : null;
        if ((!_userChosen && pw === "") || userIndex < 0 || userIndex >= users.length)
            userIndex = G.firstUser(users, memory);
        if (!_sessionChosen || !sessions.some(s => s.name === session))
            session = G.pickSession(sessions, memory, user, defaultSession);
    }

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

    // Esc: en la vista previa, sale. Si no, borra lo escrito o corta la consulta a greetd (no
    // cuenta como intento). Con la sesión ya aceptada no hace nada.
    function esc() {
        if (preview) {
            quit();
            return;
        }
        if (!busy) {
            _set("");
            return;
        }
        if (_launching)
            return;
        Greetd.cancelSession();
        _fail("", false);
    }

    function submit() {
        if (busy || pw === "")
            return;
        if (preview) {
            msg = Look.t("Vista previa: acá se iniciaría la sesión.");
            pw = "";
            _vaciar.restart();
            return;
        }
        if (user === "")
            return;
        if (!_session()) {
            msg = Look.t("No hay sesiones instaladas.");
            return;
        }
        busy = true;
        msg = "";
        _info = false;
        _answered = false;
        if (!Greetd.available) {
            _fail(_noVerify);
            return;
        }
        // Una sesión de greetd que quedó abierta se cierra antes de empezar otra.
        if (Greetd.state !== GreetdState.Inactive)
            Greetd.cancelSession();
        Greetd.createSession(user);
    }

    // Clic en el nombre: la persona siguiente. Lo escrito se borra.
    function nextUser() {
        if (busy || users.length === 0)
            return;
        userIndex = (userIndex + 1) % users.length;
        _userChosen = true;
        _sessionChosen = false;
        _vaciar.stop();
        _set("");
        shapes = [];
        msg = "";
        session = G.pickSession(sessions, remember ? saved : null, user, defaultSession);
    }

    function chooseSession(name) {
        if (busy || !sessions.some(s => s.name === name))
            return;
        session = name;
        _sessionChosen = true;
    }

    // Suspender, reiniciar o apagar (`suspend`, `reboot`, `poweroff`).
    function power(action) {
        if (_launching)
            return;
        if (preview)
            msg = Look.t("En la vista previa no se suspende, reinicia ni apaga el equipo.");
        else
            Quickshell.execDetached(["systemctl", action]);
    }

    function _session() {
        return sessions.find(s => s.name === session) || null;
    }

    // Cualquier final que no sea el éxito: se borra lo escrito y las formas se van un rato después.
    // `why` va al mensaje si PAM no dejó uno propio; `counts` (por defecto sí) lo cuenta como
    // intento fallido, y eso hace temblar el campo.
    function _fail(why, counts) {
        if (!busy)
            return;
        // "Iniciando…" y los avisos informativos ya no valen.
        if (_launching || _info)
            msg = "";
        _info = false;
        if (why && msg === "")
            msg = why;
        busy = false;
        _answered = false;
        _launching = false;
        leaving = false;
        _salir.stop();
        if (counts !== false)
            bad++;
        pw = "";
        _vaciar.restart();
    }

    function _launch() {
        const s = _session();
        if (!_launching || !s || Greetd.state !== GreetdState.ReadyToLaunch) {
            Greetd.cancelSession();
            _fail(_noVerify);
            return;
        }
        // Quickshell no sale solo: antes se anota `launched` (ver onLaunched).
        Greetd.launch(G.command(s.exec), G.env(s), false);
    }

    readonly property Connections _greetd: Connections {
        target: Greetd
        enabled: !st.preview

        function onAuthMessage(message, error, responseRequired, echoResponse) {
            if (!st.busy || st._launching)
                return;
            // Los avisos de PAM (`error`) quedan; los informativos se ven hasta el próximo final.
            if (!responseRequired && message !== "") {
                st.msg = message;
                st._info = !error;
            }
            if (!responseRequired)
                return;
            // Una pregunta que se contesta a la vista (un usuario, un código) no es la
            // contraseña, y una segunda pregunta secreta tampoco: no se contestan y se corta.
            if (echoResponse || st._answered || st.pw === "") {
                if (st._answered && !echoResponse) {
                    st.msg = G.secondPrompt(message, st._info ? "" : st.msg, Look.t);
                    st._info = false;
                }
                Greetd.cancelSession();
                st._fail(st._noVerify);
                return;
            }
            st._answered = true;
            const p = st.pw;
            st.pw = "";
            Greetd.respond(p);
        }

        function onAuthFailure(message) {
            if (!st.busy || st._launching)
                return;
            Greetd.cancelSession();
            st._fail(Look.t("Contraseña incorrecta. Probá de nuevo."));
        }

        function onError(message) {
            st._fail(st._noVerify);
        }

        // Solo el éxito de un intento propio, de la persona que se eligió, lanza la sesión.
        function onReadyToLaunch() {
            if (!st.busy || st._launching)
                return;
            const s = st._session();
            if (Greetd.user !== st.user || !s) {
                Greetd.cancelSession();
                st._fail(st._noVerify);
                return;
            }
            st.pw = "";
            st._launching = true;
            st.leaving = true;
            st.msg = Look.t("Iniciando {0}…", s.name);
            if (st.remember)
                st._state.setText(JSON.stringify(G.remember(st.saved, st.user, s.name)) + "\n");
            // greetd espera que el greeter salga enseguida después de `launch`: la animación va antes.
            st._salir.interval = Look.still ? 0 : 650;
            st._salir.restart();
        }

        function onLaunched() {
            if (!st._launching)
                return;
            // Para `smooty-greeter`: el compositor que se cierra ahora no es una falla.
            st._cierre.restart();
            st._marca.setText(String(Date.now()) + "\n");
        }
    }

    readonly property Timer _vaciar: Timer {
        interval: 350
        onTriggered: st.shapes = L.grow(st.shapes, Math.min(st.pw.length, L.MAX))
    }

    readonly property Timer _salir: Timer {
        onTriggered: st._launch()
    }

    // Sale una sola vez, cuando la marca quedó escrita (o no se pudo escribir).
    function _close() {
        if (_closing)
            return;
        _closing = true;
        _cierre.stop();
        quit();
    }

    // Si la marca no termina de escribirse, se sale igual: greetd está esperando.
    readonly property Timer _cierre: Timer {
        interval: 2000
        onTriggered: st._close()
    }

    // Para `smooty-greeter`: la ventana de la pantalla de inicio se abrió. Si esta marca no
    // aparece a tiempo, abre tuigreet. Se anota una sola vez (el mismo texto no se reescribe).
    readonly property string _abierta: String(Date.now()) + "\n"

    function ready() {
        if (!preview)
            _listo.setText(_abierta);
    }

    readonly property FileView _listo: FileView {
        path: st.preview ? "" : st.cache + "/ready"
        printErrors: false
    }

    readonly property FileView _marca: FileView {
        path: st.preview ? "" : st.cache + "/launched"
        printErrors: false
        onSaved: st._close()
        onSaveFailed: st._close()
    }

    readonly property FileView _state: FileView {
        path: st.preview ? "" : st.cache + "/state.json"
        printErrors: false
        onLoaded: {
            st.saved = G.readState(text());
            st.refresh();
        }
    }

    readonly property FileView _passwd: FileView {
        path: "/etc/passwd"
        onLoaded: {
            st.users = G.users(text());
            st.refresh();
        }
    }

    // Los .desktop de las sesiones, de una vez: cada uno empieza con `\x1e<ruta>`.
    readonly property Process _sessions: Process {
        running: true
        command: ["sh", "-c", "for f in /usr/share/wayland-sessions/*.desktop; do [ -r \"$f\" ] && printf '\\036%s\\n' \"$f\" && cat \"$f\"; done; true"]
        stdout: StdioCollector {
            onStreamFinished: {
                st.sessions = G.sessions(G.splitFiles(text));
                st.refresh();
            }
        }
    }

    readonly property Process _photos: Process {
        running: true
        command: ["sh", "-c", "cd /var/lib/AccountsService/icons 2>/dev/null && for f in *; do [ -f \"$f\" ] && [ -r \"$f\" ] && printf '%s\\n' \"$f\"; done; true"]
        stdout: StdioCollector {
            onStreamFinished: st.photos = text.split("\n").filter(n => n !== "")
        }
    }

    onDefaultSessionChanged: refresh()
    onRememberChanged: refresh()
}
