import QtQuick
import QtTest
import Quickshell
import "../core"
import "../bar"
import "../settings/sections"
import "../bar/bar.js" as B
import "../core/config.js" as C

// Módulos agrupados en una isla compartida: un fondo por grupo debajo de las islas, que pierden
// el suyo, con un divisor entre vecinos, como `#isl` y `joinUI()` del prototipo. Bar no se
// puede crear acá: se arma la fila como la arma Bar, con islas de prueba.
TestCase {
    id: caso
    name: "GruposBarra"
    when: windowShown
    width: 1000
    height: 300
    visible: true

    // Anchos de las islas de prueba.
    readonly property var anchos: ({ mus: 120, tray: 90, ctl: 110, bell: 50, set: 50 })

    Item {
        id: fila
        width: 1000
        height: 40

        Shared {
            id: compartidas
            width: fila.width
            height: fila.height
        }

        Repeater {
            id: islas
            model: ["mus", "tray", "ctl", "bell", "set"]

            Island {
                required property string modelData
                readonly property string sel: B.MO[modelData][0]

                objectName: modelData
                // Como Bar: el lugar que le dio `fit()`.
                x: compartidas.lay.x[sel] !== undefined ? compartidas.lay.x[sel] : 0
                width: compartidas.lay.w[sel] !== undefined ? compartidas.lay.w[sel] : 0
                visible: compartidas.lay.x[sel] !== undefined
                full: caso.anchos[modelData]
                grouped: compartidas.grouped(modelData)
                edge: compartidas.edge(modelData)
            }
        }
    }

    Component {
        id: cApagar

        Power {
            y: 100
            grouped: true
        }
    }

    Component {
        id: cCompartidas

        // Como en Bar: `lay` atado desde que nace.
        Shared {
            width: 1000
            height: 40
            lay: compartidas.lay
        }
    }

    Component {
        id: sistema

        Sistema {
            width: 600
        }
    }

    function isla(k) {
        for (let i = 0; i < islas.count; i++) {
            if (islas.itemAt(i).modelData === k)
                return islas.itemAt(i);
        }
        return null;
    }

    function todos(item, nombre, lista) {
        const r = lista || [];
        if (item.objectName === nombre && item.visible)
            r.push(item);
        for (let i = 0; i < item.children.length; i++)
            todos(item.children[i], nombre, r);
        return r;
    }

    function fondos() {
        return todos(compartidas, "compartida");
    }

    // Lo que hace `_fit()` de Bar con estas islas en una barra de `ancho` px.
    function acomodar(ancho) {
        const em = Config.em, zones = { izq: [], cen: [], der: [] };
        for (const z of B.ZONES) {
            zones[z] = Config.c.mods[z].filter(k => isla(k)).map(k => {
                return { sel: B.MO[k][0], w: anchos[k], min: anchos[k], g: compartidas.g(k) };
            });
        }
        compartidas.lay = B.fit(zones, ancho, .5 * em, .4 * em, .2 * em);
    }

    function init() {
        Quickshell.screens = [];
        // Movimiento reducido desde la config: así sigue así con cada Config.set.
        Config.set("calma", "si");
        Config.set("barra", "islas");
        Config.set("divisor", "si");
        Config.set("mods", { izq: [], cen: [], der: ["mus", "tray", "ctl", "bell", "set"] });
        Config.set("grupos", [["ctl", "bell", "set"]]);
        acomodar(1000);
    }

    function cleanup() {
        Config.set("mods", C.copy(C.DEF.mods));
        Config.set("grupos", []);
        Config.set("divisor", "si");
        Config.set("barra", "islas");
        Config.set("calma", "no");
    }

    function derecha(k) {
        const s = B.MO[k][0];
        return compartidas.lay.x[s] + compartidas.lay.w[s];
    }

    function test_un_solo_fondo_cubre_el_grupo() {
        const f = fondos();
        compare(f.length, 1);
        compare(f[0].x, compartidas.lay.x["#p-ctl"]);
        compare(f[0].x + f[0].width, derecha("set"));
        compare(f[0].height, fila.height);
        compare(f[0].color, Theme.glass);
        compare(f[0].radius, fila.height / 2 * Math.min(1, Config.c.redondez / 100));
        // Los agrupados no tienen fondo propio; los demás sí.
        for (const k of ["ctl", "bell", "set"]) {
            verify(isla(k).grouped, k);
            compare(findChild(isla(k), "fondo").color, Qt.rgba(0, 0, 0, 0), k);
        }
        for (const k of ["mus", "tray"]) {
            verify(!isla(k).grouped, k);
            compare(findChild(isla(k), "fondo").color, Theme.glass, k);
        }
        // Entre los agrupados queda menos espacio: .2em en vez de .4em.
        compare(compartidas.lay.x["#p-bell"], derecha("ctl") + .2 * Config.em);
        compare(compartidas.lay.x["#p-ctl"], derecha("tray") + .4 * Config.em);
    }

    function test_dos_grupos_dos_fondos() {
        Config.set("grupos", [["mus", "tray"], ["bell", "set"]]);
        acomodar(1000);
        const f = fondos().sort((a, b) => a.x - b.x);
        compare(f.length, 2);
        compare(f[0].x, compartidas.lay.x["#mus"]);
        compare(f[0].x + f[0].width, derecha("tray"));
        compare(f[1].x, compartidas.lay.x["#p-bell"]);
        compare(f[1].x + f[1].width, derecha("set"));
        verify(!isla("ctl").grouped);
    }

    function test_divisor_entre_vecinos() {
        compare(isla("ctl").edge, "first");
        compare(isla("bell").edge, "middle");
        compare(isla("set").edge, "last");
        compare(isla("mus").edge, "solo");
        // La línea va en el borde izquierdo del que se pega al anterior.
        verify(!findChild(isla("ctl"), "divisor").visible);
        verify(!findChild(isla("mus"), "divisor").visible);
        for (const k of ["bell", "set"]) {
            const d = findChild(isla(k), "divisor");
            verify(d.visible, k);
            compare(d.x, 0);
            compare(d.width, 1);
            compare(d.y, isla(k).height * .28);
            compare(d.height, isla(k).height * .44);
            compare(d.color, Qt.rgba(Theme.dim.r, Theme.dim.g, Theme.dim.b, .45));
        }
        Config.set("divisor", "no");
        for (const k of ["bell", "set"])
            verify(!findChild(isla(k), "divisor").visible, k);
    }

    function test_continua_sin_fondos_extra() {
        Config.set("barra", "continua");
        acomodar(1000);
        compare(fondos().length, 0);
        for (const k of ["ctl", "bell", "set"]) {
            verify(!isla(k).grouped, k);
            compare(isla(k).edge, "solo", k);
            verify(!findChild(isla(k), "divisor").visible, k);
        }
        // Sin islas compartidas, el espacio de siempre.
        compare(compartidas.lay.x["#p-bell"], derecha("ctl") + .4 * Config.em);
        // Los grupos siguen guardados: al volver a Islas, vuelven.
        compare(Config.c.grupos, [["ctl", "bell", "set"]]);
        Config.set("barra", "islas");
        acomodar(1000);
        compare(fondos().length, 1);
        verify(isla("bell").grouped);
    }

    function test_escondido_por_falta_de_lugar() {
        Config.set("grupos", [["tray", "ctl", "bell"]]);
        acomodar(1000);
        compare(fondos()[0].x, compartidas.lay.x["#p-tray"]);
        // Sin lugar, `fit()` esconde la bandeja: el fondo cubre solo lo que se ve.
        acomodar(400);
        verify(compartidas.lay.hidden.indexOf("#p-tray") >= 0);
        verify(!isla("tray").visible);
        const f = fondos();
        compare(f.length, 1);
        compare(f[0].x, compartidas.lay.x["#p-ctl"]);
        compare(f[0].x + f[0].width, derecha("bell"));
        compare(isla("ctl").edge, "first");
    }

    function test_el_fondo_se_mueve_con_el_resorte() {
        Config.set("calma", "no");
        const antes = fondos()[0].x;
        // Más angosta: el grupo se corre a la izquierda.
        acomodar(900);
        const despues = compartidas.lay.x["#p-ctl"];
        verify(despues < antes);
        compare(fondos()[0].x, antes);
        tryVerify(() => fondos()[0].x < antes && fondos()[0].x > despues, 1000);
        tryCompare(fondos()[0], "x", despues, 3000);
        compare(fondos()[0].x + fondos()[0].width, derecha("set"));
    }

    function test_con_movimiento_reducido_salta() {
        acomodar(900);
        compare(fondos()[0].x, compartidas.lay.x["#p-ctl"]);
        compare(fondos()[0].x + fondos()[0].width, derecha("set"));
    }

    function test_un_grupo_nuevo_crece_desde_su_primer_modulo() {
        // A la izquierda, así el primero no se mueve al juntarse.
        Config.set("mods", { izq: ["ctl", "bell", "set"], cen: [], der: ["mus", "tray"] });
        Config.set("grupos", []);
        acomodar(1000);
        compare(fondos().length, 0);
        Config.set("calma", "no");
        Config.set("grupos", [["ctl", "bell", "set"]]);
        acomodar(1000);
        const f = fondos();
        compare(f.length, 1);
        compare(f[0].x, 0);
        compare(f[0].width, compartidas.lay.w["#p-ctl"]);
        tryVerify(() => f[0].width > compartidas.lay.w["#p-ctl"] && f[0].width < derecha("set") - 1, 1000);
        tryCompare(f[0], "width", derecha("set"), 3000);
        compare(f[0].x, 0);
    }

    // Cada módulo con su estilo: Apagar en Acento conserva su fondo de error aunque comparta isla.
    function test_apagar_en_acento_conserva_su_fondo() {
        // Con Qt < 6.7 el ícono no carga, y avisa.
        if (Qt.createComponent("../bar/Icon.qml").status === Component.Error)
            ignoreWarning(new RegExp("Icon\\.qml.*variableAxes"));
        const apagar = createTemporaryObject(cApagar, caso);
        verify(apagar);
        const fondo = findChild(apagar, "fondo");
        Config.set("apagar", "acento");
        compare(fondo.color, Theme.err);
        Config.set("apagar", "icono");
        compare(fondo.color, Qt.rgba(0, 0, 0, 0));
        apagar.grouped = false;
        compare(fondo.color, Theme.glass);
    }

    function test_restablecer_sin_grupos_y_con_divisor() {
        Config.set("divisor", "no");
        const p = createTemporaryObject(sistema, caso);
        verify(p);
        waitForRendering(p);
        const boton = todos(p, "restablecer");
        compare(boton.length, 1);
        mouseClick(boton[0]);
        compare(Config.c.grupos, []);
        compare(Config.c.divisor, "si");
    }

    // Los fondos salen solo de `lay`: cambiar los módulos o los grupos no hace nada hasta que
    // Bar los vuelve a acomodar, así nunca se mezcla el orden nuevo con los lugares viejos.
    function test_un_modulo_soltado_en_otra_zona_crece_desde_su_lugar_nuevo() {
        Config.set("mods", { izq: ["mus", "tray"], cen: [], der: ["ctl", "bell", "set"] });
        Config.set("grupos", []);
        acomodar(1000);
        compare(fondos().length, 0);
        Config.set("calma", "no");
        // Como soltar la bandeja encima de Red en el editor de Barra.
        Config.set("mods", { izq: ["mus"], cen: [], der: ["ctl", "tray", "bell", "set"] });
        Config.set("grupos", [["ctl", "tray"]]);
        compare(fondos().length, 0);
        verify(!isla("tray").grouped);
        acomodar(1000);
        const f = fondos();
        compare(f.length, 1);
        compare(f[0].x, compartidas.lay.x["#p-ctl"]);
        compare(f[0].width, compartidas.lay.w["#p-ctl"]);
        verify(isla("tray").grouped);
        tryCompare(f[0], "width", derecha("tray") - compartidas.lay.x["#p-ctl"], 3000);
        compare(f[0].x, compartidas.lay.x["#p-ctl"]);
    }

    // Uno nuevo con `lay` ya puesto dibuja sus fondos de entrada.
    function test_nace_con_sus_fondos() {
        const otro = createTemporaryObject(cCompartidas, caso);
        verify(otro);
        const f = todos(otro, "compartida");
        compare(f.length, 1);
        compare(f[0].x, compartidas.lay.x["#p-ctl"]);
        compare(f[0].x + f[0].width, derecha("set"));
    }
}
