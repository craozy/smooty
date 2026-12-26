import QtQuick
import QtTest
import "../core"
import "../panels"

// El panel que nace de su isla: abrir, cambiar, cerrar y los de paso.
TestCase {
    id: caso
    name: "PanelHost"
    when: windowShown
    width: 1280
    height: 800
    // TestCase es invisible por defecto y así no recibe el mouse.
    visible: true

    component Isla: Item {
        property Item face: cara
        property bool morphed: false

        y: 8
        width: 120
        height: 40

        Rectangle {
            id: cara
            x: 10
            width: 100
            height: 40
            color: "white"
        }
    }

    Isla {
        id: reloj
        x: 580
    }

    Isla {
        id: estado
        x: 1150
    }

    QtObject {
        id: barra

        property bool vacia: false

        function islands() {
            return vacia ? [] : [{ sel: "#p-clock", zone: 1, island: reloj }, { sel: "#p-ctl", zone: 2, island: estado }];
        }
    }

    // Lo que hay debajo de los paneles, como el MouseArea `afuera` de la barra.
    MouseArea {
        id: debajo

        property int clics: 0

        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        hoverEnabled: true
        onPressed: clics++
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

    function init() {
        Motion.still = false;
        Shot.cancel();
        Shot.busy = false;
        barra.vacia = false;
        mouseMove(caso, 5, 790);
    }

    function cleanup() {
        // Se cierra todo de una, para que el próximo test arranque sin paneles.
        Motion.still = true;
        Panels.close();
        host.instances.forEach(i => i.shut());
        tryVerify(() => host.instances.length === 0, 1000);
        Motion.still = false;
    }

    function panel() {
        compare(host.instances.length, 1);
        return host.instances[0];
    }

    function test_open_grows_from_the_island_and_marks_it() {
        verify(!host.busy);
        Panels.toggle("ctl", "DP-1");
        const p = panel();
        // Arranca con el tamaño de la isla.
        compare(p.width, 120);
        compare(p.x, 1150);
        verify(estado.morphed);
        verify(!reloj.morphed);
        verify(host.busy);
        tryCompare(p, "width", 27 * Config.em, 3000);
        // Pegado al borde derecho de la isla.
        tryCompare(p, "x", 1270 - 27 * Config.em, 3000);
        tryCompare(p, "height", 200 + 2.2 * Config.em, 3000);
    }

    function test_close_returns_and_frees_the_island() {
        Panels.toggle("ctl", "DP-1");
        const p = panel();
        tryCompare(p, "width", 27 * Config.em, 3000);
        Panels.close();
        verify(!p.on);
        verify(estado.morphed);
        tryVerify(() => host.instances.length === 0, 3000);
        verify(!estado.morphed);
        verify(!host.busy);
    }

    function test_same_island_retargets() {
        Panels.toggle("dash", "DP-1");
        const p = panel();
        verify(reloj.morphed);
        Panels.toggle("music", "DP-1");
        // No hay isla de música: cae en el reloj y reusa su panel.
        compare(panel(), p);
        compare(p.name, "music");
        verify(p.old);
        verify(p.on);
        tryCompare(p, "width", 25 * Config.em, 3000);
    }

    function test_old_content_is_released_when_it_fades() {
        Panels.toggle("dash", "DP-1");
        const p = panel();
        tryCompare(p, "width", 44 * Config.em, 3000);
        const viejo = p.content;
        Panels.toggle("music", "DP-1");
        // El contenido de dash queda de fantasma, todavía cargado.
        verify(p.old);
        compare(p._old.content, viejo);
        verify(p.content !== viejo);
        // Cuando su opacidad llega a 0 se suelta, pero sigue siendo `old`.
        tryCompare(p._old, "content", null, 3000);
        verify(p.old);
        compare(p.f.ghostOpacity, 0);
    }

    function test_closing_with_old_brings_back_the_island_ghost() {
        Panels.toggle("dash", "DP-1");
        const p = panel();
        Panels.toggle("music", "DP-1");
        const fantasma = findChild(p, "fantasma");
        verify(fantasma);
        // Mientras el fantasma es el contenido viejo, el de la isla no se ve.
        compare(fantasma.opacity, 0);
        tryCompare(p, "width", 25 * Config.em, 3000);
        Panels.close();
        verify(!p.old);
        compare(p._old.content, null);
        // Al volver, el fantasma vuelve a ser la isla y aparece mientras se cierra.
        tryVerify(() => fantasma.opacity > 0.5, 3000);
        tryVerify(() => host.instances.length === 0, 3000);
    }

    function test_other_island_closes_the_open_one() {
        Panels.toggle("dash", "DP-1");
        const a = panel();
        Panels.toggle("ctl", "DP-1");
        compare(host.instances.length, 2);
        verify(!a.on);
        verify(host.instances[1].on);
        tryVerify(() => host.instances.length === 1, 3000);
        compare(host.instances[0].name, "ctl");
        verify(!reloj.morphed);
    }

    function test_transient_closes_itself_and_pauses_on_hover() {
        Panels.flash("osd");
        const p = panel();
        compare(p.name, "osd");
        verify(p.isTransient);
        tryCompare(p, "width", 20 * Config.em, 3000);
        tryCompare(p, "height", 200 + 2.2 * Config.em, 3000);
        mouseMove(p, p.width / 2, p.height / 2);
        wait(2000);
        compare(host.instances.length, 1);
        verify(p.on);
        mouseMove(caso, 5, 790);
        // Al salir vuelve a contar desde cero.
        wait(1000);
        verify(p.on);
        tryVerify(() => host.instances.length === 0, 3000);
    }

    function test_flash_rearms_the_transient() {
        Panels.flash("osd");
        const p = panel();
        wait(1000);
        Panels.flash("osd");
        compare(panel(), p);
        wait(1000);
        verify(p.on);
        tryVerify(() => !p.on, 1000);
    }

    // Mientras se elige el área o se captura, los de paso no se ven: si no, el aviso de una
    // captura salía en la siguiente. Los de verdad no cambian.
    function test_transients_hide_while_capturing() {
        Panels.flash("osd");
        const p = panel();
        verify(p.visible);
        verify(reloj.morphed);
        Shot.selecting = true;
        verify(!p.visible);
        // La isla se ve entera mientras tanto.
        verify(!reloj.morphed);
        Shot.selecting = false;
        Shot.busy = true;
        verify(!p.visible);
        Shot.busy = false;
        verify(p.visible);
        verify(reloj.morphed);
        Panels.toggle("ctl", "DP-1");
        const c = host.instances.find(i => !i.isTransient);
        verify(c);
        Shot.busy = true;
        verify(c.visible);
        verify(estado.morphed);
        Shot.busy = false;
    }

    function test_flash_ignored_while_a_panel_is_open() {
        Panels.toggle("ctl", "DP-1");
        Panels.flash("osd");
        compare(panel().name, "ctl");
        verify(!panel().isTransient);
    }

    function test_other_screen_ignores() {
        Panels.toggle("ctl", "HDMI-A-1");
        compare(host.instances.length, 0);
        verify(!host.busy);
        verify(!estado.morphed);
    }

    function test_area_follows_the_open_panels() {
        compare(host.area.width, 0);
        Panels.toggle("ctl", "DP-1");
        verify(host.area.width > 0);
        tryCompare(host.area, "width", 27 * Config.em, 3000);
        compare(host.area.x, panel().x);
        compare(host.area.height, panel().height);
        Panels.close();
        tryVerify(() => host.instances.length === 0, 3000);
        compare(host.area.width, 0);
        compare(host.area.height, 0);
    }

    function test_escape_closes() {
        Panels.toggle("ctl", "DP-1");
        host.forceActiveFocus();
        keyClick(Qt.Key_Escape);
        compare(Panels.current, "");
        verify(!panel().on);
    }

    function test_content_gets_its_width_and_the_panel() {
        Panels.toggle("ctl", "DP-1");
        const c = panel().content;
        verify(c);
        compare(c.width, 27 * Config.em - 2.2 * Config.em);
        compare(c.panel.name, "ctl");
        verify(!c.panel.transient);
        c.panel.close();
        compare(Panels.current, "");
    }

    // El contenido pide otro ancho (el lanzador en Paquetes): el panel crece y vuelve.
    function test_content_can_ask_for_its_width() {
        Panels.toggle("run", "DP-1");
        const p = panel();
        tryCompare(p, "width", 34 * Config.em, 3000);
        p.content.ancho = 40;
        tryCompare(p, "width", 40 * Config.em, 3000);
        tryCompare(p.content, "width", 40 * Config.em - 2.2 * Config.em, 3000);
        p.content.ancho = 0;
        tryCompare(p, "width", 34 * Config.em, 3000);
    }

    function test_without_islands_opens_from_the_center() {
        barra.vacia = true;
        Panels.toggle("ctl", "DP-1");
        const p = panel();
        compare(p.x, 640);
        compare(p.width, 8);
        tryCompare(p, "width", 27 * Config.em, 3000);
        tryCompare(p, "x", 640 - 27 * Config.em, 3000);
    }

    function test_click_inside_the_panel_stays_in_it() {
        Motion.still = true;
        Panels.toggle("ctl", "DP-1");
        const p = panel();
        const boton = findChild(p.content, "boton");
        verify(boton);
        debajo.clics = 0;
        // El relleno del panel y la parte del contenido que no es un control.
        mouseClick(p, 5, 5);
        mouseClick(p, p.width / 2, p.height / 2);
        mouseClick(p, 5, 5, Qt.RightButton);
        mouseClick(p, p.width / 2, p.height / 2, Qt.MiddleButton);
        compare(debajo.clics, 0);
        // Lo de abajo (una isla, por ejemplo) no se entera del puntero encima del panel.
        mouseMove(p, p.width / 2, p.height / 2);
        verify(!debajo.containsMouse);
        compare(Panels.current, "ctl");
        verify(p.on);
        // Los controles del contenido reciben su clic.
        mouseClick(boton, 5, 5);
        compare(boton.clics, 1);
        compare(debajo.clics, 0);
        // Afuera del panel sí llega.
        mouseClick(caso, 5, 790);
        compare(debajo.clics, 1);
    }

    function test_opened_only_for_real_panels() {
        verify(!host.opened);
        // Los de paso no se quedan con el teclado.
        Panels.flash("osd");
        verify(host.busy);
        verify(!host.opened);
        Panels.toggle("ctl", "DP-1");
        verify(host.opened);
        Panels.close();
        verify(!host.opened);
        verify(host.busy);
    }

    // Cuando no queda ningún panel en pantalla, avisa: la barra ya soltó el teclado (los emojis
    // esperan eso para escribir).
    function test_settled_when_nothing_is_left() {
        const avisos = [];
        const anotar = s => avisos.push(s);
        Panels.settled.connect(anotar);
        Panels.toggle("ctl", "DP-1");
        Panels.close();
        compare(avisos, []);
        tryVerify(() => !host.busy, 3000);
        compare(avisos, ["DP-1"]);
        Panels.settled.disconnect(anotar);
    }

    // Al abrirse uno en otro monitor, el de este suelta el teclado.
    function test_another_screen_takes_over() {
        Panels.toggle("run", "DP-1");
        verify(host.opened);
        verify(host.typing);
        Panels.toggle("ctl", "HDMI-A-1");
        verify(!host.opened);
        verify(!host.typing);
    }

    function test_typing_only_for_run_and_clip() {
        verify(!host.typing);
        Panels.toggle("run", "DP-1");
        verify(host.typing);
        Panels.toggle("clip", "DP-1");
        verify(host.typing);
        Panels.toggle("ctl", "DP-1");
        verify(!host.typing);
        Panels.toggle("run", "DP-1");
        verify(host.typing);
        Panels.close();
        verify(!host.typing);
        // Mientras vuelve a la isla todavía está en pantalla, pero ya no pide el teclado.
        verify(host.busy);
        // En otro monitor no cuenta.
        Panels.toggle("clip", "HDMI-A-1");
        verify(!host.typing);
    }

    function test_still_jumps_to_the_end() {
        Motion.still = true;
        Panels.toggle("ctl", "DP-1");
        compare(panel().width, 27 * Config.em);
        Panels.close();
        tryVerify(() => host.instances.length === 0, 1000);
    }

    // Alt + Tab y la chuleta salen del reloj pero van al medio de la pantalla; con el notch, no
    // cuelgan del borde.
    function test_mid_panels_go_to_the_middle() {
        Motion.still = true;
        Panels.toggle("keys", "DP-1");
        const p = panel();
        verify(reloj.morphed);
        compare(p.width, 60 * Config.em);
        compare(p.x, (1280 - 60 * Config.em) / 2);
        compare(p.y, (800 - p.height) / 2);
        verify(!p.hang);
        Panels.close();
        tryVerify(() => host.instances.length === 0, 1000);
        Config.set("barra", "notch");
        Motion.still = true;
        Panels.toggle("alt", "DP-1");
        verify(!panel().hang);
        verify(!panel().fromNotch);
        compare(panel().y, (800 - panel().height) / 2);
        Panels.close();
        tryVerify(() => host.instances.length === 0, 1000);
        Config.set("barra", "islas");
    }

    // La sombra sigue para los paneles que se abren después.
    function test_shadow_survives_garbage_collection() {
        if (!host.shadow)
            skip("sin QtQuick.Effects");
        gc();
        wait(50);
        gc();
        verify(host.shadow);
    }
}
