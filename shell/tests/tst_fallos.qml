import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../settings"

// Los errores del núcleo (S4-R10): Core guarda el último de cada fuente y cada sección lo
// muestra al abrirse, aunque haya llegado con la sección cerrada. Se va al cerrarlo o con el
// próximo pedido de ese tipo.
TestCase {
    id: caso
    name: "Fallos"
    when: windowShown
    width: 2560
    height: 1440
    visible: true

    Item {
        id: barra
        property var screen: ({ name: "DP-1" })

        function islands() {
            return [{ sel: "#p-set", zone: 2, island: isla }];
        }
    }

    Item {
        id: isla
        x: 2400
        y: 10
        width: 40
        height: 40
    }

    SettingsHost {
        id: host
        width: 2560
        height: 1440
        bar: barra
    }

    function evento(obj) {
        Stub.proceso.stdout.read(JSON.stringify(obj));
    }

    function error(source, msg) {
        ignoreWarning("smooty-core: " + msg);
        evento({ ev: "error", source: source, msg: msg });
    }

    function pedidos(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function hijo(nombre) {
        const it = findChild(host, nombre);
        verify(it, nombre);
        return it;
    }

    function abrir(clave) {
        Settings.open(clave, "DP-1");
        const s = findChild(host, "seccion");
        verify(s);
        tryVerify(() => s.item !== null, 2000, "se cargó " + clave);
        waitForRendering(s.item);
        return s.item;
    }

    function initTestCase() {
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        evento({ ev: "compositor", name: "hyprland" });
    }

    function init() {
        Config.set("calma", "si");
        Settings.close();
        tryCompare(host, "visibleHere", false);
        for (const f of Object.keys(Core.errores))
            Core.clearError(f);
        Stub.proceso.escrito = [];
    }

    function cleanup() {
        Settings.close();
        Config.set("calma", "no");
    }

    function test_each_section_shows_its_errors_data() {
        return [
            { tag: "atajos", seccion: "atajos", fuente: "config", msg: "No se pudo empezar la captura de teclas: Hyprland no responde." },
            { tag: "pantalla", seccion: "pantalla", fuente: "display", msg: "no se pudo aplicar: modo no admitido" },
            // Apariencia vuelve a pedir la carpeta al abrirse: el error de antes se borra y el
            // núcleo contesta con el de ahora.
            { tag: "apariencia-fondos", seccion: "apariencia", fuente: "wallpapers", msg: "no se pudo crear la carpeta de fondos", pide: "wallpaper_dir" },
            { tag: "apariencia-matugen", seccion: "apariencia", fuente: "palette", msg: "matugen: no está instalado" },
            { tag: "sonido", seccion: "sonido", fuente: "ruido", msg: "hace falta noise-suppression-for-voice" },
            { tag: "energia-logind", seccion: "energia", fuente: "logind", msg: "no se pudo tomar el inhibidor de logind" },
            { tag: "energia-greeter", seccion: "energia", fuente: "greeter", msg: "falló la pantalla de inicio: a propósito" }
        ];
    }

    function test_each_section_shows_its_errors(d) {
        // Llega con la sección cerrada (logind al arrancar, por ejemplo).
        error(d.fuente, d.msg);
        compare(Core.errores[d.fuente], d.msg);
        abrir(d.seccion);
        if (d.pide) {
            compare(pedidos(d.pide).length, 1);
            verify(!(d.fuente in Core.errores));
            error(d.fuente, d.msg);
        }
        const fallo = hijo("fallo-" + d.fuente);
        verify(fallo.visible);
        compare(hijo("fallo-" + d.fuente + "-fila").desc, d.msg);
        // Cerrar el aviso lo borra. Antes, las filas se acomodan (el aviso que apareció empuja lo
        // de abajo) y se baja hasta el aviso, que en una sección larga puede quedar fuera de la vista.
        Settings.jump = "fallo-" + d.fuente;
        tryCompare(Settings, "jump", "", 1000);
        const cerrar = hijo("fallo-" + d.fuente + "-cerrar");
        mouseClick(cerrar, cerrar.width / 2, cerrar.height / 2);
        verify(!(d.fuente in Core.errores));
        verify(!fallo.visible);
    }

    function test_error_while_open_shows_too() {
        abrir("sonido");
        verify(!hijo("fallo-ruido").visible);
        error("ruido", "falló la reducción de ruido");
        verify(hijo("fallo-ruido").visible);
    }

    function test_next_request_of_that_kind_clears_it() {
        error("ruido", "falló la reducción de ruido");
        error("logind", "sin inhibidor");
        Core.setRuido(true);
        verify(!("ruido" in Core.errores));
        // Los de otras fuentes quedan.
        compare(Core.errores.logind, "sin inhibidor");
        // Una consulta no borra el de la pantalla (se pide al abrir Pantalla).
        error("display", "no se pudo aplicar");
        abrir("pantalla");
        verify(hijo("fallo-display").visible);
        Core.revertDisplay();
        verify(!hijo("fallo-display").visible);
    }

    function test_errors_without_source_are_not_kept() {
        error("", "pedido inválido");
        compare(Object.keys(Core.errores), []);
    }
}
