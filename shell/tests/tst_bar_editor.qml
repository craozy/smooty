import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../settings/sections"

// El editor de la barra: arrastrar módulos entre zonas y las opciones del elegido.
TestCase {
    id: caso
    name: "EditorDeBarra"
    when: windowShown
    width: 900
    height: 900
    // TestCase es invisible por defecto y así no recibe el mouse.
    visible: true

    Component {
        id: cBarra

        Barra {
            width: 900
        }
    }

    property var barra: null

    function initTestCase() {
        verify(Config);
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        verify(Config.leido);
    }

    function init() {
        Config.set("calma", "si");
        Config.set("mods", { izq: ["run", "tags", "title"], cen: ["clock"], der: ["mus", "tray", "ctl", "bell", "set"] });
        Config.set("fecha", "si");
        barra = createTemporaryObject(cBarra, caso);
        verify(barra);
        waitForRendering(barra);
    }

    function cleanup() {
        Config.set("calma", "no");
        Settings.tab = "barra";
        Settings.jump = "";
    }

    function pieza(nombre) {
        const p = findChild(barra, nombre);
        verify(p, nombre);
        return p;
    }

    // Centro de un chip o una zona, en coordenadas del test (no se mueven al arrastrar).
    function centro(nombre) {
        const p = pieza(nombre);
        return p.mapToItem(caso, p.width / 2, p.height / 2);
    }

    function arrastrar(desde, hasta) {
        mousePress(caso, desde.x, desde.y);
        mouseMove(caso, desde.x + 10, desde.y + 10, -1, Qt.LeftButton);
        mouseMove(caso, hasta.x, hasta.y, -1, Qt.LeftButton);
    }

    function soltar(en) {
        mouseRelease(caso, en.x, en.y);
    }

    function mods() {
        return JSON.stringify(Config.c.mods);
    }

    // Las filas propias de la isla elegida que se ven.
    function extras() {
        const nombres = ["estilo", "espacios"];
        return nombres.filter(n => pieza("extra-" + n).visible);
    }

    function test_cabecera_lleva_a_modulos() {
        compare(pieza("modulos-texto").text, "Módulos: arrastralos para ordenarlos; su estilo está en Módulos");
        const abrir = pieza("abrir-modulos");
        compare(abrir.text, "Abrir Módulos");
        mouseClick(abrir);
        compare(Settings.tab, "modulos");
        compare(Settings.jump, "");
    }

    function test_drag_chip_to_other_zone() {
        const zona = pieza("zona-der");
        const hasta = zona.mapToItem(caso, zona.width / 2, zona.height - 4);
        arrastrar(centro("chip-clock"), hasta);
        // Mientras vuela, el original queda apagado y todavía no se guardó nada.
        compare(pieza("chip-clock").opacity, 0.3);
        verify(pieza("vuela").visible);
        compare(Config.c.mods.cen, ["clock"]);
        soltar(hasta);
        compare(Config.c.mods.der, ["mus", "tray", "ctl", "bell", "set", "clock"]);
        compare(Config.c.mods.cen, []);
        compare(pieza("chip-clock").opacity, 1);
        verify(!findChild(barra, "vuela") || !findChild(barra, "vuela").visible);
    }

    function test_drag_chip_between_two_chips() {
        const tray = pieza("chip-tray");
        const arriba = tray.mapToItem(caso, tray.width / 2, 2);
        arrastrar(centro("chip-clock"), arriba);
        soltar(arriba);
        compare(Config.c.mods.der, ["mus", "clock", "tray", "ctl", "bell", "set"]);
    }

    function test_short_move_is_click() {
        const antes = mods(), p = centro("chip-run");
        mousePress(caso, p.x, p.y);
        mouseMove(caso, p.x + 4, p.y, -1, Qt.LeftButton);
        mouseRelease(caso, p.x + 4, p.y);
        compare(mods(), antes);
        compare(pieza("editor").sel, "run");
        compare(pieza("mopt").title, "Launcher");
        verify(pieza("chip-run").selected);
        verify(!pieza("chip-clock").selected);
    }

    function test_dropping_last_chip_keeps_mods() {
        Config.set("mods", { izq: [], cen: ["clock"], der: [] });
        waitForRendering(barra);
        const antes = mods(), hasta = centro("zona-libre");
        arrastrar(centro("chip-clock"), hasta);
        soltar(hasta);
        compare(mods(), antes);
        compare(pieza("editor").sel, "clock");
        // El chip volvió a la zona del centro.
        const zona = pieza("zona-cen"), chip = centro("chip-clock");
        const local = zona.mapFromItem(caso, chip.x, chip.y);
        verify(zona.contains(local));
    }

    function test_mopt_for_clock() {
        compare(pieza("editor").sel, "clock");
        compare(pieza("mopt").title, "Fecha y hora");
        compare(extras(), ["estilo"]);
        const fila = pieza("extra-estilo");
        compare(fila.label, "Estilo y opciones");
        compare(fila.desc, "Clásico");
        Config.set("reloj", "insignia");
        compare(fila.desc, "Insignia");
        Config.set("reloj", "clasico");
        // Las opciones del reloj se mudaron a Módulos.
        for (const n of ["extra-fecha", "extra-segundos", "extra-formato", "extra-tags", "extra-cancion", "extra-volnum", "sw-fecha"])
            verify(!findChild(barra, n), n);
        const ver = pieza("ver-en-modulos");
        compare(ver.text, "Ver en Módulos");
        mouseClick(ver);
        compare(Settings.tab, "modulos");
        compare(Settings.jump, "mc-clock");
    }

    function test_mopt_of_each_island() {
        const editor = pieza("editor");
        editor.sel = "tags";
        compare(extras(), ["estilo", "espacios"]);
        compare(pieza("extra-estilo").desc, "Formas");
        Stub.proceso.stdout.read(JSON.stringify({ ev: "compositor", name: "niri" }));
        compare(extras(), ["estilo"]);
        Stub.proceso.stdout.read(JSON.stringify({ ev: "compositor", name: "sway" }));
        editor.sel = "mus";
        compare(extras(), ["estilo"]);
        editor.sel = "ctl";
        compare(extras(), ["estilo"]);
        compare(pieza("extra-estilo").desc, "Íconos");
        // También los que todavía no tienen la clave en la config: el de fábrica.
        editor.sel = "run";
        compare(extras(), ["estilo"]);
        compare(pieza("extra-estilo").desc, "Ícono");
        mouseClick(pieza("ver-en-modulos"));
        compare(Settings.jump, "mc-run");
    }

    function test_orden() {
        const editor = pieza("editor");
        editor.sel = "tags";
        pieza("antes").clicked();
        compare(Config.c.mods.izq, ["tags", "run", "title"]);
        pieza("despues").clicked();
        compare(Config.c.mods.izq, ["run", "tags", "title"]);
        editor.sel = "pow";
        verify(!pieza("fila-orden").visible);
    }

    function test_lugar_oculto() {
        compare(pieza("seg-lugar").current, "cen");
        pieza("seg-lugar").picked("");
        compare(Config.c.mods.cen, []);
        compare(pieza("seg-lugar").current, "");
        verify(!pieza("fila-orden").visible);
        const zona = pieza("zona-libre"), chip = centro("chip-clock");
        verify(zona.contains(zona.mapFromItem(caso, chip.x, chip.y)));
        pieza("seg-lugar").picked("izq");
        compare(Config.c.mods.izq, ["run", "tags", "title", "clock"]);
    }
}
