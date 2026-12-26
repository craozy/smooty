import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../panels"
import "../panels/chuleta.js" as H

// La chuleta de atajos: sale de la misma lista que Ajustes → Atajos (el evento `binds` con los
// cambios de la persona), en grupos, con buscador, choques y la nota de la sesión.
TestCase {
    id: caso
    name: "Chuleta"
    when: windowShown
    width: 1100
    height: 900
    visible: true

    Ipc {
        id: ipc
    }

    Component {
        id: cPanel
        Chuleta {
            width: 60 * Config.em - 2.2 * Config.em
        }
    }

    property Item panel: null

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function accion(id, label, group, keys, mods) {
        return { id: id, label: label, group: group, keys: keys, mods_only: !!mods };
    }

    function todos(nombre, item, out) {
        const r = out || [];
        const it = item || panel;
        if (it.objectName === nombre && it.visible)
            r.push(it);
        for (let i = 0; i < it.children.length; i++)
            todos(nombre, it.children[i], r);
        return r;
    }

    function uno(nombre, item) {
        const r = todos(nombre, item);
        compare(r.length, 1, nombre);
        return r[0];
    }

    // Los textos de los Label adentro de `item`, en orden.
    function textos(item, out) {
        const r = out || [];
        if (item.visible && typeof item.text === "string" && item.text !== "" && item.font !== undefined)
            r.push(item.text);
        for (let i = 0; i < item.children.length; i++)
            textos(item.children[i], r);
        return r;
    }

    function blanco(nombre) {
        for (let i = 0; i < ipc.data.length; i++) {
            if (ipc.data[i].target === nombre)
                return ipc.data[i];
        }
        return null;
    }

    function abrir() {
        panel = createTemporaryObject(cPanel, caso);
        panel.panel = { name: "keys", transient: false, close: () => Panels.close() };
        return panel;
    }

    function initTestCase() {
        verify(Core);
        verify(Stub.proceso);
    }

    function init() {
        Config.set("lengua", "es");
        Config.set("atajos", {});
        Motion.still = true;
        Panels.close();
        Settings.close();
        evento({ ev: "compositor", name: "hyprland" });
        evento({
            ev: "binds",
            actions: [
                accion("run", "Launcher", "shell", "Super + Espacio"),
                accion("area", "Capturar área", "shell", "Super + Mayús + S"),
                accion("bloquear", "Bloquear", "shell", "Super + L"),
                accion("asistente", "Asistente", "shell", "Super + A"),
                accion("alttab", "Cambiar de ventana", "ventanas", "Alt + Tab"),
                accion("cerrar", "Cerrar la ventana", "ventanas", "Super + Q"),
                accion("foco", "Mover el foco", "ventanas", "Super", true),
                accion("espacio", "Ir a un espacio", "espacios", "Super", true),
                Object.assign(accion("atajos", "Chuleta de atajos", "shell", "Super + /"), { also: "Super + F1" })
            ]
        });
    }

    function cleanup() {
        Settings.close();
        panel = null;
    }

    function test_grupos_en_columnas() {
        abrir();
        const titulos = ["Ventanas", "Escritorios", "Apps", "Capturas", "Sistema", "Inteligencia artificial"];
        for (const t of titulos)
            verify(uno("grupo-" + t), t);
        compare(panel.cuantas, 3);
        const cols = uno("columnas");
        let n = 0;
        for (let i = 0; i < cols.children.length; i++)
            n += cols.children[i].visible && cols.children[i].width > 0 ? 1 : 0;
        compare(n, 3);
        // Las teclas, de a una, como `kbd`.
        const alt = uno("atajo-alttab");
        compare(textos(uno("teclas", alt)), ["Alt", "+", "Tab"]);
        compare(textos(uno("teclas", uno("atajo-foco"))), ["Super", "+", "flechas"]);
        compare(textos(uno("teclas", uno("atajo-espacio"))), ["Super", "+", "1…9"]);
        compare(todos("choque").length, 0);
    }

    function test_marca_los_choques() {
        Config.set("atajos", { bloquear: "Super + Q" });
        Motion.still = true;
        abrir();
        compare(uno("choque", uno("atajo-bloquear")).text, "Repetido con Cerrar la ventana");
        compare(uno("choque", uno("atajo-cerrar")).text, "Repetido con Bloquear");
        compare(todos("choque").length, 2);
        // Las teclas, como las cambió la persona.
        compare(textos(uno("teclas", uno("atajo-bloquear"))), ["Super", "+", "Q"]);
    }

    function test_buscar() {
        abrir();
        tryVerify(() => uno("buscar").activeFocus || panel.activeFocus);
        keyClick(Qt.Key_C);
        for (const c of "aptura")
            keyClick(c);
        compare(uno("buscar").text, "captura");
        compare(todos("grupo-Capturas").length, 1);
        compare(todos("grupo-Apps").length, 0);
        verify(uno("atajo-area"));
        uno("buscar").text = "zzz";
        verify(uno("vacio"));
        compare(todos("columnas").length, 0);
        uno("buscar").text = "";
        compare(todos("vacio").length, 0);
    }

    function test_la_nota_de_la_sesion() {
        abrir();
        const n = uno("nota");
        verify(textos(n)[0].indexOf("<b>Sesión: Hyprland.</b> En Hyprland Smooty guarda estos atajos en la configuración de Hyprland") === 0);
        evento({ ev: "compositor", name: "niri" });
        verify(textos(n)[0].indexOf("<b>Sesión: Niri.</b> En Niri") === 0);
        evento({ ev: "compositor", name: "" });
        compare(todos("nota").length, 0);
    }

    function test_cambiar_atajos_abre_ajustes() {
        Panels.toggle("keys", "");
        abrir();
        mouseClick(uno("cambiar"));
        verify(Settings.shown);
        compare(Settings.tab, "atajos");
        compare(Panels.current, "");
    }

    function test_el_pie_con_la_combinacion_de_la_chuleta() {
        abrir();
        compare(uno("pie").tokens, H.foot(panel.rows));
        compare(uno("pie").tokens[0], ["k", "Super"]);
        compare(uno("pie").tokens[2], ["k", "/"]);
        // Y Super + F1, que el núcleo manda con la fila.
        compare(uno("pie").tokens.slice(3, 7), [["t", "o"], ["k", "Super"], ["t", "+"], ["k", "F1"]]);
        // Si otra fila usa Super + F1, el núcleo no la escribe y el pie no la muestra.
        Config.set("atajos", { bloquear: "Super + F1" });
        Motion.still = true;
        compare(uno("pie").tokens.slice(3, 5), [["t", "la abre desde cualquier lado ·"], ["k", "Esc"]]);
    }

    function test_se_abre_por_ipc() {
        blanco("panel").toggle("chuleta");
        compare(Panels.current, "keys");
        blanco("panel").toggle("keys");
        compare(Panels.current, "");
        blanco("panel").toggle("atajos");
        compare(Panels.current, "keys");
        Panels.close();
        // El atajo del compositor (Super + / y Super + F1).
        blanco("atajos").toggle();
        compare(Panels.current, "keys");
        blanco("atajos").toggle();
        compare(Panels.current, "");
    }

    function test_en_ingles() {
        Config.set("lengua", "en");
        Motion.still = true;
        abrir();
        verify(uno("grupo-Windows"));
        verify(uno("grupo-Screenshots"));
        compare(textos(uno("teclas", uno("atajo-area"))), ["Super", "+", "Shift", "+", "S"]);
        Config.set("lengua", "es");
        Motion.still = true;
    }
}
