import QtQuick
import QtTest
import "../core"
import "../bar"
import "../notch"
import "../notch/notch.js" as N
import "../panels"
import "../widgets" as W

// El notch: sus formas, los colores de lo que va encima y los paneles que cuelgan de él.
TestCase {
    id: caso
    name: "Notch"
    when: windowShown
    width: 1280
    height: 800
    visible: true

    component Isla: Item {
        property Item face: cara
        property bool morphed: false

        width: 100
        height: 40

        Rectangle {
            id: cara
            x: 10
            width: 80
            height: 40
        }
    }

    Isla { id: reloj; x: 540 }
    Isla { id: musica; x: 640 }
    Isla { id: estado; x: 1100 }

    QtObject {
        id: barra

        function islands() {
            return [{ sel: "#p-clock", zone: 1, island: reloj }, { sel: "#mus", zone: 1, island: musica }, { sel: "#p-ctl", zone: 2, island: estado }];
        }

        function notchRect() {
            return { x: 500, y: Config.c.lugar === "abajo" ? 760 : 0, w: 280, h: 40 };
        }
    }

    PanelHost {
        id: host
        width: caso.width
        height: caso.height
        bar: barra
        screenName: "DP-1"
        primary: true
        resolveFile: name => Qt.resolvedUrl("fixtures/Contenido.qml")
    }

    Notch {
        id: notch
        width: caso.width
        height: caso.height
        tall: 40
        radius: 10
    }

    Item {
        id: sobreNegro

        property var paleta: null

        W.Label { id: letra; text: "x" }
        Island {
            id: isla
            inNotch: true
        }
    }

    // Cambiar la configuración vuelve a poner el movimiento que diga ella.
    function poner(cambios) {
        Config.setAll(cambios);
        Motion.still = true;
    }

    function init() {
        poner({ barra: "notch", costados: "sueltos", ncolor: "negro", lugar: "arriba", abrir: "transforma", redondez: 100 });
        Core.rounding = 10;
        for (const i of [reloj, musica, estado])
            i.y = 0;
    }

    function cleanup() {
        Motion.still = true;
        Panels.close();
        host.instances.forEach(i => i.shut());
        tryVerify(() => host.instances.length === 0, 1000);
        notch.medio = notch.izq = notch.der = null;
        poner({ barra: "islas" });
    }

    function test_shapes_follow_the_modules() {
        const medio = findChild(notch, "notch"), izq = findChild(notch, "pestana-izq"), der = findChild(notch, "pestana-der");
        verify(!medio.visible);
        notch.medio = [500, 780];
        notch.izq = [0, 200];
        notch.der = [1000, 1280];
        tryVerify(() => medio.visible && izq.visible && der.visible);
        compare([medio.x, medio.y, medio.width, medio.height], [500, 0, 280, 40]);
        compare([izq.x, izq.width], [0, 200]);
        compare([der.x, der.width], [1000, 280]);
        notch.medio = [450, 830];
        compare(medio.width, 380);
        // Con el puntero encima crece un poco.
        notch.hovered = true;
        compare(medio.width, 380 + .7 * Config.em);
        verify(medio.height > 40);
        notch.hovered = false;
        // Abajo, pegado al otro borde.
        notch.abajo = true;
        compare(medio.y, 760);
        notch.abajo = false;
        // Un panel ocupa su lugar.
        notch.taken = true;
        compare(medio.opacity, 0);
        notch.taken = false;
        notch.izq = null;
        verify(!izq.visible);
        verify(medio.visible);
    }

    function test_new_shape_grows_from_the_edge() {
        Motion.still = false;
        const medio = findChild(notch, "notch");
        notch.medio = [500, 780];
        // Sale en su lugar y baja desde el borde.
        compare(medio.x, 500);
        verify(medio.height < 40);
        tryCompare(medio, "height", 40, 3000);
    }

    function test_lens_is_optional() {
        const lente = findChild(notch, "lente");
        notch.medio = [500, 780];
        verify(!lente.visible);
        poner({ lente: "si" });
        verify(lente.visible);
        poner({ lente: "no" });
    }

    function test_colors_come_from_the_nearest_palette() {
        compare(letra.th, Theme);
        sobreNegro.paleta = Theme.black;
        compare(letra.th, Theme.black);
        compare(isla.th, Theme.black);
        compare(String(Theme.black.surface), "#000000");
        compare(String(letra.color), String(Theme.black.on));
        sobreNegro.paleta = null;
        compare(letra.th, Theme);
    }

    function test_island_in_the_notch_has_no_background() {
        compare(isla.tint.a, 0);
        poner({ barra: "islas" });
        verify(isla.tint.a > 0);
    }

    function test_center_panel_is_the_notch() {
        Motion.still = false;
        Panels.toggle("dash", "DP-1");
        const p = host.instances[0];
        verify(p.fromNotch);
        // Arranca del tamaño del notch, no del reloj, y tapa a todo el centro.
        compare([p.x, p.y, p.width, p.height], [500, 0, 280, 40]);
        verify(host.notchTaken);
        verify(reloj.morphed && musica.morphed && !estado.morphed);
        compare(p.th, Theme.black);
        tryCompare(p, "width", 44 * Config.em, 3000);
        compare(p.y, 0);
        const forma = findChild(p, "cuelga");
        verify(forma.visible);
        tryCompare(forma, "curve", 1.1 * Config.em, 3000);
        // Otro panel del centro reusa el mismo notch.
        Panels.toggle("music", "DP-1");
        compare(host.instances.length, 1);
        compare(host.instances[0], p);
        Panels.close();
        tryVerify(() => host.instances.length === 0, 3000);
        verify(!reloj.morphed && !musica.morphed && !host.notchTaken);
    }

    function test_side_panel_loose_and_in_a_tab() {
        Panels.toggle("ctl", "DP-1");
        let p = host.instances[0];
        verify(!p.fromNotch && !host.notchTaken);
        compare(p.y, 0);
        compare(p.x + p.width, 1200);
        poner({ costados: "pestanas" });
        host.relayout();
        compare(p.x + p.width, 1280);
        verify(findChild(p, "cuelga").flush === "r");
        // El contenido queda entero adentro de la pantalla.
        compare(p.width, 27 * Config.em);
    }

    function test_bottom_and_desprende() {
        poner({ lugar: "abajo" });
        for (const i of [reloj, musica, estado])
            i.y = 760;
        Panels.toggle("dash", "DP-1");
        let p = host.instances[0];
        compare(p.y + p.height, 800);
        Panels.close();
        tryVerify(() => host.instances.length === 0, 1000);
        poner({ lugar: "arriba", abrir: "desprende" });
        for (const i of [reloj, musica, estado])
            i.y = 0;
        Panels.toggle("dash", "DP-1");
        p = host.instances[0];
        verify(!p.hang && !host.notchTaken);
        compare(p.y, 48);
        verify(!findChild(p, "cuelga").visible);
        // Sigue siendo negro.
        compare(p.th, Theme.black);
    }

    function test_theme_color_keeps_the_theme() {
        poner({ ncolor: "tema" });
        Panels.toggle("dash", "DP-1");
        compare(host.instances[0].th, Theme);
        compare(notch.color, Theme.glass);
    }
}
