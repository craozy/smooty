import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../settings/sections"
import "../settings/settings.js" as S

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
        Config.set("grupos", []);
        Config.set("barra", "islas");
        Config.set("divisor", "si");
        Config.set("fecha", "si");
        barra = createTemporaryObject(cBarra, caso);
        verify(barra);
        waitForRendering(barra);
    }

    function cleanup() {
        Config.set("calma", "no");
        Config.set("grupos", []);
        Config.set("barra", "islas");
        Config.set("divisor", "si");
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
        const texto = "Arrastrá los módulos para ordenarlos. Soltá uno sobre otro para que compartan isla";
        compare(pieza("modulos-texto").text, texto);
        Config.set("barra", "continua");
        compare(pieza("modulos-texto").text, texto + " (se ve con la barra en Islas)");
        Config.set("barra", "islas");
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

    // Agrupa y deja todo dibujado.
    function agrupar(grupos) {
        Config.set("grupos", grupos);
        compare(Config.c.grupos, grupos);
        waitForRendering(barra);
    }

    function test_drop_on_chip_groups_them() {
        const ctl = centro("chip-ctl");
        arrastrar(centro("chip-clock"), ctl);
        // Mientras vuela encima, el de destino se resalta y todavía no se agrupó nada.
        verify(pieza("chip-ctl").target);
        verify(!pieza("chip-tray").target);
        verify(pieza("copia").joining);
        compare(Config.c.grupos, []);
        compare(Config.c.mods.cen, ["clock"]);
        soltar(ctl);
        compare(Config.c.mods.der, ["mus", "tray", "ctl", "clock", "bell", "set"]);
        compare(Config.c.mods.cen, []);
        compare(Config.c.grupos, [["ctl", "clock"]]);
        verify(!pieza("chip-ctl").target);
        compare(pieza("editor").sel, "clock");
    }

    function test_drop_on_grouped_chip_joins_its_group() {
        agrupar([["ctl", "bell"]]);
        const bell = centro("chip-bell");
        arrastrar(centro("chip-clock"), bell);
        verify(pieza("chip-bell").target);
        soltar(bell);
        compare(Config.c.mods.der, ["mus", "tray", "ctl", "bell", "clock", "set"]);
        compare(Config.c.grupos, [["ctl", "bell", "clock"]]);
    }

    function test_drop_on_neighbour_of_same_zone() {
        const ctl = centro("chip-ctl");
        arrastrar(centro("chip-bell"), ctl);
        verify(pieza("chip-ctl").target);
        soltar(ctl);
        compare(Config.c.mods.der, ["mus", "tray", "ctl", "bell", "set"]);
        compare(Config.c.grupos, [["ctl", "bell"]]);
    }

    function test_drop_between_reorders_and_ungroups() {
        agrupar([["tray", "ctl"]]);
        const set = pieza("chip-set");
        const entre = set.mapToItem(caso, set.width / 2, 2);
        arrastrar(centro("chip-tray"), entre);
        verify(!pieza("chip-set").target);
        verify(!pieza("copia").joining);
        soltar(entre);
        compare(Config.c.mods.der, ["mus", "ctl", "bell", "tray", "set"]);
        compare(Config.c.grupos, []);
    }

    function test_drop_between_two_of_a_group_joins_it() {
        agrupar([["tray", "ctl"]]);
        const ctl = pieza("chip-ctl");
        const entre = ctl.mapToItem(caso, ctl.width / 2, 1);
        arrastrar(centro("chip-clock"), entre);
        verify(!pieza("chip-ctl").target);
        soltar(entre);
        compare(Config.c.mods.der, ["mus", "tray", "clock", "ctl", "bell", "set"]);
        compare(Config.c.grupos, [["tray", "clock", "ctl"]]);
    }

    function test_drag_out_ungroups() {
        agrupar([["ctl", "bell"]]);
        const zona = pieza("zona-izq");
        const hasta = zona.mapToItem(caso, zona.width / 2, zona.height - 4);
        arrastrar(centro("chip-bell"), hasta);
        soltar(hasta);
        compare(Config.c.mods.izq, ["run", "tags", "title", "bell"]);
        compare(Config.c.grupos, []);
        agrupar([["mus", "tray"]]);
        const libre = centro("zona-libre");
        arrastrar(centro("chip-tray"), libre);
        soltar(libre);
        compare(Config.c.mods.der, ["mus", "ctl", "set"]);
        compare(Config.c.grupos, []);
    }

    function test_grouped_chips_are_drawn_joined() {
        agrupar([["tray", "ctl", "bell"]]);
        const em = Config.em;
        const [mus, tray, ctl, bell] = ["mus", "tray", "ctl", "bell"].map(m => pieza("chip-" + m));
        compare([mus.joinTop, mus.joinBottom], [false, false]);
        compare([tray.joinTop, tray.joinBottom], [false, true]);
        compare([ctl.joinTop, ctl.joinBottom], [true, true]);
        compare([bell.joinTop, bell.joinBottom], [true, false]);
        // Pegados: 3 px entre los de una isla compartida; .35em entre islas.
        fuzzyCompare(ctl.y - (tray.y + tray.height), 3, .01);
        fuzzyCompare(tray.y - (mus.y + mus.height), .35 * em, .01);
        // Las esquinas de adentro, más chicas.
        fuzzyCompare(ctl.radiusTop, .45 * em, .01);
        fuzzyCompare(tray.radiusTop, 1.45 * em, .01);
        fuzzyCompare(tray.radiusBottom, .45 * em, .01);
        // Un botón para separar en cada divisor.
        verify(!findChild(barra, "separar-mus-tray"));
        const corte = pieza("separar-ctl-bell");
        verify(pieza("separar-tray-ctl").visible);
        verify(corte.visible);
        compare(corte.icon, "link_off");
        // Centrado en el espacio entre los dos.
        const medio = ctl.mapToItem(caso, 0, ctl.height + 1.5).y;
        fuzzyCompare(corte.mapToItem(caso, 0, corte.height / 2).y, medio, .5);
        mouseClick(corte);
        compare(Config.c.grupos, [["tray", "ctl"]]);
        compare(Config.c.mods.der, ["mus", "tray", "ctl", "bell", "set"]);
        verify(!bell.joinTop);
        verify(!ctl.joinBottom);
        mouseClick(pieza("separar-tray-ctl"));
        compare(Config.c.grupos, []);
        verify(!findChild(barra, "separar-tray-ctl"));
        fuzzyCompare(ctl.y - (tray.y + tray.height), .35 * em, .01);
    }

    function test_isla_compartida() {
        const editor = pieza("editor"), fila = pieza("fila-isla");
        editor.sel = "ctl";
        verify(fila.visible);
        compare(fila.label, "Isla compartida");
        compare(fila.desc, "Tiene su propia isla");
        const antes = pieza("isla-anterior"), despues = pieza("isla-siguiente");
        compare([antes.text, despues.text], ["Unir al anterior", "Unir al siguiente"]);
        verify(antes.enabled && despues.enabled);
        mouseClick(antes);
        compare(Config.c.grupos, [["tray", "ctl"]]);
        compare(fila.desc, "Comparte isla con Bandeja");
        compare([antes.text, despues.text], ["Separar del anterior", "Unir al siguiente"]);
        mouseClick(despues);
        compare(Config.c.grupos, [["tray", "ctl", "bell"]]);
        compare(fila.desc, "Comparte isla con Bandeja, Notificaciones");
        compare(despues.text, "Separar del siguiente");
        mouseClick(antes);
        compare(Config.c.grupos, [["ctl", "bell"]]);
        compare(fila.desc, "Comparte isla con Notificaciones");
        Config.set("barra", "continua");
        compare(fila.desc, "Se ve con la barra en Islas");
        Config.set("barra", "islas");
        // Sin vecino de un lado, ese botón no hace nada.
        editor.sel = "mus";
        verify(!antes.enabled);
        verify(despues.enabled);
        compare(antes.text, "Unir al anterior");
        mouseClick(antes);
        compare(Config.c.grupos, [["ctl", "bell"]]);
        editor.sel = "set";
        verify(antes.enabled);
        verify(!despues.enabled);
        editor.sel = "clock";
        verify(!antes.enabled && !despues.enabled);
        // Oculto, no tiene isla.
        editor.sel = "pow";
        verify(!fila.visible);
    }

    function test_divisor() {
        // La búsqueda lo encuentra en esta sección.
        compare(S.IDX.find(x => x[0] === "Divisor de las islas compartidas")[1], "barra");
        compare(S.IDX.find(x => x[0] === "Agrupar módulos")[1], "barra");
        const sw = pieza("sw-divisor");
        verify(sw.checked);
        mouseClick(sw);
        compare(Config.c.divisor, "no");
        verify(!sw.checked);
        mouseClick(sw);
        compare(Config.c.divisor, "si");
        verify(sw.checked);
    }
}
