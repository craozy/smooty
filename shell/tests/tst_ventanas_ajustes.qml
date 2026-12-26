import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../settings/sections"
import "../settings/settings.js" as S

// Ajustes → Ventanas (el estilo de Alt + Tab, «Solo este escritorio» y «Probar»), el botón de la
// chuleta en Atajos y Restablecer.
TestCase {
    id: caso
    name: "AjustesVentanas"
    when: windowShown
    width: 900
    height: 1200
    visible: true

    Component {
        id: cVentanas

        Ventanas {
            width: 700
        }
    }

    Component {
        id: cAtajos

        Atajos {
            width: 700
        }
    }

    Component {
        id: cSistema

        Sistema {
            width: 700
        }
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function todos(item, nombre, lista) {
        const r = lista || [];
        if (item.objectName === nombre && item.visible)
            r.push(item);
        for (let i = 0; i < item.children.length; i++)
            todos(item.children[i], nombre, r);
        return r;
    }

    function uno(item, nombre) {
        const r = todos(item, nombre);
        compare(r.length, 1, nombre);
        return r[0];
    }

    function crear(componente) {
        const p = createTemporaryObject(componente, caso);
        verify(p);
        waitForRendering(p);
        return p;
    }

    function initTestCase() {
        verify(Core);
        verify(Stub.proceso);
    }

    function init() {
        Config.set("lengua", "es");
        Config.set("altab", "vista");
        Config.set("atSolo", "no");
        Config.set("atajos", {});
        Motion.still = true;
        Panels.close();
        Settings.screen = "HDMI-A-1";
        Quickshell.screens = [{ name: "DP-1" }, { name: "HDMI-A-1" }];
        evento({ ev: "binds", actions: [{ id: "alttab", label: "Cambiar de ventana", group: "ventanas", keys: "Alt + Tab", mods_only: false }] });
    }

    function cleanup() {
        AltTab.cancel();
        Settings.screen = "";
        Quickshell.screens = [];
    }

    function test_la_busqueda_lleva_a_ventanas() {
        for (const q of ["alt + tab", "vista previa de las ventanas", "solo las ventanas"]) {
            const r = S.search(q);
            compare(r[0].tab, "ventanas", q);
            compare(r[0].jump, "mc-altab", q);
            compare(r[0].short, "Ventanas", q);
        }
        compare(S.search("chuleta")[0].tab, "atajos");
    }

    function test_estilos() {
        const p = crear(cVentanas);
        verify(uno(p, "mc-altab"));
        const tiles = ["vista", "iconos", "lista"].map(s => uno(p, "tile-" + s));
        compare(tiles.map(t => t.name), ["Vista previa", "Íconos", "Lista"]);
        compare(tiles.map(t => t.selected), [true, false, false]);
        // Cada uno con su vista previa, y la caja más alta que la de los módulos.
        for (const t of tiles) {
            verify(t.preview);
            compare(t.preview.look, t.look);
        }
        compare(tiles[0].boxH, 5.6 * Config.em);
        mouseClick(tiles[2]);
        compare(Config.c.altab, "lista");
        compare(tiles.map(t => t.selected), [false, false, true]);
    }

    function test_las_vistas_previas_muestran_las_ventanas() {
        evento({ ev: "windows", list: [] });
        const p = crear(cVentanas);
        compare(p.muestra, ["terminal", "code", "folder"]);
        evento({ ev: "windows", list: [{ id: "a", app: "raro", title: "x", workspace: "1", output: "", focused: true, fullscreen: false, used: 1 }] });
        // Sin una app conocida, el de ventana.
        compare(p.muestra, ["web_asset", "terminal", "code"]);
    }

    function test_solo_este_escritorio() {
        const p = crear(cVentanas);
        const s = uno(p, "solo");
        verify(!s.checked);
        mouseClick(s);
        compare(Config.c.atSolo, "si");
        verify(s.checked);
        mouseClick(s);
        compare(Config.c.atSolo, "no");
    }

    function test_probar_abre_sin_esperar_alt() {
        const p = crear(cVentanas);
        compare(uno(p, "probar").parent.parent.desc, "También con Alt + Tab desde cualquier lado");
        mouseClick(uno(p, "probar"));
        compare(Panels.shown, { name: "alt", screen: "HDMI-A-1" });
        verify(!AltTab.kb);
        // Con la combinación que eligió la persona.
        Config.set("atajos", { alttab: "Super + Tab" });
        Motion.still = true;
        compare(uno(p, "probar").parent.parent.desc, "También con Super + Tab desde cualquier lado");
    }

    function test_atajos_abre_la_chuleta() {
        const p = crear(cAtajos);
        mouseClick(uno(p, "ver-chuleta"));
        compare(Panels.shown, { name: "keys", screen: "HDMI-A-1" });
    }

    function test_restablecer_vuelve_alt_tab_a_fabrica() {
        Config.set("altab", "iconos");
        Config.set("atSolo", "si");
        Motion.still = true;
        const p = crear(cSistema);
        mouseClick(uno(p, "restablecer"));
        compare(Config.c.altab, "vista");
        compare(Config.c.atSolo, "no");
    }

    // También los emojis y el modo juego; la lista de juegos (es tuya) y la marca, no.
    function test_restablecer_vuelve_emojis_y_modo_juego_a_fabrica() {
        Config.set("jBarra", "no");
        Config.set("jAuto", "si");
        Config.set("emoAl", "copiar");
        Config.set("emoTono", 3);
        Config.set("juegos", ["retroarch"]);
        Motion.still = true;
        const p = crear(cSistema);
        mouseClick(uno(p, "restablecer"));
        compare(Config.c.jBarra, "si");
        compare(Config.c.jAuto, "no");
        compare(Config.c.emoAl, "escribir");
        compare(Config.c.emoTono, 0);
        compare(Config.c.juegos, ["retroarch"]);
        Config.set("juegos", []);
        Motion.still = true;
    }
}
