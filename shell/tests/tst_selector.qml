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

    // El selector adentro de algo que se desplaza, como en su panel.
    Component {
        id: enPanel

        Flickable {
            width: 920
            height: 360
            contentWidth: width
            contentHeight: adentro.implicitHeight
            clip: true

            Selector {
                id: adentro
                objectName: "selector"
                width: 920
            }
        }
    }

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

    // La pestaña Web: la misma búsqueda de Ajustes → Apariencia, con el mismo estado de Core.
    function abrirWeb() {
        evento({ ev: "display", outputs: [{ name: "DP-1", desc: "", modes: [], mode: { width: 3840, height: 2160, hz: 60 }, scale: 1, transform: 0, vrr: "no", x: 0, y: 0 }], pending: "" });
        Settings.webQuery = "";
        Settings.webRes = "";
        Settings.webDone = "";
        const s = abrir();
        keyClick(Qt.Key_Right);
        verify(pedidos("preview").length > 0);
        mouseClick(hijo(s, "opcion-web"));
        verify(s.web);
        return s;
    }

    function busqueda() {
        const b = pedidos("web_search");
        verify(b.length > 0);
        return b[b.length - 1];
    }

    function resultados(b, ids, more, error) {
        evento({ ev: "web_results", id: b.id, source: "wallhaven", page: b.page, more: !!more, error: error || "",
            items: ids.map(id => ({ source: "wallhaven", id: id, title: "", thumb: Qt.resolvedUrl("fixtures/cian.png").toString(), full: "https://w.wallhaven.cc/full/" + id + ".png", w: 3840, h: 2160, ext: "png" })) });
    }

    // `n` claves que empiezan con `pre`.
    function claves(pre, n) {
        const out = [];
        for (let i = 0; i < n; i++)
            out.push(pre + i);
        return out;
    }

    function esqueletos(s) {
        const grilla = hijo(s, "resultados");
        let n = 0;
        for (let i = 0; i < grilla.children.length; i++) {
            if (grilla.children[i].objectName === "esqueleto" && grilla.children[i].visible)
                n++;
        }
        return n;
    }

    // Desplaza los resultados de la Web hasta el final.
    function alFinal(s) {
        const lista = hijo(s, "lista-web");
        lista.contentY = Math.max(0, lista.contentHeight - lista.height);
        wait(30);
    }

    function test_web_tab_searches_inside_the_selector() {
        const s = abrirWeb();
        const w = hijo(s, "web");
        verify(w.visible);
        // Lo de la carpeta no se ve, y los colores vuelven a los de ahora.
        for (const n of ["colores", "cuadricula", "azar", "agregar", "nombre"])
            verify(!hijo(s, n).visible, n);
        verify(!hijo(s, "carrusel").visible);
        verify(!Core._mirando);
        compare(busqueda(), { cmd: "web_search", id: busqueda().id, query: "", sources: ["wallhaven"], min_w: 3840, min_h: 2160, page: 1 });
        resultados(busqueda(), ["s1", "s2"]);
        const tile = hijo(s, "resultado-wallhaven-s1");
        compare(String(hijo(tile, "imagen").source), Qt.resolvedUrl("fixtures/cian.png").toString());
        // Tocar uno lo baja y, al terminar, lo pone desde ahí, en el monitor del selector.
        mouseClick(tile);
        compare(pedidos("web_download").map(p => p.id), ["s1"]);
        verify(hijo(tile, "aro").visible);
        // Una imagen que existe: el carrusel la muestra al volver.
        const bajado = Qt.resolvedUrl("fixtures/wallhaven-k7.png").toString().replace("file://", "");
        evento({ ev: "web_download", source: "wallhaven", id: "s1", state: "listo", progress: 1, path: bajado, msg: "" });
        compare(Config.c.fondoPropio, bajado);
        compare(espia.count, 1);
        compare(espia.signalArguments[0][0], "DP-1");
        const p = tile.mapToItem(null, tile.width / 2, tile.height / 2);
        fuzzyCompare(espia.signalArguments[0][1], p.x, 1);
        // Volver a la carpeta: las miniaturas de la web dejan de cargarse.
        mouseClick(hijo(s, "opcion-todos"));
        verify(!s.web);
        verify(!w.visible);
        verify(hijo(s, "carrusel").visible);
        compare(String(hijo(tile, "imagen").source), "");
    }

    function test_web_tab_keyboard() {
        const s = abrirWeb();
        const w = hijo(s, "web");
        resultados(busqueda(), ["k1", "k2", "k3", "k4", "k5", "k6", "k7"]);
        const sel = s.sel;
        compare(w.cursor, -1);
        keyClick(Qt.Key_Right);
        compare(w.cursor, 0);
        keyClick(Qt.Key_Right);
        compare(w.cursor, 1);
        verify(hijo(s, "resultado-wallhaven-k2").focused);
        keyClick(Qt.Key_Down);
        compare(w.cursor, Math.min(6, 1 + w.columns));
        keyClick(Qt.Key_Up);
        compare(w.cursor, 1);
        keyClick(Qt.Key_Left);
        keyClick(Qt.Key_Left);
        compare(w.cursor, 0);
        // Las flechas no mueven lo de la carpeta.
        compare(s.sel, sel);
        keyClick(Qt.Key_Return);
        compare(pedidos("web_download").map(p => p.id), ["k1"]);
        compare(cierres, 0);
        verify(w.columns >= 3);
    }

    // Cerrar el selector mientras baja: se pone igual, desde el centro del monitor.
    function test_web_tab_closed_while_downloading() {
        const s = abrirWeb();
        resultados(busqueda(), ["c9"]);
        mouseClick(hijo(s, "resultado-wallhaven-c9"));
        s.destroy();
        wait(30);
        evento({ ev: "web_download", source: "wallhaven", id: "c9", state: "listo", progress: 1, path: "/f/wallhaven-c9.png", msg: "" });
        compare(Config.c.fondoPropio, "/f/wallhaven-c9.png");
        compare([espia.signalArguments[0][0], espia.signalArguments[0][1], espia.signalArguments[0][2]], ["DP-1", 960, 540]);
    }

    // Con el foco en el campo de búsqueda: Abajo marca un resultado y se lleva el foco, y Enter
    // lo toca (no vuelve a buscar).
    function test_web_keyboard_from_the_search_field() {
        const s = abrirWeb();
        const w = hijo(s, "web");
        resultados(busqueda(), ["f1", "f2", "f3", "f4", "f5", "f6", "f7"]);
        const campo = hijo(s, "buscar-fondos");
        campo.forceActiveFocus();
        verify(campo.activeFocus);
        const antes = pedidos("web_search").length;
        keyClick(Qt.Key_Down);
        compare(w.cursor, 0);
        verify(!campo.activeFocus);
        verify(s.activeFocus);
        keyClick(Qt.Key_Return);
        compare(pedidos("web_download").map(p => p.id), ["f1"]);
        compare(pedidos("web_search").length, antes);
        // Enter en el campo, sin cambiar lo escrito y con uno marcado, también lo toca.
        keyClick(Qt.Key_Right);
        campo.forceActiveFocus();
        keyClick(Qt.Key_Return);
        compare(pedidos("web_download").map(p => p.id), ["f1", "f2"]);
        compare(pedidos("web_search").length, antes);
        compare(w.cursor, 1);
    }

    // Volver a "Todos" con el foco en el campo: las flechas y Enter son del carrusel otra vez.
    function test_leaving_web_takes_back_the_keyboard() {
        const s = abrirWeb();
        resultados(busqueda(), ["t1"]);
        const campo = hijo(s, "buscar-fondos");
        campo.forceActiveFocus();
        keyClick(Qt.Key_L);
        mouseClick(hijo(s, "opcion-todos"));
        verify(!campo.activeFocus);
        verify(s.activeFocus);
        const sel = s.sel, antes = pedidos("web_search").length;
        keyClick(Qt.Key_Right);
        verify(s.sel !== sel);
        keyClick(Qt.Key_Return);
        compare(cierres, 1);
        compare(pedidos("web_search").length, antes);
    }

    // El marcado con el teclado queda a la vista: el panel se desplaza hasta él.
    function test_marked_result_stays_visible() {
        evento({ ev: "display", outputs: [{ name: "DP-1", desc: "", modes: [], mode: { width: 3840, height: 2160, hz: 60 }, scale: 1, transform: 0, vrr: "no", x: 0, y: 0 }], pending: "" });
        Settings.webQuery = "";
        Settings.webRes = "";
        Settings.webDone = "";
        const f = createTemporaryObject(enPanel, caso);
        const s = hijo(f, "selector");
        s.panel = { close: () => caso.cierres++ };
        wait(30);
        mouseClick(hijo(s, "opcion-web"));
        const ids = [];
        for (let i = 0; i < 30; i++)
            ids.push("v" + i);
        resultados(busqueda(), ids);
        s.forceActiveFocus();
        const w = hijo(s, "web"), lista = hijo(s, "lista-web");
        // A la vista en los resultados, que se desplazan adentro, y en el panel.
        const dentro = (t, d) => {
            const y = t.mapToItem(d.contentItem, 0, 0).y;
            return y >= d.contentY && y + t.height <= d.contentY + d.height;
        };
        const visible = () => {
            const t = hijo(s, "resultado-wallhaven-" + ids[w.cursor]);
            return dentro(t, lista) && dentro(t, f);
        };
        for (let i = 0; i < 6; i++)
            keyClick(Qt.Key_Down);
        verify(w.cursor > 20);
        verify(lista.contentY > 0);
        verify(visible());
        for (let i = 0; i < 6; i++)
            keyClick(Qt.Key_Up);
        compare(w.cursor, w.cursor % w.columns);
        verify(visible());
    }

    // En el selector, los resultados tienen un alto fijo y se desplazan adentro: el panel no
    // crece cuando llegan, ni con la página siguiente, ni si esa falla.
    function test_web_keeps_its_height() {
        const s = abrirWeb();
        wait(30);
        const alto = s.height, lista = hijo(s, "lista-web");
        compare(esqueletos(s), 12);
        resultados(busqueda(), claves("a", 30), true);
        wait(30);
        compare(s.height, alto);
        verify(lista.contentHeight > lista.height);
        alFinal(s);
        compare(busqueda().page, 2);
        compare(s.height, alto);
        resultados(busqueda(), claves("b", 30), true);
        wait(30);
        compare(s.height, alto);
        alFinal(s);
        compare(busqueda().page, 3);
        resultados(busqueda(), [], false, "Sin conexión.");
        wait(30);
        compare(s.height, alto);
    }

    // Scroll infinito: cerca del final pide la página siguiente, una sola vez, con esqueletos al
    // final mientras llega. Las miniaturas de antes siguen siendo las mismas.
    function test_web_scroll_near_the_end_loads_more() {
        const s = abrirWeb();
        const b = busqueda();
        resultados(b, claves("a", 30), true);
        wait(30);
        compare(pedidos("web_search").length, 1);
        compare(findChild(s, "cargar-mas"), null);
        compare(esqueletos(s), 0);
        const primera = hijo(s, "resultado-wallhaven-a0");
        alFinal(s);
        compare(pedidos("web_search").length, 2);
        const p2 = busqueda();
        compare(p2, { cmd: "web_search", id: p2.id, query: "", sources: ["wallhaven"], min_w: 3840, min_h: 2160, page: 2 });
        verify(esqueletos(s) > 0);
        // Mientras llega, desplazarse no pide de nuevo.
        const lista = hijo(s, "lista-web");
        lista.contentY -= 20;
        wait(30);
        alFinal(s);
        compare(pedidos("web_search").length, 2);
        resultados(p2, claves("b", 30), false);
        wait(30);
        compare(esqueletos(s), 0);
        verify(hijo(s, "resultado-wallhaven-a0") === primera);
        verify(hijo(s, "resultado-wallhaven-b29"));
        // Sin más, no pide.
        alFinal(s);
        compare(pedidos("web_search").length, 2);
    }

    // Si la página siguiente falla, al final queda "Reintentar", que pide esa página.
    function test_web_next_page_failure_can_be_retried() {
        const s = abrirWeb();
        resultados(busqueda(), claves("a", 30), true);
        wait(30);
        alFinal(s);
        const p2 = busqueda();
        compare(p2.page, 2);
        resultados(p2, [], false, "Sin conexión.");
        wait(30);
        // El aviso de arriba es para la primera página: lo de antes sigue a la vista.
        verify(!hijo(s, "error-wallhaven").visible);
        verify(hijo(s, "fallo-mas").visible);
        verify(hijo(s, "resultado-wallhaven-a29"));
        // No reintenta solo.
        alFinal(s);
        compare(pedidos("web_search").length, 2);
        mouseClick(hijo(s, "reintentar-mas"));
        compare(pedidos("web_search").length, 3);
        compare(busqueda().page, 2);
        verify(!hijo(s, "fallo-mas").visible);
        resultados(busqueda(), claves("b", 5), false);
        wait(30);
        verify(hijo(s, "resultado-wallhaven-b4"));
        verify(!hijo(s, "fallo-mas").visible);
    }

    // Con uno marcado, desplazarse hasta el final y que llegue la página siguiente no vuelve a
    // llevar la vista al marcado.
    function test_web_next_page_keeps_the_scroll() {
        const s = abrirWeb();
        resultados(busqueda(), claves("a", 30), true);
        wait(30);
        s.forceActiveFocus();
        keyClick(Qt.Key_Right);
        wait(30);
        compare(hijo(s, "web").cursor, 0);
        const lista = hijo(s, "lista-web");
        const y = lista.contentHeight - lista.height;
        verify(y > 0);
        lista.contentY = y;
        wait(30);
        compare(busqueda().page, 2);
        fuzzyCompare(lista.contentY, y, 1);
        resultados(busqueda(), claves("b", 30), true);
        wait(30);
        fuzzyCompare(lista.contentY, y, 1);
    }

    // Si no se puede bajar, lo dice el resultado mismo: el aviso no va adentro de la lista y el
    // panel no crece. Tocarlo de nuevo lo vuelve a pedir.
    function test_web_download_error_on_the_tile() {
        const s = abrirWeb();
        resultados(busqueda(), claves("e", 3));
        wait(30);
        const alto = s.height, tile = hijo(s, "resultado-wallhaven-e1");
        verify(!hijo(tile, "fallo-bajada").visible);
        mouseClick(tile);
        evento({ ev: "web_download", source: "wallhaven", id: "e1", state: "error", progress: 0, path: "", msg: "se cortó la bajada" });
        wait(30);
        verify(hijo(tile, "fallo-bajada").visible);
        compare(hijo(tile, "fallo-bajada-texto").text, "se cortó la bajada");
        verify(!hijo(s, "error-bajada").visible);
        compare(s.height, alto);
        mouseClick(tile);
        compare(pedidos("web_download").map(p => p.id), ["e1", "e1"]);
        verify(!hijo(tile, "fallo-bajada").visible);
    }

    // Con el teclado: marcar uno cerca del final también pide más, y el marcado queda a la vista.
    function test_web_keyboard_near_the_end_loads_more() {
        const s = abrirWeb();
        resultados(busqueda(), claves("a", 30), true);
        s.forceActiveFocus();
        const w = hijo(s, "web"), lista = hijo(s, "lista-web");
        for (let i = 0; i < 12 && pedidos("web_search").length === 1; i++) {
            keyClick(Qt.Key_Down);
            wait(10);
        }
        compare(pedidos("web_search").length, 2);
        compare(busqueda().page, 2);
        verify(w.cursor < 30);
        const t = hijo(s, "resultado-wallhaven-a" + w.cursor);
        const y = t.mapToItem(lista.contentItem, 0, 0).y;
        verify(y >= lista.contentY && y + t.height <= lista.contentY + lista.height);
        // Seguir bajando mientras llega no pide de nuevo.
        keyClick(Qt.Key_Down);
        keyClick(Qt.Key_Down);
        wait(30);
        compare(pedidos("web_search").length, 2);
    }

    // "Usar" en el selector es elegir, aunque sea el fondo de ahora o solo su color: una bajada
    // de la web que estaba esperando ya no se pone.
    function test_use_drops_a_pending_web_pick() {
        const s = abrirWeb();
        resultados(busqueda(), ["p1"]);
        mouseClick(hijo(s, "resultado-wallhaven-p1"));
        mouseClick(hijo(s, "opcion-todos"));
        // El de ahora, con otro color.
        while (s.sel !== s.actual)
            keyClick(Qt.Key_Left);
        s.seed = 1;
        s.use();
        compare(espia.count, 0);
        evento({ ev: "web_download", source: "wallhaven", id: "p1", state: "listo", progress: 1, path: "/f/wallhaven-p1.png", msg: "" });
        compare(Config.c.fondoPropio, "");
    }
}
