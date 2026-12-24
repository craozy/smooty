import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"

// Ajustes → Apariencia → Fondo: las pestañas Mis fondos y Web, y los fondos de la web.
TestCase {
    id: caso
    name: "FondosWeb"
    when: windowShown
    width: 900
    height: 2600
    visible: true

    readonly property string bajado: String(Qt.resolvedUrl("fixtures/wallhaven-k7.png")).replace("file://", "")
    readonly property string cian: String(Qt.resolvedUrl("fixtures/cian.png"))
    readonly property string magenta: String(Qt.resolvedUrl("fixtures/magenta.png"))
    readonly property var archivos: [Core.fondosDir + "salar.jpg"]

    Component {
        id: seccion

        Loader {
            width: 800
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
    }

    function init() {
        for (const k of ["fondo", "fondoPropio", "semilla", "fuente", "carpeta", "calma"])
            Config.set(k, ({ fondo: 0, fondoPropio: "", semilla: 0, fuente: "wallpaper", carpeta: "", calma: "no" })[k]);
        Motion.still = true;
        evento({ ev: "compositor", name: "hyprland" });
        evento({ ev: "caps", os: "CachyOS", matugen: true, rnnoise: true, nvim: true, zen: "", others: [], chooser: "" });
        evento({ ev: "wallpapers", dir: "/home/prueba/Pictures/Wallpapers", files: archivos });
        monitor(3840, 2160);
        Settings.screen = "DP-1";
        Settings.jump = "";
        Stub.proceso.escrito = [];
        espia.clear();
    }

    function cleanup() {
        Settings.jump = "";
        Motion.still = false;
    }

    function evento(ev) {
        Stub.proceso.stdout.read(JSON.stringify(ev));
    }

    function monitor(w, h) {
        evento({ ev: "display", outputs: [{ name: "DP-1", desc: "", modes: [], mode: { width: w, height: h, hz: 60 }, scale: 1, transform: 0, vrr: "no", x: 0, y: 0 }], pending: "" });
    }

    function pedidos() {
        return Stub.proceso.escrito.map(l => JSON.parse(l));
    }

    function busquedas() {
        return pedidos().filter(p => p.cmd === "web_search");
    }

    function ultima() {
        const b = busquedas();
        verify(b.length > 0, "sin búsquedas");
        return b[b.length - 1];
    }

    function item(source, id, thumb, w, h) {
        return { source: source, id: id, title: source === "wallhaven" ? "" : "Fondo " + id, thumb: thumb || caso.cian, full: "https://wallhaven.cc/" + id + ".png", w: w || 3840, h: h || 2160, ext: "png" };
    }

    // Respuesta de una fuente a la búsqueda `b` (un pedido `web_search`).
    function resultados(b, source, items, more, error) {
        evento({ ev: "web_results", id: b.id, source: source, page: b.page, items: items, more: !!more, error: error || "" });
    }

    function abrir() {
        const carga = createTemporaryObject(seccion, caso);
        carga.setSource(Qt.resolvedUrl("../settings/sections/Apariencia.qml"));
        verify(carga.item);
        wait(30);
        return carga.item;
    }

    function hijo(padre, nombre) {
        const it = findChild(padre, nombre);
        verify(it, nombre);
        return it;
    }

    function web(s) {
        mouseClick(hijo(s, "pestana-web"));
        wait(30);
        return hijo(s, "web");
    }

    function tiles(s) {
        const grilla = hijo(s, "resultados");
        const out = [];
        for (let i = 0; i < grilla.children.length; i++) {
            const c = grilla.children[i];
            if (c.objectName.indexOf("resultado-") === 0 && c.visible)
                out.push(c);
        }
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

    function test_tabs_switch_and_search_on_first_show() {
        const s = abrir();
        compare(s.pestana, "mis");
        verify(hijo(s, "miniaturas").visible);
        verify(!hijo(s, "web").visible);
        compare(busquedas().length, 0);
        const w = web(s);
        compare(s.pestana, "web");
        verify(w.visible);
        verify(!hijo(s, "miniaturas").visible);
        const b = busquedas();
        compare(b.length, 1);
        compare(b[0], { cmd: "web_search", id: b[0].id, query: "", sources: ["wallhaven", "wallhalla"], min_w: 3840, min_h: 2160, page: 1 });
        mouseClick(hijo(s, "pestana-mis"));
        compare(s.pestana, "mis");
        verify(hijo(s, "miniaturas").visible);
        // Volver a la Web no busca de nuevo.
        web(s);
        compare(busquedas().length, 1);
    }

    function test_search_waits_and_enter_is_immediate() {
        const s = abrir();
        web(s);
        const primera = ultima();
        Stub.proceso.escrito = [];
        const campo = hijo(s, "buscar-fondos");
        campo.text = "montañas";
        wait(200);
        compare(busquedas().length, 0);
        tryVerify(() => busquedas().length === 1, 1000);
        const b = ultima();
        verify(b.id > primera.id);
        compare(b.query, "montañas");
        // Con Enter, enseguida, y la espera se cancela.
        campo.text = "mar de noche";
        campo.forceActiveFocus();
        keyClick(Qt.Key_Return);
        compare(busquedas().length, 2);
        compare(ultima().query, "mar de noche");
        verify(ultima().id > b.id);
        wait(450);
        compare(busquedas().length, 2);
    }

    function test_resolution_from_the_monitor() {
        monitor(2560, 1440);
        const s = abrir();
        const w = web(s);
        compare(w.res, "1440p");
        compare(hijo(s, "fila-resolucion").desc, "Tu monitor es de 2560 × 1440");
        compare(ultima().min_w, 2560);
        compare(ultima().min_h, 1440);
        mouseClick(hijo(s, "opcion-1080p"));
        compare(w.res, "1080p");
        compare(ultima().min_w, 1920);
        compare(ultima().min_h, 1080);
        // Sin saber el monitor, se pregunta.
        evento({ ev: "display", outputs: [], pending: "" });
        Stub.proceso.escrito = [];
        const otra = abrir();
        web(otra);
        compare(pedidos().filter(p => p.cmd === "display_query").length, 1);
    }

    function test_last_source_cannot_be_turned_off() {
        const s = abrir();
        const w = web(s);
        Stub.proceso.escrito = [];
        mouseClick(hijo(s, "fuente-wallhalla"));
        compare(w.sources, ["wallhaven"]);
        // Apagar no busca: se deja de mostrar.
        compare(busquedas().length, 0);
        mouseClick(hijo(s, "fuente-wallhaven"));
        compare(w.sources, ["wallhaven"]);
        compare(busquedas().length, 0);
        // Prender busca solo en esa.
        mouseClick(hijo(s, "fuente-wallhalla"));
        compare(w.sources, ["wallhaven", "wallhalla"]);
        compare(busquedas().length, 1);
        compare(ultima().sources, ["wallhalla"]);
    }

    function test_shake_when_turning_off_the_last() {
        const s = abrir();
        const w = web(s);
        mouseClick(hijo(s, "fuente-wallhalla"));
        Motion.still = false;
        const chip = hijo(s, "fuente-wallhaven");
        mouseClick(chip);
        verify(chip.temblando);
        tryCompare(chip, "temblando", false, 1000);
        compare(w.sources, ["wallhaven"]);
        Motion.still = true;
        mouseClick(chip);
        verify(!chip.temblando);
    }

    function test_old_results_are_ignored() {
        const s = abrir();
        web(s);
        const vieja = ultima();
        const campo = hijo(s, "buscar-fondos");
        campo.text = "ciudad";
        campo.forceActiveFocus();
        keyClick(Qt.Key_Return);
        const nueva = ultima();
        resultados(vieja, "wallhaven", [item("wallhaven", "viejo")]);
        compare(tiles(s).length, 0);
        resultados(nueva, "wallhaven", [item("wallhaven", "a"), item("wallhaven", "b")]);
        resultados(nueva, "wallhalla", [item("wallhalla", "1", caso.magenta)]);
        compare(tiles(s).map(t => t.item.id), ["a", "1", "b"]);
        compare(hijo(s, "encabezado").label, "Resultados para «ciudad»");
        compare(hijo(s, "encabezado").desc, "3 fondos de 4K o más");
    }

    function test_loading_skeletons_are_still() {
        const s = abrir();
        web(s);
        compare(hijo(s, "encabezado").label, "Populares");
        compare(hijo(s, "encabezado").desc, "Buscando…");
        compare(esqueletos(s), 12);
        verify(!hijo(s, "esqueleto").moving);
        resultados(ultima(), "wallhaven", [item("wallhaven", "a")]);
        resultados(ultima(), "wallhalla", []);
        compare(esqueletos(s), 0);
        compare(hijo(s, "encabezado").desc, "1 fondo de 4K o más");
    }

    function test_a_failing_source_keeps_the_other() {
        const s = abrir();
        web(s);
        const b = ultima();
        resultados(b, "wallhaven", [item("wallhaven", "a"), item("wallhaven", "b")]);
        resultados(b, "wallhalla", [], false, "El sitio no respondió.");
        const fila = hijo(s, "error-wallhalla");
        verify(fila.visible);
        compare(fila.label, "No se pudo buscar en Wallhalla");
        compare(fila.desc, "El sitio no respondió.");
        verify(!hijo(s, "error-wallhaven").visible);
        compare(tiles(s).length, 2);
        Stub.proceso.escrito = [];
        mouseClick(hijo(s, "reintentar-wallhalla"));
        compare(busquedas().length, 1);
        compare(ultima().sources, ["wallhalla"]);
        verify(ultima().id > b.id);
        compare(tiles(s).length, 2);
        resultados(ultima(), "wallhalla", [item("wallhalla", "1")]);
        verify(!hijo(s, "error-wallhalla").visible);
        compare(tiles(s).length, 3);
    }

    function test_empty_states() {
        const s = abrir();
        const w = web(s);
        resultados(ultima(), "wallhaven", []);
        resultados(ultima(), "wallhalla", []);
        const vacio = hijo(s, "vacio");
        verify(vacio.visible);
        compare(vacio.title, "No hay fondos de 4K por ahora");
        const ver = hijo(s, "ver-mas-baja");
        compare(ver.text, "Ver en 1440p");
        mouseClick(ver);
        compare(w.res, "1440p");
        compare(ultima().min_w, 2560);
        mouseClick(hijo(s, "opcion-1080p"));
        resultados(ultima(), "wallhaven", []);
        resultados(ultima(), "wallhalla", []);
        compare(vacio.title, "No se encontró nada");
        verify(!hijo(s, "ver-mas-baja").visible);
        // Con texto.
        mouseClick(hijo(s, "opcion-4k"));
        const campo = hijo(s, "buscar-fondos");
        campo.text = "selva";
        campo.forceActiveFocus();
        keyClick(Qt.Key_Return);
        resultados(ultima(), "wallhaven", []);
        resultados(ultima(), "wallhalla", []);
        compare(vacio.title, "No hay fondos de 4K para «selva»");
        // Con las dos fuentes caídas, solo los errores.
        mouseClick(hijo(s, "opcion-1440p"));
        resultados(ultima(), "wallhaven", [], false, "Sin conexión.");
        resultados(ultima(), "wallhalla", [], false, "Sin conexión.");
        verify(!vacio.visible);
        verify(hijo(s, "error-wallhaven").visible);
        verify(hijo(s, "error-wallhalla").visible);
        compare(hijo(s, "encabezado").desc, "");
    }

    function test_download_ring_and_new_wallpaper() {
        const s = abrir();
        web(s);
        resultados(ultima(), "wallhaven", [item("wallhaven", "k7")]);
        resultados(ultima(), "wallhalla", []);
        const tile = hijo(s, "resultado-wallhaven-k7");
        verify(!hijo(tile, "aro").visible);
        verify(!hijo(tile, "tilde").visible);
        mouseClick(tile);
        compare(pedidos().filter(p => p.cmd === "web_download"), [{ cmd: "web_download", source: "wallhaven", id: "k7", full: "https://wallhaven.cc/k7.png", ext: "png" }]);
        verify(hijo(tile, "aro").visible);
        compare(tile.progress, 0);
        // Sin saber cuánto va, gira; quieto con movimiento reducido.
        verify(!hijo(tile, "giro").spinning);
        Motion.still = false;
        verify(hijo(tile, "giro").spinning);
        Motion.still = true;
        // Otro clic mientras baja no pide de nuevo.
        mouseClick(tile);
        compare(pedidos().filter(p => p.cmd === "web_download").length, 1);
        evento({ ev: "web_download", source: "wallhaven", id: "k7", state: "bajando", progress: 0, path: "", msg: "" });
        verify(hijo(tile, "aro").visible);
        compare(Config.c.fondoPropio, "");
        evento({ ev: "web_download", source: "wallhaven", id: "k7", state: "listo", progress: 1, path: caso.bajado, msg: "" });
        compare(Config.c.fondoPropio, caso.bajado);
        compare(Config.c.semilla, 0);
        compare(espia.count, 1);
        compare(espia.signalArguments[0][0], "DP-1");
        const p = tile.mapToItem(null, tile.width / 2, tile.height / 2);
        fuzzyCompare(espia.signalArguments[0][1], p.x, 1);
        fuzzyCompare(espia.signalArguments[0][2], p.y, 1);
        verify(!hijo(tile, "aro").visible);
        // La carpeta lo ve: tilde, elegido y "Nuevo" en Mis fondos, con la cuenta en la pestaña.
        evento({ ev: "wallpapers", dir: "/home/prueba/Pictures/Wallpapers", files: archivos.concat([caso.bajado]) });
        verify(hijo(tile, "tilde").visible);
        verify(tile.chosen);
        compare(hijo(s, "cuenta-mis").text, "1");
        verify(hijo(s, "cuenta-mis").visible);
        mouseClick(hijo(s, "pestana-mis"));
        verify(!hijo(s, "cuenta-mis").visible);
        const mini = hijo(s, "miniatura-5");
        verify(hijo(mini, "nuevo").visible);
        verify(!hijo(hijo(s, "miniatura-4"), "nuevo").visible);
    }

    function test_download_error() {
        const s = abrir();
        web(s);
        resultados(ultima(), "wallhaven", [item("wallhaven", "zz")]);
        const tile = hijo(s, "resultado-wallhaven-zz");
        mouseClick(tile);
        evento({ ev: "web_download", source: "wallhaven", id: "zz", state: "error", progress: 0, path: "", msg: "se cortó la bajada" });
        verify(!hijo(tile, "aro").visible);
        const fila = hijo(s, "error-bajada");
        verify(fila.visible);
        compare(fila.desc, "se cortó la bajada");
        compare(Config.c.fondoPropio, "");
        compare(espia.count, 0);
    }

    function test_already_downloaded_is_put_without_downloading() {
        evento({ ev: "wallpapers", dir: "/home/prueba/Pictures/Wallpapers", files: archivos.concat([caso.bajado]) });
        const s = abrir();
        web(s);
        resultados(ultima(), "wallhaven", [item("wallhaven", "k7")]);
        const tile = hijo(s, "resultado-wallhaven-k7");
        verify(hijo(tile, "tilde").visible);
        verify(!tile.chosen);
        Stub.proceso.escrito = [];
        mouseClick(tile);
        compare(pedidos().filter(p => p.cmd === "web_download").length, 0);
        compare(Config.c.fondoPropio, caso.bajado);
        compare(espia.count, 1);
        verify(tile.chosen);
    }

    function test_remote_thumbs_only_with_web_visible() {
        const s = abrir();
        web(s);
        resultados(ultima(), "wallhaven", [item("wallhaven", "a")]);
        const imagen = hijo(hijo(s, "resultado-wallhaven-a"), "imagen");
        compare(String(imagen.source), caso.cian);
        mouseClick(hijo(s, "pestana-mis"));
        compare(String(imagen.source), "");
        web(s);
        compare(String(imagen.source), caso.cian);
    }

    function test_load_more_asks_the_next_page() {
        const s = abrir();
        web(s);
        const b = ultima();
        resultados(b, "wallhaven", [item("wallhaven", "a")], true);
        resultados(b, "wallhalla", [item("wallhalla", "1")], false);
        const mas = hijo(s, "cargar-mas");
        verify(mas.visible);
        Stub.proceso.escrito = [];
        mouseClick(mas);
        compare(busquedas().length, 1);
        const p2 = ultima();
        compare(p2, { cmd: "web_search", id: p2.id, query: "", sources: ["wallhaven"], min_w: 3840, min_h: 2160, page: 2 });
        verify(!mas.visible);
        compare(esqueletos(s), 6);
        resultados(p2, "wallhaven", [item("wallhaven", "b")], false);
        compare(tiles(s).map(t => t.item.id), ["a", "1", "b"]);
        verify(!mas.visible);
        compare(esqueletos(s), 0);
    }

    function test_settings_search_opens_the_web_tab() {
        const s = abrir();
        compare(s.pestana, "mis");
        Settings.jump = "mc-web";
        compare(s.pestana, "web");
        verify(hijo(s, "web").visible);
        // Si la sección se crea con el salto ya pedido, también.
        Settings.jump = "mc-web";
        const otra = abrir();
        compare(otra.pestana, "web");
    }
}
