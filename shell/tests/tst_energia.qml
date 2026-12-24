import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../settings/sections"

// Energía: la inactividad, logind, la sección de Ajustes y el aspecto de la pantalla de
// inicio. Los tests van en orden.
TestCase {
    id: caso
    name: "Energia"
    when: windowShown
    width: 760
    height: 1800
    visible: true

    // Como la ventana de Ajustes: su capa para las listas.
    QtObject {
        id: ventana
        property Item overlay: capa
    }

    Energia {
        id: seccion
        width: 700
        win: ventana
    }

    Item {
        id: capa
        anchors.fill: parent
        z: 10
    }

    Idle {
        id: inactividad
    }

    Login {}

    function pedidos(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function greeter(installed, auto) {
        evento({ ev: "greeter", installed: installed, writable: true, auto_user: auto, msg: "", sessions: ["Hyprland", "Niri", "Sway", "Weston"] });
    }

    function monitor(nombre) {
        const m = findChild(inactividad, nombre);
        verify(m, nombre);
        return m;
    }

    function control(nombre) {
        const c = findChild(seccion, nombre);
        verify(c, nombre);
        return c;
    }

    // Todo texto que guarde alguna propiedad de `obj` o de lo que tiene adentro.
    function guarda(obj, texto, vistos) {
        if (!obj || vistos.indexOf(obj) >= 0)
            return false;
        vistos.push(obj);
        for (const k in obj) {
            let v;
            try {
                v = obj[k];
            } catch (e) {
                continue;
            }
            if (typeof v === "string" && v.indexOf(texto) >= 0)
                return true;
        }
        const hijos = [].concat(obj.children ? Array.from(obj.children) : [], obj.resources ? Array.from(obj.resources) : []);
        return hijos.some(h => guarda(h, texto, vistos));
    }

    function initTestCase() {
        // Crea el núcleo de mentira.
        compare(Core.compositor, "");
        evento({ ev: "compositor", name: "niri" });
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        // El aspecto de arranque sale al segundo.
        tryVerify(() => pedidos("greeter_sync").length >= 1, 2000);
        Ctl.locked = false;
    }

    function test_1_monitores_segun_los_ajustes() {
        const lk = monitor("bloquear"), so = monitor("apagar"), su = monitor("suspender");
        compare(lk.timeout, 600);
        compare(lk.enabled, true);
        compare(lk.respectInhibitors, true);
        compare(so.timeout, 720);
        compare(so.enabled, true);
        compare(so.respectInhibitors, true);
        compare(Config.c.su, "nunca");
        compare(su.enabled, false);
        compare(su.respectInhibitors, true);
        Ctl.awake = true;
        compare(lk.enabled, false);
        compare(so.enabled, false);
        compare(su.enabled, false);
        Ctl.awake = false;
        compare(lk.enabled, true);
    }

    function test_2_inactivo_bloquea() {
        compare(Ctl.locked, false);
        monitor("bloquear").isIdle = true;
        compare(Ctl.locked, true);
        monitor("bloquear").isIdle = false;
        Ctl.locked = false;
    }

    function test_3_apaga_y_prende_la_pantalla() {
        Stub.proceso.escrito = [];
        monitor("apagar").isIdle = true;
        compare(pedidos("screen_power"), [{ cmd: "screen_power", on: false }]);
        monitor("apagar").isIdle = false;
        compare(pedidos("screen_power"), [{ cmd: "screen_power", on: false }, { cmd: "screen_power", on: true }]);
        // No bloquea.
        compare(Ctl.locked, false);
    }

    function test_4_suspender_bloquea_antes() {
        Config.set("su", "5");
        const su = monitor("suspender");
        compare(su.timeout, 300);
        compare(su.enabled, true);
        Quickshell.ejecutado = [];
        Ctl.secure = false;
        su.isIdle = true;
        compare(Ctl.locked, true);
        // Recién cuando el compositor confirma que el bloqueo cubre todo (WlSessionLock.secure).
        compare(Quickshell.ejecutado, []);
        Ctl.secure = true;
        compare(Quickshell.ejecutado, [["systemctl", "suspend"]]);
        su.isIdle = false;
        Ctl.locked = false;
        Ctl.secure = false;
        // Si no llega a confirmarlo, a los 300 ms (como antes de avisarle a logind).
        Quickshell.ejecutado = [];
        su.isIdle = true;
        wait(150);
        compare(Quickshell.ejecutado, []);
        tryCompare(Quickshell, "ejecutado", [["systemctl", "suspend"]], 1000);
        su.isIdle = false;
        // Ya bloqueada y segura: enseguida, y una sola vez.
        Ctl.secure = true;
        Quickshell.ejecutado = [];
        su.isIdle = true;
        compare(Quickshell.ejecutado, [["systemctl", "suspend"]]);
        wait(400);
        compare(Quickshell.ejecutado, [["systemctl", "suspend"]]);
        su.isIdle = false;
        Ctl.locked = false;
        Ctl.secure = false;
        Config.set("su", "nunca");
    }

    function test_5_logind_sleep_bloquea_y_espera() {
        Stub.proceso.escrito = [];
        evento({ ev: "logind", event: "sleep" });
        compare(Ctl.locked, true);
        wait(150);
        compare(pedidos("sleep_ready").length, 0);
        tryVerify(() => pedidos("sleep_ready").length === 1, 1000);
        compare(pedidos("sleep_ready"), [{ cmd: "sleep_ready" }]);
        // Ya bloqueada, se suelta enseguida.
        Stub.proceso.escrito = [];
        evento({ ev: "logind", event: "sleep" });
        compare(pedidos("sleep_ready").length, 1);
        Ctl.locked = false;
    }

    function test_6_logind_lock_y_wake() {
        Stub.proceso.escrito = [];
        evento({ ev: "logind", event: "lock" });
        compare(Ctl.locked, true);
        Ctl.locked = false;
        evento({ ev: "logind", event: "wake" });
        compare(pedidos("screen_power"), [{ cmd: "screen_power", on: true }]);
        compare(Ctl.locked, false);
    }

    function test_7_elegir_un_minuto_en_bloquear() {
        const lista = control("lk");
        compare(lista.currentText, "10 minutos");
        compare(lista.options.length, 8);
        mouseClick(lista);
        const fila = findChild(capa, "fila-1");
        verify(fila);
        // La lista acomoda sus filas en el próximo cuadro.
        tryVerify(() => fila.y > 0);
        mouseClick(fila);
        compare(Config.c.lk, "1");
        compare(monitor("bloquear").timeout, 60);
        Config.set("lk", "10");
    }

    function test_8_sin_suspender_y_bloquear_ahora() {
        mouseClick(control("awake"));
        compare(Ctl.awake, true);
        compare(control("awake").checked, true);
        mouseClick(control("awake"));
        compare(Ctl.awake, false);
        mouseClick(control("bloquearAhora"));
        compare(Ctl.locked, true);
        Ctl.locked = false;
    }

    function test_9_sin_pantalla_de_inicio_todo_desactivado() {
        greeter(false, "");
        for (const n of ["inicio", "sesion", "mismo", "recordar", "auto"])
            compare(control(n).enabled, false, n);
        compare(control("inicio").desc, "La pantalla de inicio de Smooty no está instalada: corré install.sh.");
        greeter(true, "");
        for (const n of ["inicio", "sesion", "mismo", "recordar", "auto"])
            compare(control(n).enabled, true, n);
        compare(control("inicio").desc, "Smooty sobre greetd, con el mismo estilo que el bloqueo");
    }

    function test_a_vista_previa() {
        Quickshell.ejecutado = [];
        mouseClick(control("vistaPrevia"));
        compare(Quickshell.ejecutado, [["env", "SMOOTY_GREETER_PREVIEW=1", "qs", "-p", "/usr/local/share/smooty/shell/greeter/shell.qml"]]);
    }

    function test_b_sesion_predeterminada() {
        const lista = control("ses");
        // Solo las de los 4 compositores; sin elegir, la del compositor que corre.
        compare(lista.options, [["Hyprland", "Hyprland"], ["Niri", "Niri"], ["Sway", "Sway"]]);
        compare(lista.current, "Niri");
        mouseClick(lista);
        const fila = findChild(capa, "fila-2");
        verify(fila);
        tryVerify(() => fila.y > 0);
        mouseClick(fila);
        compare(Config.c.ses, "Sway");
        Config.set("ses", "");
    }

    function test_c_entrar_sin_contrasena_pide_la_clave() {
        greeter(true, "");
        Stub.proceso.escrito = [];
        const tarjeta = control("tarjeta");
        compare(tarjeta.visible, false);
        compare(control("autoSwitch").checked, false);
        mouseClick(control("autoSwitch"));
        compare(tarjeta.visible, true);
        compare(control("autoSwitch").checked, true);
        // Escribir no manda nada.
        const campo = findChild(control("contrasena"), "entrada");
        campo.forceActiveFocus();
        for (const k of [Qt.Key_C, Qt.Key_L, Qt.Key_A, Qt.Key_V, Qt.Key_E])
            keyClick(k);
        compare(campo.text, "clave");
        keyClick(Qt.Key_Return);
        campo.focus = false;
        compare(pedidos("greeter_auto").length, 0);
        // Mientras se escribe, el campo la tiene (así se sabe que `guarda` la encuentra).
        compare(guarda(seccion, "clave", []), true);
        mouseClick(control("aplicar"));
        compare(pedidos("greeter_auto"), [{ cmd: "greeter_auto", on: true, user: "prueba", session: "Niri", password: "clave" }]);
        // Ninguna propiedad se queda con la contraseña.
        compare(tarjeta.visible, false);
        compare(guarda(seccion, "clave", []), false);
        compare(guarda(capa, "clave", []), false);
        // Lo que se ve es lo que dice el núcleo.
        compare(control("autoSwitch").checked, false);
        greeter(true, "prueba");
        compare(control("autoSwitch").checked, true);
    }

    function test_d_apagarlo_tambien_pide_la_clave_y_se_puede_cancelar() {
        Stub.proceso.escrito = [];
        mouseClick(control("autoSwitch"));
        compare(control("tarjeta").visible, true);
        compare(control("autoSwitch").checked, false);
        // Volver a tocarlo cancela.
        mouseClick(control("autoSwitch"));
        compare(control("tarjeta").visible, false);
        compare(control("autoSwitch").checked, true);
        compare(pedidos("greeter_auto").length, 0);
        // El aviso del núcleo se ve en la fila.
        evento({ ev: "greeter", installed: true, writable: true, auto_user: "prueba", msg: "La contraseña no es correcta.", sessions: [] });
        compare(control("auto").desc, "La contraseña no es correcta.");
    }

    function test_e_el_aspecto_va_al_segundo_de_cambiarlo() {
        wait(1200);
        Stub.proceso.escrito = [];
        mouseClick(control("dmw"));
        compare(Config.c.dmw, 0);
        wait(500);
        compare(pedidos("greeter_sync").length, 0);
        tryVerify(() => pedidos("greeter_sync").length === 1, 1000);
        const look = pedidos("greeter_sync")[0].look;
        compare(look.same, false);
        compare(look.session, "Niri");
        compare(look.layout, "");
        Config.set("dmw", 1);
    }

    function test_f_tambien_al_cambiar_el_compositor_o_el_teclado() {
        wait(1200);
        Stub.proceso.escrito = [];
        Config.set("ses", "Sway");
        wait(1200);
        Stub.proceso.escrito = [];
        // La sesión elegida no cambia con el compositor, pero igual se manda.
        evento({ ev: "compositor", name: "hyprland" });
        tryVerify(() => pedidos("greeter_sync").length === 1, 1500);
        compare(pedidos("greeter_sync")[0].look.session, "Sway");
        Stub.proceso.escrito = [];
        Config.set("teclado", "latam");
        tryVerify(() => pedidos("greeter_sync").length === 1, 1500);
        compare(pedidos("greeter_sync")[0].look.layout, "latam");
    }

    // Escribe `texto` en la contraseña de la tarjeta (abierta).
    function escribir(texto) {
        const campo = findChild(control("contrasena"), "entrada");
        campo.forceActiveFocus();
        for (const ch of texto)
            keyClick(ch);
        compare(campo.text, texto);
        campo.focus = false;
        return campo;
    }

    function test_g_sin_nucleo_la_tarjeta_queda_con_un_aviso() {
        greeter(true, "");
        Stub.proceso.escrito = [];
        mouseClick(control("autoSwitch"));
        const campo = escribir("clave");
        compare(control("sinNucleo").visible, false);
        // El núcleo no está corriendo: no se manda nada y la tarjeta no se cierra sin avisar.
        Stub.proceso.running = false;
        mouseClick(control("aplicar"));
        compare(pedidos("greeter_auto").length, 0);
        compare(control("tarjeta").visible, true);
        compare(control("sinNucleo").visible, true);
        compare(control("sinNucleo").text, "Smooty no está corriendo: probá de nuevo en un momento.");
        // La contraseña igual se borra.
        compare(campo.text, "");
        compare(guarda(seccion, "clave", []), false);
        // Vuelve el núcleo (lo relanza Core): se puede intentar de nuevo.
        tryVerify(() => Stub.proceso.running, 3000);
        escribir("clave");
        mouseClick(control("aplicar"));
        compare(pedidos("greeter_auto").length, 1);
        compare(control("tarjeta").visible, false);
        compare(control("sinNucleo").visible, false);
    }

    function test_h_si_deja_de_estar_instalada_se_borra_la_clave() {
        greeter(true, "");
        Stub.proceso.escrito = [];
        mouseClick(control("autoSwitch"));
        const campo = escribir("clave");
        greeter(false, "");
        compare(campo.text, "");
        compare(guarda(seccion, "clave", []), false);
        compare(control("autoSwitch").checked, false);
        // Si vuelve, la tarjeta no reaparece con nada.
        greeter(true, "");
        compare(control("tarjeta").visible, false);
        compare(campo.text, "");
        compare(pedidos("greeter_auto").length, 0);
    }
}
