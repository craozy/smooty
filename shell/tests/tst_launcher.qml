import QtQuick
import QtTest
import Quickshell
import "../panels"
import "../widgets"
import "../panels/launcher.js" as L
import Quickshell.Io
import "../core"

// El lanzador: teclado, clic, apps (también las de terminal) y la calculadora.
TestCase {
    id: caso
    name: "Lanzador"
    when: windowShown
    width: 400
    height: 700
    // TestCase es invisible por defecto y así no recibe el teclado ni el mouse.
    visible: true

    property Item lanzador: null
    property int cierres: 0
    property var lanzadas: []
    // Con Qt < 6.7 Icon.qml no carga: cada ícono que se crea avisa, y el aviso es esperado.
    property bool sinIconos: false

    Component {
        id: panelLanzador

        Launcher {
            width: 360
        }
    }

    function iconos(n) {
        if (sinIconos)
            for (let i = 0; i < n; i++)
                ignoreWarning(new RegExp("Icon\\.qml.*variableAxes"));
    }

    function app(nombre, extra) {
        return Object.assign({
            name: nombre, genericName: "", keywords: [], icon: "", noDisplay: false,
            runInTerminal: false, command: [nombre], workingDirectory: "", execute: () => caso.lanzadas.push(nombre)
        }, extra || {});
    }

    function buscar(tipo) {
        const out = [];
        const bajar = item => {
            if (item instanceof tipo)
                out.push(item);
            for (let i = 0; i < item.children.length; i++)
                bajar(item.children[i]);
        };
        bajar(lanzador);
        return out;
    }

    function filas() {
        return buscar(ListItem);
    }

    // Escribe letra por letra. `n` son las filas que se van creando en total.
    function escribir(texto, n) {
        iconos(n);
        for (const c of texto)
            keyClick(c);
    }

    function initTestCase() {
        sinIconos = Qt.createComponent("../bar/Icon.qml").status === Component.Error;
        DesktopEntries.applications = {
            values: [
                app("Mapas", { genericName: "Navegación" }),
                app("btop", { genericName: "Monitor", runInTerminal: true, command: ["btop"], workingDirectory: "/srv/datos" }),
                app("Archivos")
            ]
        };
    }

    function init() {
        cierres = 0;
        lanzadas = [];
        Quickshell.ejecutado = [];
        // El ícono del campo y las tres filas.
        iconos(4);
        lanzador = panelLanzador.createObject(caso);
        lanzador.panel = { name: "run", transient: false, close: () => caso.cierres++ };
    }

    function cleanup() {
        lanzador.destroy();
        wait(0);
    }

    function test_field_has_focus() {
        const campo = buscar(Field)[0];
        compare(campo.placeholder, "Buscar apps, = para calcular, o una frase");
        compare(campo.icon, "search");
        verify(campo.activeFocus);
        compare(filas().map(f => f.text), ["Archivos", "btop", "Mapas"]);
        compare(filas()[2].trailing, "Navegación");
        compare(filas()[0].selected, true);
    }

    function test_arrows_wrap_and_enter_launches() {
        keyClick(Qt.Key_Up);
        compare(filas().map(f => f.selected), [false, false, true]);
        keyClick(Qt.Key_Return);
        compare(lanzadas, ["Mapas"]);
        compare(cierres, 1);
        keyClick(Qt.Key_Down);
        compare(filas().map(f => f.selected), [true, false, false]);
    }

    function test_click_launches_that_row() {
        const fila = filas()[2];
        tryVerify(() => fila.width > 0 && fila.y > 0);
        mouseClick(fila);
        compare(lanzadas, ["Mapas"]);
        compare(cierres, 1);
    }

    function test_typing_selects_the_first() {
        keyClick(Qt.Key_Down);
        // Con "a" quedan Archivos y Mapas.
        escribir("a", 2);
        compare(filas().map(f => f.text), ["Archivos", "Mapas"]);
        compare(filas()[0].selected, true);
    }

    function test_terminal_app_uses_terminal() {
        keyClick(Qt.Key_Down);
        keyClick(Qt.Key_Return);
        compare(lanzadas, []);
        compare(Quickshell.ejecutado.length, 1);
        compare(Quickshell.ejecutado[0].command, L.terminalCommand(["btop"]));
        compare(Quickshell.ejecutado[0].workingDirectory, "/srv/datos");
        compare(cierres, 1);
    }

    function test_terminal_app_uses_chosen_terminal() {
        const antes = DesktopEntries.applications;
        // Las filas se vuelven a crear con la lista nueva y al volver a la de antes.
        iconos(8);
        DesktopEntries.applications = { values: antes.values.concat([app("Foot", { id: "foot", command: ["foot"], categories: [], noDisplay: true }),
            app("Zfoot", { id: "zfoot", command: ["/usr/bin/foot"], categories: ["TerminalEmulator"] })]) };
        escribir("btop", 1);
        keyClick(Qt.Key_Return);
        compare(Quickshell.ejecutado[0].command, L.terminalCommand(["btop"], "/usr/bin/foot"));
        DesktopEntries.applications = antes;
    }

    function test_calc_copies() {
        // Hay resultado en "=2" y en "=2+2".
        escribir("=2+2", 2);
        compare(filas().length, 1);
        compare(filas()[0].text, "4");
        compare(filas()[0].textSize, 1.5);
        compare(filas()[0].trailing, "Enter copia el resultado");
        keyClick(Qt.Key_Return);
        compare(Quickshell.ejecutado[Quickshell.ejecutado.length - 1], ["wl-copy", "--", "4"]);
        compare(cierres, 1);
    }

    function test_empty_texts() {
        const vacio = buscar(Empty)[0];
        verify(!vacio.visible);
        escribir("zzz", 0);
        compare(filas().length, 0);
        verify(vacio.visible);
        compare(vacio.text, "Ninguna app coincide.");
        // Sin filas, Enter no hace nada.
        keyClick(Qt.Key_Return);
        compare(cierres, 0);
    }

    function test_unfinished_calc_text() {
        escribir("=", 0);
        compare(buscar(Empty)[0].text, "Escribí una cuenta, por ejemplo =(12+8)*3");
    }

    // El motor de QML no es el de Node: las cuentas tienen que dar lo mismo.
    function test_calc_in_qml_engine() {
        compare(["(12+8)*3", "2^3^2", "-2^2", "1,5*2", "10%4", ".5+.5", "3 4"].map(L.calc),
                [60, 512, -4, 3, 2, 1, 34]);
        for (const s of ["", "2+", "(1", "1/0", "a", "2**3"]) {
            let tiro = false;
            try {
                L.calc(s);
            } catch (e) {
                tiro = true;
            }
            verify(tiro, s);
        }
        compare(L.fmt(1234567.891), "1.234.567,891");
        compare(L.fmt(1 / 3), "0,33333333");
        compare(L.fmt(-2.5), "-2,5");
        compare(L.fmt(-1e-9), "0");
        compare(L.fmt(100000000.1), "100.000.000,1");
        compare(L.fmt(99999999.99), "99.999.999,99");
        compare(L.fmt(0.999999999), "1");
        compare(L.fmt(999.999999995), "1.000");
        compare(L.fmt(5e-7), "0,0000005");
        compare(L.fmt(5e-9), "0,00000001");
        compare(L.fmt(1e21), "1e+21");
    }

    // ---------- el lanzador que entiende frases ----------

    // Escribe de una vez, sin crear filas letra por letra.
    function poner(texto) {
        buscar(Field)[0].text = texto;
    }

    function porNombre(nombre) {
        const out = [];
        const bajar = item => {
            if (item.objectName === nombre && item.visible)
                out.push(item);
            for (let i = 0; i < item.children.length; i++)
                bajar(item.children[i]);
        };
        bajar(lanzador);
        return out;
    }

    function test_ai_action_row_on_top_and_confirmation() {
        poner("apagá en 30 minutos");
        compare(filas().map(f => f.text), ["Apagar en 30 minutos"]);
        compare(filas()[0].trailing, "Pide confirmación");
        keyClick(Qt.Key_Return);
        // Pide confirmar en el lugar de las filas; nada corre todavía.
        compare(filas().filter(f => f.visible).length, 0);
        const tarjeta = porNombre("confirmacion")[0];
        verify(tarjeta);
        verify(/^Apagar a las \d\d:\d\d, en 30 minutos$/.test(porNombre("confirmacion-texto")[0].text));
        const programar = Stub.procesos.find(p => p.objectName === "programar-apagado");
        programar.running = false;
        mouseClick(porNombre("confirmacion-no")[0]);
        verify(!programar.running);
        compare(porNombre("confirmacion").length, 0);
        compare(filas().map(f => f.text), ["Apagar en 30 minutos"]);
        compare(cierres, 0);
        keyClick(Qt.Key_Return);
        compare(porNombre("confirmacion-si")[0].text, "Programar");
        // Esc cancela la confirmación (y no cierra el lanzador).
        keyClick(Qt.Key_Escape);
        compare(porNombre("confirmacion").length, 0);
        verify(!programar.running);
        keyClick(Qt.Key_Return);
        // Enter también confirma; el asistente muestra "Hecho".
        Ia.reset();
        keyClick(Qt.Key_Return);
        verify(programar.running);
        compare(programar.command, ["shutdown", "-h", "+30"]);
        compare(Panels.current, "ai");
        compare(Ia.msgs.get(0).t, "apagá en 30 minutos");
        compare(Ia.msgs.get(1).card, "done");
        verify(/^apagado a las \d\d:\d\d$/.test(Ia.msgs.get(1).ct));
        programar.running = false;
        Panels.close();
        Ia.reset();
    }

    function test_ai_action_without_confirmation_goes_to_the_assistant() {
        Ia.reset();
        poner("poné el modo claro");
        compare(filas()[0].text, "Poner el modo claro");
        compare(filas()[0].trailing, "Lo hace el asistente");
        keyClick(Qt.Key_Return);
        compare(Panels.current, "ai");
        compare(Config.c.modo, "claro");
        compare(Ia.msgs.get(1).card, "done");
        Panels.close();
        Ia.undo(1);
        compare(Config.c.modo, "oscuro");
        Ia.reset();
    }

    function test_ask_the_ai_row_with_its_engine() {
        Ia.reset();
        verify(Core);
        Stub.proceso.running = true;
        Stub.proceso.escrito = [];
        poner("qué es wayland");
        compare(filas().map(f => f.text), ["Preguntar a la IA: «qué es wayland»"]);
        // Sin motores, la etiqueta dice que no hay.
        compare(porNombre("chip-ia")[0].engine, "none");
        Stub.proceso.stdout.read(JSON.stringify({ ev: "ai_status", ollama: "ok", models: [], cloud: "sin_clave", provider: "anthropic", images: false }));
        compare(porNombre("chip-ia")[0].engine, "local");
        keyClick(Qt.Key_Return);
        compare(Panels.current, "ai");
        const p = Stub.proceso.escrito.map(l => JSON.parse(l)).filter(x => x.cmd === "ai_ask");
        compare(p.length, 1);
        compare(p[0].messages, [{ role: "user", text: "qué es wayland" }]);
        Panels.close();
        Ia.reset();
    }

    function test_ask_row_goes_last_with_apps() {
        // "mapas nav" también encuentra Mapas (Navegación): la app va primero.
        iconos(1);
        poner("mapas nav");
        compare(filas().map(f => f.text), ["Mapas", "Preguntar a la IA: «mapas nav»"]);
    }

    function test_wallpaper_search_goes_straight_to_the_web() {
        poner("fondos con montañas");
        compare(filas()[0].text, "Buscar fondos: montañas");
        compare(filas()[0].trailing, "Fondos de la web");
        keyClick(Qt.Key_Return);
        compare(Settings.shown, true);
        compare(Settings.tab, "apariencia");
        compare(Settings.webQuery, "montañas");
        compare(Settings.jump, "mc-web");
        Settings.close();
        Settings.jump = "";
    }

    function test_no_ai_rows_with_the_assistant_off() {
        const ia = Config.c.ia;
        iconos(3);
        Config.set("ia", Object.assign({}, ia, { funciones: Object.assign({}, ia.funciones, { asistente: 0 }) }));
        poner("qué es wayland");
        compare(filas().length, 0);
        poner("apagá en 30 minutos");
        compare(filas().length, 0);
        Config.set("ia", ia);
    }

    function test_no_ai_rows_when_turned_off() {
        const ia = Config.c.ia;
        // Las tres apps se vuelven a armar con el cambio.
        iconos(3);
        Config.set("ia", Object.assign({}, ia, { funciones: Object.assign({}, ia.funciones, { lanzador: 0 }) }));
        compare(buscar(Field)[0].placeholder, "Buscar apps, o = para calcular");
        poner("apagá en 30 minutos");
        compare(filas().length, 0);
        Config.set("ia", ia);
    }
}
