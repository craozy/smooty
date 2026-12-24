import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../wallpapers"

// El selector de fondos: recorrer, ver los colores, poner uno, filtrar y agregar.
TestCase {
    id: caso
    name: "Selector"
    when: windowShown
    width: 1000
    height: 800
    visible: true

    readonly property string incluidos: Core.fondosDir
    // Dos imágenes que existen: así cargan sin avisos.
    readonly property var archivos: [Qt.resolvedUrl("../assets/fondos/salar.jpg").toString().replace("file://", "").replace("/fondos/", "/fondos/../fondos/"), Qt.resolvedUrl("../assets/fondos/noche.jpg").toString().replace("file://", "").replace("/fondos/", "/fondos/../fondos/")]
    property int cierres: 0

    Component {
        id: selector

        Selector {
            width: 920
        }
    }

    SignalSpy {
        id: espia
        target: Ctl
        signalName: "wallFrom"
    }

    function initTestCase() {
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        Quickshell.screens = [{ name: "DP-1", width: 1920, height: 1080 }];
    }

    function init() {
        Config.setAll({ fondo: 0, fondoPropio: "", semilla: 0, fuente: "wallpaper", motor: "smooty", lugar: "arriba", carpeta: "" });
        Motion.still = true;
        evento({ ev: "caps", os: "", matugen: true, rnnoise: true, nvim: true, zen: "", others: [], chooser: "zenity" });
        evento({ ev: "wallpapers", dir: "/home/prueba/Pictures/Wallpapers", files: archivos });
        evento({ ev: "palette", seeds: [[300, .14], [20, .2]], colors: Core.colors, dark: Core.dark });
        Core.imageSeeds = {};
        Core._estado = Object.assign({}, Core._estado, { imageSeeds: {} });
        for (const [n, h] of [["cordillera", 300], ["salar", 10], ["quebrada", 60], ["noche", 270]])
            evento({ ev: "image_seeds", path: incluidos + n + ".jpg", seeds: [[h, .1], [h + 40, .1]] });
        cierres = 0;
        Panels.close();
        Panels.toggle("fondos", "DP-1");
        Stub.proceso.escrito = [];
        Quickshell.ejecutado = [];
        espia.clear();
    }

    function cleanup() {
        Panels.close();
        Core.endPreview();
        Motion.still = false;
    }

    function evento(ev) {
        Stub.proceso.stdout.read(JSON.stringify(ev));
    }

    function pedidos(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function abrir() {
        const s = createTemporaryObject(selector, caso);
        verify(s);
        s.panel = { close: () => {
            caso.cierres++;
            Panels.close();
        } };
        wait(30);
        return s;
    }

    function hijo(padre, nombre) {
        const it = findChild(padre, nombre);
        verify(it, nombre);
        return it;
    }

    // Contesta la última vista previa con un color fácil de reconocer.
    function contestar(color) {
        const p = pedidos("preview").pop();
        verify(p);
        evento({ ev: "preview", path: p.path, seed: p.seed, seeds: [[10, .1], [50, .1]], colors: Object.assign({}, Core.colors, { pri: color }), dark: Core.dark });
    }

    function test_opens_on_the_current_one() {
        Config.setAll({ fondo: 2, semilla: 1 });
        const s = abrir();
        compare(s.sel, incluidos + "quebrada.jpg");
        compare(s.seed, 1);
        compare(s.shown.length, 6);
        verify(s.inUse);
        compare(hijo(s, "nombre").text, "Quebrada");
        compare(hijo(s, "procedencia").text, "Incluido en Smooty");
        compare(hijo(s, "usar").text, "En uso");
        compare(pedidos("preview").length, 0);
        compare(pedidos("watch"), [{ cmd: "watch", source: "wallpapers" }]);
        // Solo se piden los colores que faltan.
        compare(pedidos("image_seeds")[0].paths, archivos);
    }

    function test_arrows_preview_and_enter_applies() {
        const s = abrir();
        const antes = String(Core.look.colors.pri);
        keyClick(Qt.Key_Right);
        compare(s.sel, incluidos + "salar.jpg");
        compare(pedidos("preview").length, 1);
        compare(pedidos("preview")[0].path, incluidos + "salar.jpg");
        contestar("#123456");
        compare(String(Core.look.colors.pri), "#123456");
        // Recorrer no cambia nada.
        compare(Config.c.fondo, 0);
        compare(pedidos("palette").length, 0);
        keyClick(Qt.Key_Return);
        compare(Config.c.fondo, 1);
        compare(Config.c.semilla, 0);
        compare(cierres, 1);
        compare(espia.count, 1);
        compare(espia.signalArguments[0][0], "DP-1");
        compare(espia.signalArguments[0][1], 960);
        compare(espia.signalArguments[0][2], 0);
        compare(pedidos("palette").length, 1);
        // No pasa por los colores de antes mientras llega la paleta.
        compare(String(Core.look.colors.pri), "#123456");
        evento({ ev: "palette", seeds: [[10, .1]], colors: Object.assign({}, Core.colors, { pri: "#123457" }), dark: Core.dark });
        compare(String(Core.look.colors.pri), "#123457");
        verify(String(Core.look.colors.pri) !== antes);
        evento({ ev: "palette", seeds: [[10, .1]], colors: Object.assign({}, Core.colors, { pri: antes }), dark: Core.dark });
    }

    function test_closing_restores_everything() {
        const s = abrir();
        const antes = String(Core.look.colors.pri);
        keyClick(Qt.Key_Right);
        contestar("#123456");
        compare(String(Core.look.colors.pri), "#123456");
        Panels.close();
        compare(String(Core.look.colors.pri), antes);
        compare(Config.c.fondo, 0);
        compare(espia.count, 0);
        // Ya cerrándose, no vuelve a mostrar nada.
        s.move(1);
        compare(String(Core.look.colors.pri), antes);
    }

    function test_destroying_restores_and_unwatches() {
        const s = selector.createObject(caso);
        const antes = String(Core.look.colors.pri);
        s.move(1);
        contestar("#123456");
        s.destroy();
        tryVerify(() => String(Core.look.colors.pri) === antes);
        compare(pedidos("unwatch"), [{ cmd: "unwatch", source: "wallpapers" }]);
    }

    function test_back_to_the_current_one_ends_preview() {
        abrir();
        const antes = String(Core.look.colors.pri);
        keyClick(Qt.Key_Right);
        contestar("#123456");
        keyClick(Qt.Key_Left);
        compare(String(Core.look.colors.pri), antes);
    }

    function test_click_selects_and_again_applies() {
        const s = abrir();
        mouseClick(hijo(s, "fondo-4"));
        compare(s.sel, archivos[0]);
        compare(Config.c.fondoPropio, "");
        wait(30);
        mouseClick(hijo(s, "fondo-4"));
        compare(Config.c.fondoPropio, archivos[0]);
        compare(cierres, 1);
    }

    function test_wheel_moves_one_at_a_time() {
        const s = abrir();
        const t = hijo(s, "carrusel");
        mouseWheel(t, 200, 100, 0, -120);
        mouseWheel(t, 200, 100, 0, -120);
        compare(s.sel, incluidos + "salar.jpg");
        wait(120);
        mouseWheel(t, 200, 100, 0, -120);
        compare(s.sel, incluidos + "quebrada.jpg");
        wait(120);
        mouseWheel(t, 200, 100, 0, 120);
        compare(s.sel, incluidos + "salar.jpg");
    }

    function test_swatches_change_the_seed() {
        const s = abrir();
        keyClick(Qt.Key_Right);
        mouseClick(hijo(hijo(s, "muestras"), "color-1"));
        compare(pedidos("preview").pop().seed, 1);
        verify(!s.inUse);
        keyClick(Qt.Key_Enter);
        compare(Config.c.semilla, 1);
        compare(Config.c.fondo, 1);
    }

    // Otro color del mismo fondo: el fondo no se vuelve a dibujar.
    function test_only_the_seed_of_the_current_one() {
        const s = abrir();
        mouseClick(hijo(hijo(s, "muestras"), "color-1"));
        verify(!s.inUse);
        mouseClick(hijo(s, "usar"));
        compare(Config.c.semilla, 1);
        compare(espia.count, 0);
    }

    function test_filters() {
        const s = abrir();
        // Violetas, rojos, dorados y azules: los de los cuatro incluidos.
        compare(s.hues, [0, 1, 4, 5]);
        mouseClick(hijo(s, "tono-4"));
        compare(s.shown.map(e => e.path), [incluidos + "noche.jpg"]);
        compare(s.sel, incluidos + "noche.jpg");
        mouseClick(hijo(s, "opcion-mios"));
        compare(s.shown.length, 0);
        verify(hijo(s, "vacio").visible);
        compare(hijo(s, "vacio").text, "Ningún fondo con ese color.");
        keyClick(Qt.Key_Return);
        compare(cierres, 0);
        mouseClick(hijo(s, "tono-4"));
        compare(s.shown.map(e => e.path), archivos);
        compare(s.sel, archivos[0]);
    }

    function test_grid_moves_by_rows() {
        const s = abrir();
        mouseClick(hijo(s, "cuadricula"));
        const m = hijo(s, "mosaico");
        verify(m.columns > 1 && m.columns < 6);
        keyClick(Qt.Key_Down);
        compare(s.sel, s.shown[m.columns].path);
        keyClick(Qt.Key_Up);
        compare(s.sel, s.shown[0].path);
        keyClick(Qt.Key_End);
        compare(s.sel, s.shown[5].path);
    }

    function test_random_is_another_one() {
        const s = abrir();
        for (let i = 0; i < 8; i++) {
            const antes = s.sel;
            mouseClick(hijo(s, "azar"));
            verify(s.sel !== antes);
        }
    }

    function test_fixed_theme_has_no_preview() {
        Config.set("fuente", "tema");
        Stub.proceso.escrito = [];
        const s = abrir();
        keyClick(Qt.Key_Right);
        compare(pedidos("preview").length, 0);
        compare(hijo(s, "procedencia").text, "Incluido en Smooty. Los colores salen del tema fijo");
        verify(!hijo(s, "muestras").visible);
        keyClick(Qt.Key_Return);
        compare(Config.c.fondo, 1);
        // Los colores no cambian: no hay ninguna paleta que esperar.
        verify(!Core._esperando);
    }

    function test_matugen_hides_swatches() {
        Config.set("motor", "matugen");
        const s = abrir();
        verify(!hijo(s, "muestras").visible);
        keyClick(Qt.Key_Right);
        compare(pedidos("preview").pop().engine, "matugen");
    }

    function test_broken_image_cannot_be_used() {
        const s = abrir();
        s.choose(archivos[1]);
        compare(pedidos("preview").length, 1);
        contestar("#123456");
        evento({ ev: "image_seeds", path: archivos[1], seeds: [] });
        compare(hijo(s, "procedencia").text, "No pude abrir la imagen");
        verify(String(Core.look.colors.pri) !== "#123456");
        keyClick(Qt.Key_Return);
        compare(cierres, 0);
        compare(Config.c.fondoPropio, "");
    }

    // Una imagen puesta desde otra carpeta también está en la lista.
    function test_current_from_another_folder() {
        const otra = incluidos + "../fondos/quebrada.jpg";
        Config.set("fondoPropio", otra);
        const s = abrir();
        compare(s.shown.length, 7);
        compare(s.sel, otra);
        verify(s.inUse);
    }

    function test_add_closes_and_comes_back_on_the_new_one() {
        const s = abrir();
        keyClick(Qt.Key_Right);
        mouseClick(hijo(s, "agregar"));
        compare(Panels.current, "");
        compare(Config.c.fondo, 0);
        const elegir = Stub.procesos.filter(p => Array.isArray(p.command) && p.command[0] === "zenity").pop();
        verify(elegir && elegir.running);
        elegir.stdout.text = "/descargas/nueva.jpg\n";
        elegir.running = false;
        elegir.exited(0, 0);
        const copia = Stub.procesos.filter(p => Array.isArray(p.command) && p.command[3] === "copiar-fondo").pop();
        verify(copia);
        compare(copia.command[5], "/descargas/nueva.jpg");
        copia.stdout.text = archivos[1];
        copia.running = false;
        copia.exited(0, 0);
        compare(Panels.current, "fondos");
        const otro = abrir();
        compare(otro.sel, archivos[1]);
        compare(Wallpapers.added, "");
        compare(Config.c.fondoPropio, "");
    }

    function test_bar_at_the_bottom_grows_from_below() {
        Config.set("lugar", "abajo");
        Motion.still = true;
        abrir();
        keyClick(Qt.Key_Right);
        keyClick(Qt.Key_Return);
        compare(espia.signalArguments[0][2], 1080);
    }
}
