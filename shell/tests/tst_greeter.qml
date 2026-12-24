import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import Quickshell.Services.Greetd
import "../greeter"

// La pantalla de inicio: solo un éxito de greetd arranca una sesión, la contraseña se borra
// después de cada intento y la vista previa nunca le habla a greetd.
TestCase {
    id: caso
    name: "Inicio"
    when: windowShown
    width: 1200
    height: 800
    // TestCase es invisible por defecto y así no recibe el teclado.
    visible: true

    property QtObject st: null
    property Item vista: null

    readonly property var usuarios: [
        { name: "sofia", uid: 1000, gecos: "Sofía Pérez" },
        { name: "invitado", uid: 1001, gecos: "" }
    ]
    readonly property var sesiones: [
        { name: "Hyprland", exec: "Hyprland", id: "hyprland", desktop: "Hyprland" },
        { name: "Niri", exec: "niri-session %U", id: "niri", desktop: "" },
        { name: "Sway", exec: "sway", id: "sway", desktop: "sway" }
    ]
    readonly property string cache: "/var/cache/smooty-greeter"

    Component {
        id: estado

        GreeterState {}
    }

    Component {
        id: pantalla

        GreeterView {
            width: 1200
            height: 800
        }
    }

    SignalSpy {
        id: sale
        signalName: "quit"
    }

    SignalSpy {
        id: medio
        signalName: "pressed"
    }

    // De acá se copia algo para probar que no se pega.
    TextInput {
        id: fuente
        x: 600
        y: 600
        width: 100
        height: 20
        text: "secreto"
    }

    function todos(item, tipo) {
        const out = [];
        const buscar = it => {
            if (it instanceof tipo)
                out.push(it);
            for (let i = 0; i < it.children.length; i++)
                buscar(it.children[i]);
        };
        buscar(item);
        return out;
    }

    function formas() {
        return todos(findChild(vista, "teclas"), Forma).length;
    }

    function tipear(texto) {
        for (const ch of texto)
            keyClick(ch);
    }

    // Arma un estado con usuarios, sesiones y lo recordado, como si ya se hubieran leído.
    function armar(props) {
        st = estado.createObject(caso, Object.assign({ users: usuarios, sessions: sesiones, defaultSession: "niri" }, props || {}));
        st.refresh();
        sale.clear();
        sale.target = st;
        medio.clear();
        vista = pantalla.createObject(caso, { st: st });
        vista.forceActiveFocus();
        waitForRendering(vista);
    }

    function init() {
        Greetd.reiniciar();
        Quickshell.ejecutado = [];
        Stub.escrituras = [];
        Stub.procesos = [];
        Look.apply("");
        armar();
    }

    function cleanup() {
        if (vista)
            vista.destroy();
        if (st)
            st.destroy();
        vista = null;
        st = null;
        // Que el estado viejo ya no escuche a Greetd en el test siguiente.
        wait(0);
    }

    // Un intento con la contraseña: greetd pide el secreto y se le contesta.
    function intentar(pw) {
        tipear(pw);
        keyClick(Qt.Key_Return);
        compare(Greetd.sesiones[Greetd.sesiones.length - 1], st.user);
        Greetd.pedir("Password: ", false);
    }

    function test_only_success_launches() {
        compare(st.user, "sofia");
        compare(st.session, "Niri");
        intentar("mal");
        compare(Greetd.respuestas, ["mal"]);
        Greetd.rechazar();
        compare(Greetd.lanzados.length, 0);
        intentar("otra");
        Greetd.fallar("no se pudo abrir la sesión");
        compare(Greetd.lanzados.length, 0);
        compare(st.msg, "No se pudo verificar la contraseña.");
        // Un readyToLaunch que nadie pidió (sin intento en curso) tampoco lanza.
        Greetd.state = 2;
        Greetd.readyToLaunch();
        wait(50);
        compare(Greetd.lanzados.length, 0);
        Greetd.state = 0;
        // Ahora sí: greetd dice que es correcta.
        intentar("secreto");
        compare(Greetd.respuestas, ["mal", "otra", "secreto"]);
        Greetd.aprobar();
        compare(st.msg, "Iniciando Niri…");
        verify(st.leaving);
        tryVerify(() => Greetd.lanzados.length === 1, 2000);
        // greetd corre `/bin/sh -c "exec " + lista.join(" ")`: cada argumento va entre comillas.
        compare(Greetd.lanzados[0].command, ["'niri-session'"]);
        compare(Greetd.lanzados[0].env, ["XDG_SESSION_TYPE=wayland", "XDG_SESSION_DESKTOP=niri"]);
        // Quickshell no sale solo: primero se anota `launched`.
        compare(Greetd.lanzados[0].quit, false);
        compare(Greetd.rechazadas, 0);
        compare(sale.count, 0);
        Greetd.confirmar();
        const marca = Stub.archivos[cache + "/launched"];
        verify(marca);
        verify(marca.disco !== "");
        compare(sale.count, 1);
        // Lo que se recuerda: la persona y su sesión.
        compare(JSON.parse(Stub.archivos[cache + "/state.json"].disco), { version: 1, user: "sofia", sessions: { sofia: "Niri" } });
    }

    // greetd rechaza la sesión elegida después de aceptar la contraseña: vuelve la tarjeta.
    function test_launch_error_comes_back() {
        intentar("abc");
        Greetd.aprobar();
        tryVerify(() => Greetd.lanzados.length === 1, 2000);
        Greetd.fallar("no se pudo arrancar la sesión");
        compare(st.msg, "No se pudo verificar la contraseña.");
        verify(!st.leaving);
        verify(!st.busy);
        compare(sale.count, 0);
        tipear("x");
        compare(st.pw, "x");
    }

    function test_password_cleared_after_failure() {
        intentar("abcd");
        // Apenas se contesta, la contraseña deja de estar en memoria.
        compare(st.pw, "");
        verify(st.busy);
        Greetd.rechazar();
        compare(st.pw, "");
        verify(!st.busy);
        compare(st.bad, 1);
        compare(st.msg, "Contraseña incorrecta. Probá de nuevo.");
        verify(Greetd.cancelaciones >= 1);
        tryVerify(() => st.shapes.length === 0, 1000);
        tryVerify(() => formas() === 0, 1000);
        // Se puede volver a escribir.
        tipear("xy");
        compare(st.pw, "xy");
    }

    function test_error_message_from_pam_is_kept() {
        tipear("abcd");
        keyClick(Qt.Key_Return);
        Greetd.authMessage("La cuenta está bloqueada por 10 minutos.", true, false, false);
        Greetd.rechazar();
        compare(st.msg, "La cuenta está bloqueada por 10 minutos.");
        compare(st.pw, "");
    }

    function test_visible_prompt_is_refused() {
        tipear("abcd");
        keyClick(Qt.Key_Return);
        Greetd.pedir("Usuario: ", true);
        compare(Greetd.respuestas, []);
        compare(Greetd.cancelaciones, 1);
        compare(st.msg, "No se pudo verificar la contraseña.");
        verify(!st.busy);
        compare(st.pw, "");
        Greetd.aprobar();
        wait(50);
        compare(Greetd.lanzados.length, 0);
    }

    // Una segunda pregunta secreta en el mismo intento (por ejemplo, una contraseña nueva) no se
    // contesta con la misma.
    function test_second_secret_prompt_is_refused() {
        intentar("abcd");
        Greetd.pedir("New password: ", false);
        compare(Greetd.respuestas, ["abcd"]);
        compare(Greetd.cancelaciones, 1);
        compare(st.msg, "Tu contraseña venció: cambiala desde una consola.");
        verify(!st.busy);
        compare(st.pw, "");
        // Otra pregunta secreta cualquiera: se muestra lo que preguntó PAM.
        intentar("abcd");
        Greetd.pedir("Código de verificación: ", false);
        compare(Greetd.respuestas, ["abcd", "abcd"]);
        compare(st.msg, "Código de verificación:");
        verify(!st.busy);
    }

    // Los avisos informativos de PAM se ven en la línea del mensaje, hasta el final del intento.
    function test_pam_info_is_shown() {
        tipear("abcd");
        keyClick(Qt.Key_Return);
        Greetd.authMessage("Apoyá el dedo en el lector.", false, false, false);
        compare(st.msg, "Apoyá el dedo en el lector.");
        Greetd.pedir("Password: ", false);
        Greetd.rechazar();
        compare(st.msg, "Contraseña incorrecta. Probá de nuevo.");
    }

    // Ni con el teclado ni con el botón del medio se pega nada en la contraseña.
    function test_paste_does_not_reach_the_password() {
        const entrada = findChild(vista, "entrada");
        fuente.selectAll();
        fuente.copy();
        vista.forceActiveFocus();
        verify(entrada.activeFocus);
        keyClick(Qt.Key_Insert, Qt.ShiftModifier);
        compare(st.pw, "");
        keyClick(Qt.Key_V, Qt.ControlModifier);
        compare(st.pw, "");
        compare(entrada.text, "");
    }

    // El botón del medio pegaría la selección primaria: el campo está fuera de la vista, tiene su
    // propia tapa, y en toda la vista otra tapa se lo queda.
    function test_middle_button_never_reaches_the_field() {
        const entrada = findChild(vista, "entrada");
        const p = entrada.mapToItem(vista, 0, 0);
        verify(p.x < 0 && p.y < 0, p.x + "," + p.y);
        const propia = findChild(entrada, "sinMedioCampo");
        verify(propia);
        compare(propia.acceptedButtons, Qt.MiddleButton);
        medio.target = findChild(vista, "sinMedio");
        mouseClick(vista, 600, 100, Qt.MiddleButton);
        mouseClick(findChild(vista, "entrar"), 5, 5, Qt.MiddleButton);
        compare(medio.count, 2);
        compare(st.pw, "");
        compare(Greetd.sesiones, []);
        verify(entrada.activeFocus);
        // El izquierdo sigue llegando a los botones.
        tipear("ab");
        mouseClick(findChild(vista, "entrar"));
        compare(Greetd.sesiones, ["sofia"]);
    }

    function test_esc_while_checking_cancels() {
        intentar("abcd");
        keyClick(Qt.Key_Escape);
        compare(Greetd.cancelaciones, 1);
        verify(!st.busy);
        compare(st.bad, 0);
        Greetd.aprobar();
        wait(50);
        compare(Greetd.lanzados.length, 0);
        // Sin intento en curso, Esc borra lo escrito.
        tipear("xy");
        keyClick(Qt.Key_Escape);
        compare(st.pw, "");
        compare(Greetd.cancelaciones, 1);
    }

    // Para `smooty-greeter`: la ventana abierta se anota en `ready`, una sola vez; la vista previa
    // no escribe nada.
    function test_ready_mark() {
        st.ready();
        const marca = Stub.archivos[cache + "/ready"];
        verify(marca);
        verify(marca.disco !== "");
        const veces = marca.guardados;
        st.ready();
        compare(marca.guardados, veces);
        cleanup();
        Stub.escrituras = [];
        armar({ preview: true });
        st.ready();
        compare(Stub.escrituras, []);
    }

    function test_preview_never_calls_greetd() {
        cleanup();
        armar({ preview: true });
        tipear("abc");
        keyClick(Qt.Key_Return);
        compare(st.msg, "Vista previa: acá se iniciaría la sesión.");
        compare(st.pw, "");
        mouseClick(findChild(vista, "usuario"));
        compare(st.user, "invitado");
        mouseClick(findChild(vista, "apagar"));
        compare(Quickshell.ejecutado, []);
        compare(st.msg, "En la vista previa no se suspende, reinicia ni apaga el equipo.");
        keyClick(Qt.Key_Escape);
        compare(sale.count, 1);
        compare(Greetd.sesiones, []);
        compare(Greetd.respuestas, []);
        compare(Greetd.cancelaciones, 0);
        compare(Greetd.lanzados, []);
        compare(Stub.escrituras, []);
    }

    function test_switch_user_resets_password() {
        tipear("abc");
        compare(st.shapes.length, 3);
        mouseClick(findChild(vista, "usuario"));
        compare(st.user, "invitado");
        compare(st.pw, "");
        compare(st.shapes, []);
        compare(st.msg, "");
        mouseClick(findChild(vista, "usuario"));
        compare(st.user, "sofia");
        // Mientras greetd verifica, no se cambia de persona.
        intentar("abc");
        mouseClick(findChild(vista, "usuario"));
        compare(st.user, "sofia");
    }

    function test_shapes_cap_24_password_512() {
        tipear("x".repeat(30));
        compare(st.pw.length, 30);
        compare(st.shapes.length, 24);
        tryVerify(() => formas() === 24);
        const entrada = findChild(vista, "entrada");
        entrada.insert(0, "y".repeat(600));
        compare(st.pw.length, 512);
        compare(st.shapes.length, 24);
        keyClick(Qt.Key_Backspace);
        compare(st.pw.length, 511);
    }

    // La contraseña entra por un TextInput invisible, como en el bloqueo: así llegan las tildes
    // con tecla muerta, compose y los métodos de entrada. Lo que recibe pasa a `st.pw` y no queda en él.
    function test_password_goes_through_a_hidden_text_input() {
        const entrada = findChild(vista, "entrada");
        verify(entrada instanceof TextInput);
        verify(entrada.activeFocus);
        compare(entrada.echoMode, TextInput.Password);
        compare(entrada.opacity, 0);
        tipear("ab");
        compare(st.pw, "ab");
        compare(entrada.text, "");
        verify(!entrada.canUndo);
        entrada.insert(entrada.cursorPosition, "á");
        compare(st.pw, "abá");
        compare(entrada.text, "");
        // Con Ctrl o Alt no se escribe.
        keyClick(Qt.Key_V, Qt.ControlModifier);
        compare(st.pw, "abá");
        keyClick(Qt.Key_Tab);
        mouseClick(vista, 10, 10);
        mouseClick(findChild(vista, "entrar"));
        verify(entrada.activeFocus);
        compare(Greetd.sesiones, ["sofia"]);
    }

    function test_session_choice_and_memory() {
        cleanup();
        armar({ saved: { user: "invitado", sessions: { invitado: "Sway", sofia: "Hyprland" } } });
        // Recuerda a la última persona y su sesión.
        compare(st.user, "invitado");
        compare(st.session, "Sway");
        mouseClick(findChild(vista, "usuario"));
        compare(st.session, "Hyprland");
        st.chooseSession("Niri");
        compare(st.session, "Niri");
        intentar("abc");
        Greetd.aprobar();
        tryVerify(() => Greetd.lanzados.length === 1, 2000);
        compare(Greetd.lanzados[0].command, ["'niri-session'"]);
        compare(JSON.parse(Stub.archivos[cache + "/state.json"].disco).sessions,
            { invitado: "Sway", sofia: "Niri" });
    }

    function test_without_remember_nothing_is_kept() {
        cleanup();
        armar({ remember: false, saved: { user: "invitado", sessions: { invitado: "Sway" } } });
        compare(st.user, "sofia");
        mouseClick(findChild(vista, "usuario"));
        compare(st.session, "Niri");
        intentar("abc");
        Greetd.aprobar();
        tryVerify(() => Greetd.lanzados.length === 1, 2000);
        compare(Stub.escrituras.filter(p => p.endsWith("state.json")), []);
    }

    function test_unavailable_greetd_fails() {
        Greetd.available = false;
        tipear("abc");
        keyClick(Qt.Key_Return);
        compare(Greetd.sesiones, []);
        compare(st.msg, "No se pudo verificar la contraseña.");
        verify(!st.busy);
    }

    function test_power_buttons_run_systemctl() {
        mouseClick(findChild(vista, "suspender"));
        mouseClick(findChild(vista, "reiniciar"));
        mouseClick(findChild(vista, "apagar"));
        compare(Quickshell.ejecutado, [["systemctl", "suspend"], ["systemctl", "reboot"], ["systemctl", "poweroff"]]);
    }

    // Lee los usuarios, las sesiones y lo recordado de sus archivos.
    function test_reads_its_files() {
        cleanup();
        Stub.procesos = [];
        st = estado.createObject(caso);
        const passwd = Stub.archivos["/etc/passwd"];
        passwd.disco = "sofia:x:1000:1000:Sofía:/home/sofia:/bin/bash\nana:x:1001:1001::/home/ana:/bin/zsh\n";
        passwd.reload();
        const guardado = Stub.archivos[cache + "/state.json"];
        guardado.disco = '{"user":"ana","sessions":{"ana":"Sway"}}';
        guardado.reload();
        const lista = Stub.procesos.filter(p => p.command.join(" ").indexOf("wayland-sessions") >= 0);
        compare(lista.length, 1);
        const salida = lista[0].stdout;
        salida.text = "\x1e/usr/share/wayland-sessions/sway.desktop\n[Desktop Entry]\nName=Sway\nExec=sway\n"
            + "\x1e/usr/share/wayland-sessions/niri.desktop\n[Desktop Entry]\nName=Niri\nExec=niri-session\n";
        salida.streamFinished();
        compare(st.users.map(u => u.name), ["sofia", "ana"]);
        compare(st.sessions.map(s => s.name), ["Niri", "Sway"]);
        compare(st.user, "ana");
        compare(st.session, "Sway");
        vista = pantalla.createObject(caso, { st: st });
    }

    function test_look_from_greeter_json() {
        // Sin vista: no tiene que cargar un fondo que no existe.
        cleanup();
        const archivo = Stub.archivos["/var/lib/smooty/greeter/greeter.json"];
        verify(archivo);
        archivo.disco = JSON.stringify({ version: 1, dark: true, colors: { surface: "#000000", pri: "#ff0000" }, wallpaper: "wallpaper.jpg", redondez: 50, session: "Sway", remember: false });
        archivo.reload();
        compare(Look.surface, "#000000");
        compare(Look.pri, "#ff0000");
        compare(Look.wallpaper, "file:///var/lib/smooty/greeter/wallpaper.jpg");
        compare(Look.rk, .5);
        compare(Look.session, "Sway");
        verify(!Look.remember);
        archivo.existe = false;
        archivo.reload();
        compare(Look.surface, "#100c16");
        compare(Look.wallpaper, "");
        verify(Look.remember);
    }

    // En los otros monitores, solo el fondo y la hora.
    function test_card_only_where_asked() {
        verify(findChild(vista, "tarjeta").visible);
        verify(findChild(vista, "pie").visible);
        const otra = pantalla.createObject(caso, { st: st, card: false });
        verify(!findChild(otra, "tarjeta").visible);
        verify(!findChild(otra, "pie").visible);
        verify(findChild(otra, "hora").visible);
        otra.destroy();
    }

    // El nombre completo (GECOS), los mensajes de PAM y los nombres de sesión vienen de afuera:
    // se muestran tal cual, nunca como texto enriquecido.
    function test_external_text_is_plain() {
        cleanup();
        armar({ users: [{ name: "ana", uid: 1000, gecos: "<img src='file:///etc/shadow'>Ana" }] });
        st.msg = "<b>hola</b>";
        // El nombre, su inicial y el mensaje.
        const textos = todos(vista, Text).filter(t => t.text.indexOf("<") >= 0);
        compare(textos.length, 3);
        for (const t of textos)
            compare(t.textFormat, Text.PlainText);
    }

    function test_no_demo_text() {
        for (const t of todos(vista, Text))
            verify(!/Demo|«mal»/.test(t.text), t.text);
    }
}
