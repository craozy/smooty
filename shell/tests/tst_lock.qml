import QtQuick
import QtTest
import Quickshell
import Quickshell.Services.Pam
import Quickshell.Wayland
import "../core"
import "../overlays"
import "../widgets"

// La pantalla de bloqueo: solo un `Success` de PAM desbloquea, y con cualquier otra cosa sigue bloqueada.
TestCase {
    id: caso
    name: "Bloqueo"
    when: windowShown
    width: 1200
    height: 800
    // TestCase es invisible por defecto y así no recibe el teclado.
    visible: true

    property QtObject st: null
    property Item vista: null
    property QtObject pam: null

    Component {
        id: estado

        LockState {}
    }

    Component {
        id: pantalla

        LockView {
            width: 1200
            height: 800
        }
    }

    Component {
        id: bloqueo

        Lock {}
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

    SignalSpy {
        id: medio
        signalName: "pressed"
    }

    SignalSpy {
        id: abre
        signalName: "unlocked"
    }

    // Todos los objetos de un tipo dentro de `item`.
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
        return todos(vista, Blob).length;
    }

    function tipear(texto) {
        for (const ch of texto)
            keyClick(ch);
    }

    function init() {
        st = estado.createObject(caso);
        vista = pantalla.createObject(caso, { lockState: st });
        vista.forceActiveFocus();
        pam = findChild(st, "pam");
        verify(pam);
        abre.clear();
        abre.target = st;
        waitForRendering(vista);
    }

    function cleanup() {
        Motion.rebote = 50;
        vista.destroy();
        st.destroy();
        vista = null;
        st = null;
        pam = null;
        // Si un test de Lock se cortó, que no arrastre su estado al siguiente.
        Ctl.locked = false;
        while (locks.length)
            tirar(locks[0]);
        Quickshell.watchFiles = true;
    }

    property var locks: []

    // Destruye un Lock (sin desbloquear nada: eso lo decide cada test).
    function tirar(l) {
        locks = locks.filter(x => x !== l);
        l.destroy();
        wait(0);
    }

    function nuevoLock() {
        const l = bloqueo.createObject(caso);
        locks.push(l);
        return l;
    }

    // Lo escribe y lo manda, y PAM pide la contraseña.
    function intentar(texto) {
        tipear(texto);
        keyClick(Qt.Key_Return);
        pam.responseRequired = true;
        pam.pamMessage();
        pam.responseRequired = false;
    }

    function test_typing_draws_shapes() {
        tipear("abc");
        compare(st.pw, "abc");
        tryVerify(() => formas() === 3);
        keyClick(Qt.Key_Backspace);
        compare(st.pw, "ab");
        tryVerify(() => formas() === 2);
        keyClick(Qt.Key_Escape);
        compare(st.pw, "");
        tryVerify(() => formas() === 0);
    }

    // La contraseña entra por un TextInput invisible: así llegan las tildes con tecla muerta,
    // compose y los métodos de entrada. Lo que recibe pasa a `st.pw` y no queda en él.
    function test_shapes_stay_in_one_row() {
        for (let n = 1; n <= 8; n++) {
            tipear("a");
            tryVerify(() => formas() === n);
            wait(20);
            const y = todos(vista, Blob).map(f => f.y);
            verify(y.every(v => v === y[0]), n + " formas: " + y);
        }
    }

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
        // Ni Tab ni un clic le sacan el foco: sin él no se podría escribir.
        keyClick(Qt.Key_Tab);
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier);
        mouseClick(vista, 10, 10);
        verify(entrada.activeFocus);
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
        // La tecla Pegar (y F18) caen en el mismo `StandardKey.Paste`; QtTest no sabe mandar
        // Qt.Key_Paste, y con la plataforma de los tests F18 no pega.
        keyClick(Qt.Key_V, Qt.ControlModifier);
        compare(st.pw, "");
    }

    // El botón del medio pegaría la selección primaria (en Wayland el TextInput lo acepta).
    // Al entrar, la pantalla se achica con el resorte y el campo, que está afuera, entra un
    // rato en la superficie: ahí, y en cualquier otro lado, el botón del medio no le llega.
    function test_middle_button_never_reaches_the_field() {
        const entrada = findChild(vista, "entrada");
        const tapa = findChild(vista, "sinMedio");
        verify(tapa);
        tryCompare(vista, "opacity", 1);
        // Con el rebote más alto que se puede elegir, en el punto del resorte donde más se achica.
        Motion.rebote = 90;
        let pico = 0;
        let menor = 2;
        for (let i = 0; i <= 100; i++) {
            vista._in = i / 100;
            if (vista.scale < menor) {
                menor = vista.scale;
                pico = i / 100;
            }
        }
        vista._in = pico;
        verify(vista.scale < 1, String(vista.scale));
        const p = entrada.mapToItem(null, 0, 0);
        verify(p.x >= 0 && p.y >= 0, p.x + "," + p.y);
        // Sobre el campo lo toma su tapa; en el resto de la pantalla, la de toda la vista.
        medio.target = findChild(entrada, "sinMedioCampo");
        mousePress(caso, p.x + .5, p.y + .5, Qt.MiddleButton);
        mouseRelease(caso, p.x + .5, p.y + .5, Qt.MiddleButton);
        compare(medio.count, 1);
        medio.clear();
        medio.target = tapa;
        mouseClick(vista, 600, 100, Qt.MiddleButton);
        compare(medio.count, 1);
        compare(st.pw, "");
        verify(entrada.activeFocus);
        vista._in = 1;
        Motion.rebote = 50;
    }

    // Un método de entrada (o compose, con una tecla muerta) entrega el texto ya armado, de una
    // vez, como un `insert` en el TextInput. (keyClick no sabe mandar teclas fuera de ASCII.)
    function test_composed_text_arrives_whole() {
        const entrada = findChild(vista, "entrada");
        verify(entrada);
        entrada.insert(entrada.cursorPosition, "á");
        compare(st.pw, "á");
        entrada.insert(entrada.cursorPosition, "Canción");
        compare(st.pw, "áCanción");
        compare(entrada.text, "");
        tryVerify(() => formas() === 8);
        keyClick(Qt.Key_Backspace);
        compare(st.pw, "áCanció");
        // El tope de 512 y las 24 formas siguen valiendo.
        entrada.insert(0, "x".repeat(600));
        compare(st.pw.length, 512);
        compare(st.shapes.length, 24);
        compare(entrada.text, "");
        keyClick(Qt.Key_Return);
        compare(pam.arranques, 1);
    }

    function test_shapes_follow_the_prototype() {
        tipear("abcd");
        compare(st.shapes, [1, 5, 2, 6]);
    }

    function test_ctrl_and_alt_do_not_type() {
        keyClick("a", Qt.ControlModifier);
        keyClick("b", Qt.AltModifier);
        compare(st.pw, "");
        keyClick("c", Qt.ShiftModifier);
        compare(st.pw.length, 1);
    }

    function test_empty_enter_does_nothing() {
        keyClick(Qt.Key_Return);
        keyClick(Qt.Key_Enter);
        compare(pam.arranques, 0);
        verify(!st.busy);
        compare(abre.count, 0);
    }

    function test_only_success_unlocks() {
        tipear("abc");
        keyClick(Qt.Key_Return);
        compare(pam.arranques, 1);
        verify(st.busy);
        pam.responseRequired = true;
        pam.pamMessage();
        compare(pam.respuestas, ["abc"]);
        compare(abre.count, 0);
        pam.completed(PamResult.Success);
        compare(abre.count, 1);
    }

    function test_wrong_password_shakes_and_stays_locked() {
        intentar("abc");
        const temblor = findChild(vista, "temblor");
        verify(temblor);
        verify(!temblor.running);
        pam.completed(PamResult.Failed);
        compare(abre.count, 0);
        compare(st.pw, "");
        compare(st.bad, 1);
        verify(!st.busy);
        verify(temblor.running);
        // Las formas se quedan un rato y después se van.
        compare(st.shapes.length, 3);
        tryVerify(() => st.shapes.length === 0, 1000);
        // Se puede volver a probar.
        intentar("d");
        compare(pam.arranques, 2);
        compare(pam.respuestas, ["abc", "d"]);
    }

    function test_pam_error_shows_message() {
        tipear("abc");
        keyClick(Qt.Key_Return);
        pam.message = "Cuenta bloqueada";
        pam.messageIsError = true;
        pam.pamMessage();
        pam.messageIsError = false;
        pam.completed(PamResult.MaxTries);
        compare(abre.count, 0);
        compare(st.msg, "Cuenta bloqueada");
        const textos = todos(vista, Text).filter(t => t.text === "Cuenta bloqueada");
        compare(textos.length, 1);
        verify(textos[0].visible);
        // Al volver a probar el mensaje se va.
        tipear("d");
        keyClick(Qt.Key_Return);
        compare(st.msg, "");
        verify(!textos[0].visible);
    }

    function test_failure_without_message_leaves_it_empty() {
        intentar("abc");
        pam.completed(PamResult.Error);
        compare(abre.count, 0);
        compare(st.msg, "");
        compare(st.bad, 1);
    }

    function test_internal_error_stays_locked() {
        tipear("abc");
        keyClick(Qt.Key_Return);
        pam.romper(0);
        compare(abre.count, 0);
        verify(!st.busy);
        compare(st.pw, "");
        compare(st.bad, 1);
        verify(st.msg !== "");
        // Un `completed` que llegue fuera de tiempo no abre nada.
        pam.completed(PamResult.Success);
        compare(abre.count, 0);
    }

    function test_typing_while_checking_is_ignored() {
        tipear("abc");
        keyClick(Qt.Key_Return);
        verify(st.busy);
        keyClick("x");
        keyClick(Qt.Key_Backspace);
        compare(st.pw, "abc");
        keyClick(Qt.Key_Return);
        compare(pam.arranques, 1);
        compare(pam.respuestas, []);
    }

    function test_escape_while_checking_aborts() {
        tipear("abc");
        keyClick(Qt.Key_Return);
        keyClick(Qt.Key_Escape);
        compare(pam.abortos, 1);
        verify(!st.busy);
        compare(st.pw, "");
        // No es un intento fallido: no tiembla.
        compare(st.bad, 0);
        // Lo que llegue de esa consulta ya no cuenta.
        pam.completed(PamResult.Success);
        compare(abre.count, 0);
    }

    function test_escape_after_success_does_nothing() {
        intentar("abc");
        pam.completed(PamResult.Success);
        keyClick(Qt.Key_Escape);
        compare(pam.abortos, 0);
        compare(st.shapes.length, 3);
        compare(st.bad, 0);
        compare(abre.count, 1);
    }

    function test_long_passphrase_is_sent_whole() {
        const frase = "una frase larga de mas de veinticuatro letras";
        tipear(frase);
        compare(st.pw, frase);
        compare(st.shapes.length, 24);
        intentar("");
        compare(pam.respuestas, [frase]);
    }

    function test_visible_prompt_is_not_answered() {
        tipear("abc");
        keyClick(Qt.Key_Return);
        pam.responseRequired = true;
        pam.responseVisible = true;
        pam.pamMessage();
        compare(pam.respuestas, []);
        compare(pam.abortos, 1);
        verify(!st.busy);
        compare(st.msg, "No se pudo verificar la contraseña.");
        compare(abre.count, 0);
    }

    function test_start_failure_stays_locked() {
        pam.falla = true;
        tipear("abc");
        keyClick(Qt.Key_Return);
        compare(pam.arranques, 1);
        verify(!st.busy);
        compare(st.pw, "");
        compare(st.bad, 1);
        compare(st.msg, "No se pudo verificar la contraseña.");
        compare(abre.count, 0);
        // Se puede reintentar.
        pam.falla = false;
        tipear("abc");
        keyClick(Qt.Key_Return);
        verify(st.busy);
    }

    function test_pam_error_text_is_kept() {
        tipear("abc");
        keyClick(Qt.Key_Return);
        pam.message = "Cuenta bloqueada";
        pam.messageIsError = true;
        pam.pamMessage();
        pam.messageIsError = false;
        pam.romper(0);
        compare(st.msg, "Cuenta bloqueada");
        compare(abre.count, 0);
    }

    function test_reset_forgets_everything() {
        intentar("abc");
        pam.completed(PamResult.Success);
        st.reset();
        compare(st.pw, "");
        compare(st.shapes, []);
        verify(!st.busy);
        compare(st.msg, "");
        tipear("a");
        compare(st.pw, "a");
    }

    function test_unlock_button_submits() {
        const btn = todos(vista, Btn).filter(b => b.text === "Desbloquear")[0];
        tipear("abc");
        mouseClick(btn);
        compare(pam.arranques, 1);
        verify(findChild(vista, "entrada").activeFocus);
    }

    function test_no_demo_text() {
        compare(todos(vista, Text).filter(t => t.text.indexOf("Demo") >= 0).length, 0);
        compare(todos(vista, Btn).filter(b => b.text === "Desbloquear").length, 1);
    }

    function test_enters_and_leaves() {
        tryCompare(vista, "opacity", 1);
        tryCompare(vista, "scale", 1);
        vista.leaving = true;
        tryCompare(vista, "opacity", 0);
    }

    // El primer objeto de un tipo en el Scope de `Lock`.
    function enLock(l, tipo) {
        for (let i = 0; i < l.data.length; i++) {
            if (l.data[i] instanceof tipo)
                return l.data[i];
        }
        return null;
    }

    function cerrar(l) {
        Ctl.locked = false;
        tirar(l);
    }

    function test_lock_follows_ctl() {
        const l = nuevoLock();
        const sesion = enLock(l, WlSessionLock);
        verify(sesion);
        verify(!sesion.locked);
        Ctl.lock();
        verify(sesion.locked);
        Ctl.locked = false;
        verify(!sesion.locked);
        cerrar(l);
    }

    function test_lock_releases_only_after_success() {
        const l = nuevoLock();
        const s = enLock(l, LockState);
        const p = findChild(s, "pam");
        Ctl.lock();
        s.type("abc");
        s.submit();
        p.completed(PamResult.Failed);
        tryVerify(() => s.shapes.length === 0, 1000);
        verify(Ctl.locked);
        verify(!l.leaving);
        s.type("abc");
        s.submit();
        p.completed(PamResult.Success);
        // Se desvanece y recién después suelta la sesión, sin nada de lo escrito.
        verify(Ctl.locked);
        verify(l.leaving);
        tryCompare(Ctl, "locked", false);
        verify(!l.leaving);
        compare(s.pw, "");
        compare(s.shapes, []);
        verify(!s.busy);
        cerrar(l);
    }

    // El compositor no deja bloquear (otro bloqueador, sin ext-session-lock) o termina el bloqueo.
    function test_refused_lock_releases_ctl() {
        const l = nuevoLock();
        const sesion = enLock(l, WlSessionLock);
        const s = enLock(l, LockState);
        s.type("abc");
        sesion.refuse = true;
        Ctl.lock();
        verify(!sesion.locked);
        verify(!Ctl.locked);
        verify(!l.leaving);
        // Cada bloqueo empieza sin nada escrito.
        compare(s.pw, "");
        // Después se puede volver a bloquear.
        sesion.refuse = false;
        Ctl.lock();
        verify(sesion.locked);
        verify(Ctl.locked);
        // El compositor lo termina por su cuenta.
        sesion.locked = false;
        verify(!Ctl.locked);
        Ctl.lock();
        verify(sesion.locked);
        cerrar(l);
    }

    // Una recarga en vivo trae un Ctl nuevo (con locked en false): la sesión sigue bloqueada.
    // Como en Quickshell: los hijos del Scope recargan en orden; el WlSessionLock nuevo lee false
    // hasta su propio `onReload`, que le da el bloqueo viejo con el objetivo que tenga en ese momento.
    function test_lock_survives_reload() {
        const viejo = nuevoLock();
        Ctl.lock();
        const guardado = enLock(viejo, PersistentProperties);
        verify(guardado);
        compare(viejo.data[0], guardado);
        verify(guardado.locked);
        tirar(viejo);
        // La generación nueva: Ctl y Quickshell arrancan de cero; el lock todavía no tiene manager.
        Ctl.locked = false;
        Quickshell.watchFiles = true;
        const nuevo = nuevoLock();
        const keep = enLock(nuevo, PersistentProperties);
        const sesion = enLock(nuevo, WlSessionLock);
        sesion.ready = false;
        // keep (hijo 0) recarga: trae lo de antes y avisa `loaded`.
        keep.locked = true;
        keep.loaded();
        // Después recarga el WlSessionLock: toma el bloqueo viejo con el objetivo de ahora.
        sesion.ready = true;
        // Si algo escribió false en el medio, el objetivo y lo guardado quedan en false (el stub no
        // ve un false escrito sobre un false leído: por eso se mira también keep y Ctl).
        tryVerify(() => Ctl.locked);
        verify(keep.locked);
        verify(sesion.target);
        verify(sesion.locked);
        verify(!Quickshell.watchFiles);
        // Y se sigue pudiendo desbloquear con la contraseña.
        const s = enLock(nuevo, LockState);
        const p = findChild(s, "pam");
        s.type("abc");
        s.submit();
        p.completed(PamResult.Success);
        tryVerify(() => !Ctl.locked);
        verify(!sesion.locked);
        cerrar(nuevo);
    }

    // Si después de la recarga no se pudo volver a tomar, queda avisado y no se suelta nada.
    function test_restore_without_lock_warns() {
        const l = nuevoLock();
        const keep = enLock(l, PersistentProperties);
        const sesion = enLock(l, WlSessionLock);
        sesion.ready = false;
        ignoreWarning("Bloqueo: después de la recarga la sesión sigue sin bloquear.");
        keep.locked = true;
        keep.loaded();
        tryVerify(() => Ctl.locked);
        verify(keep.locked);
        cerrar(l);
    }

    function test_no_live_reload_while_locked() {
        const l = nuevoLock();
        verify(Quickshell.watchFiles);
        Ctl.lock();
        verify(!Quickshell.watchFiles);
        Ctl.locked = false;
        verify(Quickshell.watchFiles);
        cerrar(l);
    }

    // `#lrot`: si tocaba cambiar el fondo con la sesión bloqueada, lo dice.
    function test_says_the_wallpaper_waits() {
        const linea = findChild(vista, "rotacion-bloqueo");
        verify(linea);
        compare(linea.text, "Mientras está bloqueado el fondo no cambia: el nuevo llega al desbloquear.");
        Core.wallpapers = { dir: "/home/prueba/Pictures/Wallpapers", files: [] };
        Config.setAll({ rotar: "no", cada: "60", rotado: 0 });
        verify(!linea.visible);
        // Prendida, pero todavía no toca.
        Config.setAll({ rotar: "si", rotado: Date.now() - 10 * 60000 });
        verify(!linea.visible);
        Config.set("rotado", Date.now() - 61 * 60000);
        verify(linea.visible);
        // Sin la lista de la carpeta todavía no se sabe.
        Core.wallpapers = { dir: "", files: [] };
        verify(!linea.visible);
        Core.wallpapers = { dir: "/home/prueba/Pictures/Wallpapers", files: [] };
        verify(linea.visible);
        Config.set("rotar", "no");
        verify(!linea.visible);
        Config.set("rotado", 0);
    }
}
