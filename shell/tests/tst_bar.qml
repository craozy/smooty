import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../bar"
import "../bar/bar.js" as B
import "../core/shapes.js" as S

// Las piezas de la barra que no usan servicios de Quickshell.
TestCase {
    id: caso
    name: "Barra"
    when: windowShown
    width: 400
    height: 200
    // TestCase es invisible por defecto y así no recibe el mouse.
    visible: true

    TagShape {
        id: forma
        width: 28
        height: 28
    }

    Island {
        id: isla
        x: 100
        y: 50
        Rectangle {
            width: 50
            height: 10
        }
    }

    Island {
        id: quieta
        x: 100
        y: 120
        button: false
    }

    Tags {
        id: espacios
        y: 160
        output: "DP-1"
    }

    Title {
        id: titulo
    }

    Clock {
        id: reloj
    }

    Rec {
        id: grabando
        x: 250
        y: 100
    }

    Slide {
        id: desliza
    }

    SignalSpy {
        id: clics
        target: isla
        signalName: "activated"
    }

    function init() {
        Motion.still = true;
        mouseMove(caso, 1, 1);
    }

    function cleanup() {
        Motion.still = false;
    }

    // Cuando cambia la barra (el orden o un estilo), cada isla va de donde estaba a su lugar
    // nuevo, las nuevas crecen y la que cambió de estilo hace pop, como `bar(true, pop)`.
    function test_slide_moves_neighbours_and_pops_the_restyled_island() {
        Motion.still = false;
        desliza.start({ "#a": 0, "#b": 100 }, ["#a"]);
        verify(desliza.running);
        // Al empezar, todo donde estaba.
        compare(desliza.x("#b", 200), 100);
        compare(desliza.scale("#a"), .72);
        compare(desliza.opacity("#a"), .35);
        // La nueva crece desde chica.
        compare(desliza.scale("#c"), .3);
        compare(desliza.opacity("#c"), 0);
        compare(desliza.scale("#b"), 1);
        // A mitad de camino, entre el lugar viejo y el nuevo.
        tryVerify(() => desliza.x("#b", 200) > 120 && desliza.x("#b", 200) < 190, 2000);
        verify(desliza.scale("#a") > .72);
        tryVerify(() => !desliza.running, 3000);
        compare(desliza.x("#b", 200), 200);
        compare(desliza.scale("#a"), 1);
        compare(desliza.opacity("#a"), 1);
        compare(desliza.scale("#c"), 1);
    }

    // Cambios seguidos: sale de donde está y termina en el último lugar.
    function test_slide_rapid_changes_end_on_the_last() {
        Motion.still = false;
        desliza.start({ "#b": 0 }, []);
        tryVerify(() => desliza.x("#b", 100) > 20, 2000);
        const medio = desliza.x("#b", 100);
        desliza.start({ "#b": medio }, ["#b"]);
        compare(desliza.x("#b", 300), medio);
        tryVerify(() => !desliza.running, 3000);
        compare(desliza.x("#b", 300), 300);
        compare(desliza.scale("#b"), 1);
    }

    function test_slide_still_jumps() {
        desliza.start({ "#a": 0 }, ["#a"]);
        verify(!desliza.running);
        compare(desliza.x("#a", 200), 200);
        compare(desliza.scale("#a"), 1);
        compare(desliza.scale("#c"), 1);
    }

    function test_tag_shape_draws_the_blend() {
        forma.a = S.SH[0];
        forma.b = S.SH[3];
        forma.t = 0.25;
        compare(forma.d, S.path(S.lerp(S.SH[0], S.SH[3], 0.25)));
        compare(forma.data[0].pathElements[0].path, forma.d);
        compare(forma.data[0].scale, Qt.size(0.28, 0.28));
    }

    function test_island_size_and_radius() {
        compare(isla.height, Config.c.alto / 16 * Config.em);
        compare(isla.implicitWidth, 2 * 0.85 * Config.em + 50);
        const fondo = findChild(isla, "fondo");
        compare(fondo.radius, isla.height / 2 * Math.min(1, Config.c.redondez / 100));
        compare(fondo.color, Theme.glass);
        // Google Sans Flex no está instalada acá.
        compare(isla.family, "Nunito");
        compare(isla.font(500).family, "Nunito");
        compare(isla.font(500).pixelSize, Math.round(0.94 * Config.em));
    }

    function test_island_hides_its_background_when_morphed() {
        const fondo = findChild(isla, "fondo");
        verify(fondo);
        // La cara es lo que copia el fantasma del panel: el contenido, sin el fondo.
        compare(isla.face.parent, isla);
        verify(isla.face !== fondo);
        compare(fondo.opacity, 1);
        Config.set("abrir", "transforma");
        isla.morphed = true;
        compare(fondo.opacity, 0);
        Config.set("abrir", "desprende");
        compare(fondo.opacity, 1);
        isla.morphed = false;
        Config.set("abrir", "transforma");
        compare(fondo.opacity, 1);
    }

    function test_rec_shows_elapsed_and_stops() {
        Ctl.rec = Date.now() - 65000;
        verify(grabando.shown);
        const tiempo = findChild(grabando, "tiempo");
        compare(tiempo.text, "1:05");
        compare(tiempo.color, Qt.color("#2b0805"));
        compare(findChild(grabando, "fondo").color, Theme.err);
        // Corre mientras se ve.
        tryCompare(tiempo, "text", "1:06", 2000);
        mouseClick(grabando, grabando.width / 2, grabando.height / 2);
        compare(Ctl.rec, 0);
        verify(!grabando.shown);
    }

    function test_rec_timer_stops_without_recording() {
        const segundero = findChild(grabando, "segundero");
        verify(segundero);
        Ctl.rec = 0;
        verify(!segundero.running);
        Ctl.rec = Date.now();
        verify(segundero.running);
        Ctl.rec = 0;
        verify(!segundero.running);
        // Tampoco corre si se graba pero la isla no se ve.
        Ctl.rec = Date.now();
        grabando.visible = false;
        verify(!segundero.running);
        grabando.visible = true;
        Ctl.rec = 0;
    }

    function test_island_grows_on_hover_and_shrinks_on_press() {
        mouseMove(isla, 10, 10);
        compare(isla.scale, 1.04);
        mousePress(isla, 10, 10);
        compare(isla.scale, 0.95);
        mouseRelease(isla, 10, 10);
        compare(clics.count, 1);
        compare(isla.scale, 1.04);
        mouseMove(caso, 1, 1);
        compare(isla.scale, 1);
    }

    function test_island_animates_with_the_fast_curve() {
        Motion.still = false;
        mouseMove(isla, 10, 10);
        verify(isla.scale < 1.04);
        tryVerify(() => isla.scale > 1 && isla.scale < 1.04);
        tryCompare(isla, "scale", 1.04, 2000);
    }

    function test_island_that_is_not_a_button_stays_still() {
        mouseMove(quieta, 5, 5);
        mouseClick(quieta, 5, 5);
        compare(quieta.scale, 1);
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function salida(active, occupied) {
        const ws = [1, 2, 3].map(i => ({ id: "w" + i, index: i, name: String(i), active: i === active, occupied: occupied.indexOf(i) >= 0 }));
        evento({ ev: "workspaces", outputs: [{ output: "HDMI-A-1", focused: false, workspaces: [] }, { output: "DP-1", focused: true, workspaces: ws }] });
    }

    function test_tags_follow_the_active_workspace() {
        evento({ ev: "compositor", name: "niri" });
        salida(2, [1]);
        verify(espacios.shown);
        compare(espacios.full, 2 * 0.55 * Config.em + 3 * 1.75 * Config.em);
        compare(espacios.cur, 1);
        compare(espacios.to, S.SH[1]);
        salida(3, [1]);
        compare(espacios.cur, 2);
        compare(espacios.from, S.SH[1]);
        compare(espacios.to, S.SH[2]);
        Motion.still = false;
        salida(1, [1]);
        compare(espacios.from, S.SH[2]);
        compare(espacios.to, S.SH[0]);
        compare(espacios.cur, 0);
    }

    function test_tags_click_focuses_the_workspace() {
        evento({ ev: "compositor", name: "niri" });
        salida(1, []);
        Stub.proceso.escrito = [];
        // Los Row ubican a los espacios al dibujar.
        waitForRendering(espacios);
        mouseClick(espacios, 0.55 * Config.em + 2.5 * 1.75 * Config.em, espacios.height / 2);
        compare(Stub.proceso.escrito.map(l => JSON.parse(l)), [{ cmd: "focus_workspace", id: "w3" }]);
    }

    function test_tags_hide_without_a_known_compositor() {
        salida(1, []);
        evento({ ev: "compositor", name: "unknown" });
        verify(!espacios.shown);
        evento({ ev: "compositor", name: "sway" });
        verify(espacios.shown);
        espacios.output = "eDP-1";
        verify(!espacios.shown);
        espacios.output = "DP-1";
    }

    function test_title_shows_the_window_or_an_empty_desk() {
        evento({ ev: "window", app_id: "", title: "" });
        compare(titulo.children[1].children[0].text, "Escritorio vacío");
        compare(titulo.min, 2 * titulo.pad);
        evento({ ev: "window", app_id: "foot", title: "x".repeat(300) });
        compare(titulo.full, 16 * Config.em);
        evento({ ev: "window", app_id: "foot", title: "ab" });
        verify(titulo.full < 16 * Config.em);
    }

    function test_clock_shows_the_configured_time() {
        const d = new Date();
        const ahora = B.clock(d, Config.c);
        // Salvo que justo cambie el minuto.
        compare(reloj.now.date, ahora.date);
        verify(reloj.now.time.length === 5);
        compare(reloj.parts["#cdate"], reloj.children[1].children[0].implicitWidth + reloj.gap);
        reloj.cut = ["#cdate"];
        verify(!reloj.children[1].children[0].visible);
        reloj.cut = [];
    }
}
