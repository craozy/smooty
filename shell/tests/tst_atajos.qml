import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../settings/sections"
import "../settings/keys.js" as K

// La sección Atajos: las filas del núcleo, la captura de combinaciones y el permiso para
// manejar la configuración del compositor.
TestCase {
    id: caso
    name: "Atajos"
    when: windowShown
    width: 900
    height: 2400
    // TestCase es invisible por defecto y así no recibe el mouse.
    visible: true

    Component {
        id: cAtajos

        Atajos {
            width: 900
        }
    }

    property var atajos: null

    // Las 22 acciones del evento `binds`, como en core/src/config/binds.rs.
    readonly property var acciones: [
        ["run", "Launcher", "shell", "Super + Espacio"],
        ["terminal", "Abrir la terminal", "shell", "Super + Enter"],
        ["navegador", "Abrir el navegador", "shell", "Super + Mayús + B"],
        ["archivos", "Abrir el gestor de archivos", "shell", "Super + Mayús + F"],
        ["fondo", "Elegir fondo de pantalla", "shell", "Super + Mayús + W"],
        ["area", "Capturar área", "shell", "Super + Mayús + S"],
        ["pantalla", "Capturar pantalla", "shell", "Mayús + Impr"],
        ["grabar", "Grabar", "shell", "Super + Impr"],
        ["bloquear", "Bloquear", "shell", "Super + L"],
        ["energia", "Panel de energía", "shell", "Super + Esc"],
        ["ctl", "Centro de control", "shell", "Super + D"],
        ["clip", "Portapapeles", "shell", "Super + V"],
        ["notes", "Notificaciones", "shell", "Super + N"],
        ["ajustes", "Ajustes", "shell", "Super + ,"],
        ["cerrar", "Cerrar la ventana activa", "ventanas", "Super + Q"],
        ["completa", "Pantalla completa", "ventanas", "Super + F"],
        ["flotante", "Ventana flotante", "ventanas", "Super + Mayús + Espacio"],
        ["foco", "Mover el foco", "ventanas", "Super", true],
        ["mover", "Mover la ventana", "ventanas", "Super + Mayús", true],
        ["espacio", "Ir a un espacio", "espacios", "Super", true],
        ["llevar", "Llevar la ventana a un espacio", "espacios", "Super + Mayús", true],
        ["salir", "Salir de la sesión", "ventanas", "Super + Mayús + E"]
    ].map(a => ({ id: a[0], label: a[1], group: a[2], keys: a[3], mods_only: !!a[4] }))

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function pedidos(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    // `personal` es la ruta que manda el núcleo (por defecto, una que no sale del principal).
    function permiso(state, msg, personal) {
        evento({
            ev: "compositor_config",
            state: state,
            path: Config.home + "/.config/sway/config",
            backup: "",
            msg: msg || "",
            personal: personal === undefined ? Config.home + "/.config/smooty/personal/sway" : personal
        });
    }

    function pieza(nombre, dentro) {
        const p = findChild(dentro || atajos, nombre);
        verify(p, nombre);
        return p;
    }

    // Los textos a la vista dentro de `item` (los de Text, no el `text` de un botón).
    function textos(item) {
        if (!item.visible)
            return [];
        let out = item instanceof Text && item.text !== "" ? [item.text] : [];
        for (let i = 0; i < item.children.length; i++)
            out = out.concat(textos(item.children[i]));
        return out;
    }

    function filas(item) {
        let n = item.objectName.indexOf("atajo-") === 0 ? 1 : 0;
        for (let i = 0; i < item.children.length; i++)
            n += filas(item.children[i]);
        return n;
    }

    function boton(id) {
        return pieza("boton", pieza("atajo-" + id));
    }

    function initTestCase() {
        verify(Core);
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        verify(Config.leido);
        evento({ ev: "compositor", name: "sway" });
        evento({ ev: "binds", actions: acciones });
    }

    function init() {
        Config.set("atajos", {});
        Config.set("generar", "");
        Config.set("teclado", "");
        evento({ ev: "compositor", name: "sway" });
        permiso("escrito");
        atajos = createTemporaryObject(cAtajos, caso);
        verify(atajos);
        waitForRendering(atajos);
        Stub.proceso.escrito = [];
    }

    function test_qt_values_match() {
        for (const k in K.QT)
            compare(K.QT[k], Qt[k], k);
    }

    function test_rows_in_three_groups() {
        compare(filas(atajos), 22);
        compare(filas(pieza("grupo-shell")), 14);
        compare(filas(pieza("grupo-ventanas")), 6);
        compare(filas(pieza("grupo-espacios")), 2);
        compare(textos(pieza("grupo-shell"))[0], "Tocá una combinación y presioná la nueva");
        compare(textos(boton("espacio")), ["Super + 1…9"]);
        compare(textos(boton("mover")), ["Super + Mayús + flechas"]);
        compare(textos(boton("run")), ["Super + Espacio"]);
        verify(textos(pieza("atajo-run")).indexOf("Launcher") >= 0);
    }

    function test_capture_saves_combo() {
        mouseClick(boton("ctl"));
        compare(atajos.capturing, 10);
        verify(Settings.capturing);
        compare(textos(boton("ctl")), ["Presioná las teclas…"]);
        compare(boton("ctl").kind, "p");
        compare(pedidos("capture_binds"), [{ cmd: "capture_binds", on: true }]);
        // Un modificador solo no termina la captura.
        keyPress(Qt.Key_Meta, Qt.MetaModifier);
        compare(atajos.capturing, 10);
        keyClick(Qt.Key_C, Qt.MetaModifier);
        keyRelease(Qt.Key_Meta);
        compare(Config.c.atajos.ctl, "Super + C");
        compare(atajos.capturing, -1);
        verify(!Settings.capturing);
        compare(pedidos("capture_binds"), [{ cmd: "capture_binds", on: true }, { cmd: "capture_binds", on: false }]);
        compare(textos(boton("ctl")), ["Super + C"]);
    }

    function test_capture_uses_scan_code() {
        mouseClick(boton("llevar"));
        mouseClick(boton("ctl"));
        compare(atajos.capturing, 10);
        // Mayús + 1 en una distribución que da `!`: vale la tecla física (evdev 2 + 8).
        verify(atajos.press(Qt.Key_Exclam, Qt.MetaModifier | Qt.ShiftModifier, 10));
        compare(Config.c.atajos.ctl, "Super + Mayús + 1");
        compare(pedidos("capture_binds").map(p => p.on), [true, false, true, false]);
    }

    function test_mods_row_keeps_only_modifiers() {
        mouseClick(boton("espacio"));
        compare(atajos.capturing, 19);
        keyClick(Qt.Key_K, Qt.MetaModifier | Qt.AltModifier);
        compare(Config.c.atajos.espacio, "Super + Alt");
        compare(textos(boton("espacio")), ["Super + Alt + 1…9"]);
        compare(atajos.capturing, -1);
        // Sin modificadores, la tecla no cuenta y sigue esperando.
        mouseClick(boton("foco"));
        verify(atajos.press(Qt.Key_K, 0, 45));
        compare(atajos.capturing, 17);
        compare(Config.c.atajos.foco, undefined);
    }

    function test_escape_cancels() {
        mouseClick(boton("run"));
        keyClick(Qt.Key_Escape);
        compare(atajos.capturing, -1);
        verify(!Settings.capturing);
        compare(Config.c.atajos.run, undefined);
        compare(pedidos("capture_binds").map(p => p.on), [true, false]);
        // Con modificadores, Esc es una tecla más.
        mouseClick(boton("energia"));
        keyClick(Qt.Key_Escape, Qt.MetaModifier | Qt.AltModifier);
        compare(Config.c.atajos.energia, "Super + Alt + Esc");
    }

    function test_second_click_cancels() {
        mouseClick(boton("run"));
        mouseClick(boton("run"));
        compare(atajos.capturing, -1);
        verify(!Settings.capturing);
        compare(pedidos("capture_binds").map(p => p.on), [true, false]);
    }

    function test_capture_timeout_resets() {
        compare(atajos.plazo, 15000);
        atajos.plazo = 300;
        mouseClick(boton("clip"));
        compare(atajos.capturing, 11);
        wait(100);
        compare(atajos.capturing, 11);
        tryCompare(atajos, "capturing", -1, 1000);
        verify(!Settings.capturing);
        compare(pedidos("capture_binds").map(p => p.on), [true, false]);
        compare(Config.c.atajos.clip, undefined);
    }

    function test_destroyed_while_capturing_stops() {
        mouseClick(boton("run"));
        atajos.destroy();
        tryVerify(() => pedidos("capture_binds").length === 2);
        compare(pedidos("capture_binds")[1].on, false);
        verify(!Settings.capturing);
    }

    function test_duplicate_warns() {
        compare(pieza("atajo-ctl").desc, "");
        Config.set("atajos", { ctl: "Super + Espacio" });
        compare(pieza("atajo-ctl").desc, "También la usa Launcher");
        compare(pieza("atajo-ctl").descColor, Theme.err);
        compare(pieza("atajo-run").desc, "También la usa Centro de control");
        verify(textos(pieza("atajo-ctl")).indexOf("También la usa Launcher") >= 0);
        // Un espacio con la combinación de otra fila.
        Config.set("atajos", { run: "Super + 1" });
        compare(pieza("atajo-run").desc, "También la usa Ir a un espacio");
        compare(pieza("atajo-espacio").desc, "También la usa Launcher");
    }

    function test_consent_card_replaces() {
        verify(!pieza("permiso").visible);
        permiso("preguntar");
        verify(pieza("permiso").visible);
        const t = textos(pieza("permiso"));
        verify(t.indexOf("Smooty quiere manejar la configuración de Sway") >= 0, t);
        verify(t.indexOf("Tu configuración de Sway tiene cambios tuyos. Smooty guarda una copia y la reemplaza. Lo tuyo podés pasarlo a ~/.config/smooty/personal/sway.") >= 0, t);
        mouseClick(pieza("reemplazar"));
        // Puede haber también uno común pendiente de antes: cuenta el forzado.
        tryVerify(() => pedidos("write_config").filter(p => p.force).length === 1);
        compare(Config.c.generar, "si");
    }

    function test_consent_personal_unknown() {
        permiso("preguntar", "", "");
        verify(textos(pieza("permiso")).indexOf("Tu configuración de Sway tiene cambios tuyos. Smooty guarda una copia y la reemplaza. Lo tuyo podés pasarlo a tu archivo personal.") >= 0);
        // Fuera de la carpeta personal va la ruta entera.
        permiso("preguntar", "", "/etc/smooty/personal");
        verify(textos(pieza("permiso")).indexOf("Tu configuración de Sway tiene cambios tuyos. Smooty guarda una copia y la reemplaza. Lo tuyo podés pasarlo a /etc/smooty/personal.") >= 0);
    }

    function test_consent_not_now_and_back() {
        permiso("preguntar");
        mouseClick(pieza("ahora-no"));
        compare(Config.c.generar, "no");
        verify(pieza("permiso").visible);
        verify(textos(pieza("permiso")).indexOf("Smooty no maneja la configuración de Sway.") >= 0);
        verify(!pieza("reemplazar").visible);
        mouseClick(pieza("dejar"));
        // Puede haber también uno común pendiente de antes: cuenta el forzado.
        tryVerify(() => pedidos("write_config").filter(p => p.force).length === 1);
        compare(Config.c.generar, "si");
    }

    function test_core_message_row() {
        verify(!pieza("aviso").visible);
        permiso("error", "No se pudo escribir");
        verify(pieza("aviso").visible);
        compare(textos(pieza("aviso")), ["No se pudo escribir"]);
        // Una fila salteada por choque también se cuenta.
        permiso("escrito", "Grabar: la combinación ya la usa Launcher");
        compare(textos(pieza("aviso")), ["Grabar: la combinación ya la usa Launcher"]);
        permiso("no_soportado", "Tu Hyprland usa configuración en Lua: Smooty todavía no la genera.");
        compare(textos(pieza("aviso")), ["Tu Hyprland usa configuración en Lua: Smooty todavía no la genera."]);
        verify(!pieza("permiso").visible);
    }

    function test_niri_note() {
        verify(!pieza("nota-captura").visible);
        evento({ ev: "compositor", name: "niri" });
        verify(pieza("nota-captura").visible);
        compare(textos(pieza("nota-captura")), ["En Niri no se puede capturar una combinación que ya está en uso: cambiá primero la otra."]);
        evento({ ev: "compositor", name: "mango" });
        compare(textos(pieza("nota-captura")), ["En Mango no se puede capturar una combinación que ya está en uso: cambiá primero la otra."]);
    }

    function test_keyboard_layout() {
        const fila = pieza("teclado");
        verify(textos(fila).indexOf("Distribución") >= 0);
        verify(textos(fila).indexOf("Como en XKB: latam, us, es… Con dos, Alt + Mayús cambia.") >= 0);
        const entrada = pieza("entrada", fila);
        entrada.forceActiveFocus();
        keyClick(Qt.Key_U);
        keyClick(Qt.Key_S);
        keyClick(Qt.Key_Return);
        compare(Config.c.teclado, "us");
        // Algo que no es de XKB no se guarda y la fila lo dice.
        entrada.text = "us; rm";
        keyClick(Qt.Key_Return);
        compare(Config.c.teclado, "us");
        compare(fila.desc, "Eso no es una distribución de XKB. Como en XKB: latam, us, es… Con dos, Alt + Mayús cambia.");
        compare(fila.descColor, Theme.err);
        entrada.text = "us,de(nodeadkeys)";
        keyClick(Qt.Key_Return);
        compare(Config.c.teclado, "us,de(nodeadkeys)");
        compare(fila.desc, "Como en XKB: latam, us, es… Con dos, Alt + Mayús cambia.");
        // Vacío vale: la del sistema.
        entrada.text = "";
        keyClick(Qt.Key_Return);
        compare(Config.c.teclado, "");
    }

    function test_typing_key_needs_modifier() {
        mouseClick(boton("ctl"));
        // AltGr + 2 llega como `@` sin modificadores: no se guarda un 2 suelto.
        verify(atajos.press(Qt.Key_At, 0, 11));
        compare(atajos.capturing, 10);
        compare(pieza("atajo-ctl").desc, "Usá Super, Ctrl o Alt con esa tecla");
        compare(pieza("atajo-ctl").descColor, Theme.err);
        verify(atajos.press(Qt.Key_A, Qt.ShiftModifier, 38));
        compare(atajos.capturing, 10);
        compare(Config.c.atajos.ctl, undefined);
        // Una tecla que no se puede usar.
        verify(atajos.press(Qt.Key_Enter, Qt.MetaModifier | Qt.KeypadModifier, 104));
        compare(pieza("atajo-ctl").desc, "Esa tecla no se puede usar");
        compare(atajos.capturing, 10);
        // Las de función valen solas.
        verify(atajos.press(Qt.Key_F5, 0, 71));
        compare(Config.c.atajos.ctl, "F5");
        compare(atajos.capturing, -1);
        compare(pieza("atajo-ctl").desc, "");
        compare(pedidos("capture_binds").map(p => p.on), [true, false]);
        // En una fila de solo modificadores, Mayús sola no alcanza.
        mouseClick(boton("espacio"));
        verify(atajos.press(Qt.Key_K, Qt.ShiftModifier, 45));
        compare(atajos.capturing, 19);
        compare(pieza("atajo-espacio").desc, "Usá Super, Ctrl o Alt con esa tecla");
    }
}
