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

    // La sección adentro de algo que se desplaza, como el cuerpo de Ajustes.
    Component {
        id: enCuerpo

        Flickable {
            property alias carga: cargaCuerpo

            width: 800
            height: 500
            contentWidth: width
            contentHeight: cargaCuerpo.height
            boundsBehavior: Flickable.StopAtBounds
            clip: true

            Loader {
                id: cargaCuerpo
                width: 800
            }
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
        Settings.webQuery = "";
        Settings.webRes = "";
        Settings.webDone = "";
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
        compare(b[0], { cmd: "web_search", id: b[0].id, query: "", sources: ["wallhaven"], min_w: 3840, min_h: 2160, page: 1 });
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

    function test_clear_button() {
        const s = abrir();
        web(s);
        const campo = hijo(s, "buscar-fondos"), borrar = hijo(s, "borrar-busqueda");
        verify(!borrar.visible);
        campo.text = "lago";
        verify(borrar.visible);
        // El texto no pasa por debajo del botón.
        const entrada = hijo(campo, "entrada");
        verify(entrada.x + entrada.width <= borrar.mapToItem(campo, 0, 0).x);
        Stub.proceso.escrito = [];
        mouseClick(borrar);
        compare(campo.text, "");
        compare(busquedas().length, 1);
        compare(ultima().query, "");
        verify(!borrar.visible);
        wait(450);
        compare(busquedas().length, 1);
    }

    // Lo que escribe la persona y los mensajes del núcleo se muestran tal cual, sin formato.
    function test_plain_text() {
        const s = abrir();
        web(s);
        const campo = hijo(s, "buscar-fondos");
        campo.text = "<b>x</b>";
        campo.forceActiveFocus();
        keyClick(Qt.Key_Return);
        resultados(ultima(), "wallhaven", [], false, "<i>falló</i>");
        compare(hijo(s, "encabezado").label, "Resultados para «<b>x</b>»");
        for (const n of ["encabezado", "error-wallhaven", "error-bajada"])
            compare(hijo(s, n).textFormat, Text.PlainText, n);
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

    // Sin saber el monitor, la primera búsqueda espera a saberlo (no busca en 1080p para
    // después buscar de nuevo en 4K).
    function test_first_search_waits_for_the_monitor() {
        evento({ ev: "display", outputs: [], pending: "" });
        const s = abrir();
        const w = web(s);
        compare(pedidos().filter(p => p.cmd === "display_query").length, 1);
        compare(busquedas().length, 0);
        monitor(3840, 2160);
        compare(busquedas().length, 1);
        compare(ultima().min_w, 3840);
        wait(50);
        compare(busquedas().length, 1);
        // Si no llega nunca, busca igual con la de fábrica.
        evento({ ev: "display", outputs: [], pending: "" });
        Settings.webDone = "";
        Stub.proceso.escrito = [];
        const otra = abrir();
        web(otra);
        compare(busquedas().length, 0);
        tryVerify(() => busquedas().length === 1, 3000);
        compare(ultima().min_w, 1920);
    }

    // El encabezado nombra lo que se buscó, no lo que se está escribiendo.
    function test_header_names_what_was_searched() {
        const s = abrir();
        web(s);
        const campo = hijo(s, "buscar-fondos");
        campo.text = "glaciar";
        compare(hijo(s, "encabezado").label, "Populares");
        tryVerify(() => busquedas().length === 2, 1000);
        compare(hijo(s, "encabezado").label, "Resultados para «glaciar»");
    }

    function test_only_wallhaven_for_now() {
        const s = abrir();
        const w = web(s);
        compare(w.sources, ["wallhaven"]);
        compare(ultima().sources, ["wallhaven"]);
        // Sin botones de fuente.
        compare(findChild(s, "fuente-wallhaven"), null);
        compare(findChild(s, "fuente-wallhalla"), null);
        compare(hijo(s, "nota").text, "Fondos de Wallhaven, solo aptos para todo público. Se guardan en tu carpeta de fondos.");
        resultados(ultima(), "wallhaven", [item("wallhaven", "a")]);
        compare(findChild(hijo(s, "resultado-wallhaven-a"), "marca"), null);
        compare(hijo(hijo(s, "resultado-wallhaven-a"), "medida").text, "3840×2160");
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
        resultados(nueva, "wallhaven", [item("wallhaven", "a"), item("wallhaven", "b", caso.magenta)]);
        compare(tiles(s).map(t => t.item.id), ["a", "b"]);
        compare(hijo(s, "encabezado").label, "Resultados para «ciudad»");
        compare(hijo(s, "encabezado").desc, "2 fondos de 4K o más");
    }

    function test_loading_skeletons_are_still() {
        const s = abrir();
        web(s);
        compare(hijo(s, "encabezado").label, "Populares");
        compare(hijo(s, "encabezado").desc, "Buscando…");
        compare(esqueletos(s), 12);
        verify(!hijo(s, "esqueleto").moving);
        resultados(ultima(), "wallhaven", [item("wallhaven", "a")]);
        compare(esqueletos(s), 0);
        compare(hijo(s, "encabezado").desc, "1 fondo de 4K o más");
    }

    function test_a_failing_search_can_be_retried() {
        const s = abrir();
        web(s);
        const b = ultima();
        resultados(b, "wallhaven", [], false, "Sin conexión.");
        const fila = hijo(s, "error-wallhaven");
        verify(fila.visible);
        compare(fila.label, "No se pudo buscar en Wallhaven");
        compare(fila.desc, "Sin conexión.");
        compare(hijo(s, "encabezado").desc, "");
        verify(!hijo(s, "vacio").visible);
        Stub.proceso.escrito = [];
        mouseClick(hijo(s, "reintentar-wallhaven"));
        compare(busquedas().length, 1);
        compare(ultima().sources, ["wallhaven"]);
        compare(ultima().page, 1);
        verify(ultima().id > b.id);
        resultados(ultima(), "wallhaven", [item("wallhaven", "a")]);
        verify(!fila.visible);
        compare(tiles(s).length, 1);
    }

    // Sin resultados no se sabe si en otra resolución hay: el texto no supone nada.
    function test_empty_states() {
        const s = abrir();
        const w = web(s);
        resultados(ultima(), "wallhaven", []);
        const vacio = hijo(s, "vacio");
        verify(vacio.visible);
        compare(vacio.title, "No se encontró nada en 4K");
        compare(hijo(s, "vacio-texto").text, "Probá con otra palabra, como montañas, mar o ciudad.");
        const ver = hijo(s, "ver-mas-baja");
        verify(ver.visible);
        compare(ver.text, "Ver en 1440p");
        mouseClick(ver);
        compare(w.res, "1440p");
        compare(ultima().min_w, 2560);
        resultados(ultima(), "wallhaven", []);
        compare(vacio.title, "No se encontró nada en 1440p");
        compare(ver.text, "Ver en 1080p");
        mouseClick(hijo(s, "opcion-1080p"));
        resultados(ultima(), "wallhaven", []);
        compare(vacio.title, "No se encontró nada");
        verify(hijo(s, "vacio-texto").visible);
        verify(!ver.visible);
        // Con texto, igual.
        mouseClick(hijo(s, "opcion-4k"));
        const campo = hijo(s, "buscar-fondos");
        campo.text = "selva";
        campo.forceActiveFocus();
        keyClick(Qt.Key_Return);
        resultados(ultima(), "wallhaven", []);
        compare(vacio.title, "No se encontró nada en 4K");
    }

    function test_download_ring_and_new_wallpaper() {
        const s = abrir();
        web(s);
        resultados(ultima(), "wallhaven", [item("wallhaven", "k7")]);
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

    function listo(id, path) {
        evento({ ev: "web_download", source: "wallhaven", id: id, state: "listo", progress: 1, path: path, msg: "" });
    }

    // Tocar uno y después otro: vale el último, aunque el primero termine después.
    function test_the_latest_choice_wins() {
        const s = abrir();
        web(s);
        resultados(ultima(), "wallhaven", [item("wallhaven", "u1"), item("wallhaven", "u2")]);
        mouseClick(hijo(s, "resultado-wallhaven-u1"));
        mouseClick(hijo(s, "resultado-wallhaven-u2"));
        compare(pedidos().filter(p => p.cmd === "web_download").map(p => p.id), ["u1", "u2"]);
        listo("u2", "/f/wallhaven-u2.png");
        compare(Config.c.fondoPropio, "/f/wallhaven-u2.png");
        compare(espia.count, 1);
        listo("u1", "/f/wallhaven-u1.png");
        compare(Config.c.fondoPropio, "/f/wallhaven-u2.png");
        compare(espia.count, 1);
        // Uno ya bajado también cuenta como el último (no está en la lista de fondos: se pide y
        // el núcleo contesta enseguida).
        mouseClick(hijo(s, "resultado-wallhaven-u1"));
        listo("u1", "/f/wallhaven-u1.png");
        compare(Config.c.fondoPropio, "/f/wallhaven-u1.png");
        Config.set("fondoPropio", "");
        espia.clear();
        resultados(ultima(), "wallhaven", [item("wallhaven", "u3"), item("wallhaven", "k7")]);
        evento({ ev: "wallpapers", dir: "/home/prueba/Pictures/Wallpapers", files: archivos.concat([caso.bajado]) });
        mouseClick(hijo(s, "resultado-wallhaven-u3"));
        mouseClick(hijo(s, "resultado-wallhaven-k7"));
        compare(Config.c.fondoPropio, caso.bajado);
        listo("u3", "/f/wallhaven-u3.png");
        compare(Config.c.fondoPropio, caso.bajado);
        compare(espia.count, 1);
    }

    // Uno elegido después por otro camino (Mis fondos, el selector, Restablecer) gana a una
    // bajada que todavía no terminó.
    function test_another_wallpaper_cancels_the_pending_one() {
        const s = abrir();
        web(s);
        resultados(ultima(), "wallhaven", [item("wallhaven", "d1")]);
        mouseClick(hijo(s, "resultado-wallhaven-d1"));
        mouseClick(hijo(s, "pestana-mis"));
        mouseClick(hijo(s, "miniatura-2"));
        compare(Config.c.fondo, 2);
        compare(espia.count, 1);
        listo("d1", "/f/wallhaven-d1.png");
        compare(Config.c.fondoPropio, "");
        compare(Config.c.fondo, 2);
        compare(espia.count, 1);
        // También desde cualquier lado que avise con `wallFrom`.
        web(s);
        mouseClick(hijo(s, "resultado-wallhaven-d1"));
        listo("d1", "/f/wallhaven-d1.png");
        compare(Config.c.fondoPropio, "/f/wallhaven-d1.png");
        resultados(ultima(), "wallhaven", [item("wallhaven", "d2")]);
        mouseClick(hijo(s, "resultado-wallhaven-d2"));
        Ctl.wallFrom("DP-1", 0, 0);
        listo("d2", "/f/wallhaven-d2.png");
        compare(Config.c.fondoPropio, "/f/wallhaven-d1.png");
    }

    // Con Apariencia cerrada se pone igual, desde el centro del monitor.
    function test_choice_applies_after_closing() {
        const pantallas = Quickshell.screens;
        Quickshell.screens = [{ name: "DP-1", width: 1920, height: 1080 }];
        const carga = createTemporaryObject(seccion, caso);
        carga.setSource(Qt.resolvedUrl("../settings/sections/Apariencia.qml"));
        wait(30);
        web(carga.item);
        resultados(ultima(), "wallhaven", [item("wallhaven", "c1")]);
        mouseClick(hijo(carga.item, "resultado-wallhaven-c1"));
        carga.source = "";
        wait(30);
        listo("c1", "/f/wallhaven-c1.png");
        compare(Config.c.fondoPropio, "/f/wallhaven-c1.png");
        compare(espia.count, 1);
        compare([espia.signalArguments[0][0], espia.signalArguments[0][1], espia.signalArguments[0][2]], ["DP-1", 960, 540]);
        Quickshell.screens = pantallas;
    }

    // Lo que el núcleo marcó como ya bajado pero no está en la lista de fondos (se borró, o
    // es viejo) se pide de nuevo: el núcleo contesta enseguida si sigue estando.
    function test_marked_but_not_in_the_list_is_asked_again() {
        const s = abrir();
        web(s);
        const it = item("wallhaven", "h1");
        it.have = "/f/wallhaven-h1.png";
        resultados(ultima(), "wallhaven", [it]);
        const tile = hijo(s, "resultado-wallhaven-h1");
        verify(hijo(tile, "tilde").visible);
        mouseClick(tile);
        compare(pedidos().filter(p => p.cmd === "web_download").map(p => p.id), ["h1"]);
        compare(Config.c.fondoPropio, "");
        listo("h1", "/f/wallhaven-h1.png");
        compare(Config.c.fondoPropio, "/f/wallhaven-h1.png");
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

    function muchos(pre, n) {
        const out = [];
        for (let i = 0; i < n; i++)
            out.push(item("wallhaven", pre + i));
        return out;
    }

    // Scroll infinito: cerca del final del cuerpo de Ajustes pide la página siguiente, una sola
    // vez, con esqueletos al final mientras llega (ya no hay "Cargar más").
    function test_scrolling_near_the_end_loads_more() {
        const f = createTemporaryObject(enCuerpo, caso);
        f.carga.setSource(Qt.resolvedUrl("../settings/sections/Apariencia.qml"));
        wait(30);
        const s = f.carga.item;
        web(s);
        const b = ultima();
        resultados(b, "wallhaven", muchos("a", 30), true);
        wait(30);
        compare(busquedas().length, 1);
        compare(findChild(s, "cargar-mas"), null);
        verify(f.contentHeight > f.height + 400);
        // La rueda sobre los resultados desplaza el cuerpo.
        const lista = hijo(s, "lista-web");
        const arriba = Math.max(0, lista.mapToItem(f, 0, 0).y) + 20;
        verify(arriba < f.height);
        mouseWheel(f, 200, arriba, 0, -120);
        tryVerify(() => f.contentY > 0, 1000);
        compare(busquedas().length, 1);
        const primera = hijo(s, "resultado-wallhaven-a0");
        Stub.proceso.escrito = [];
        f.contentY = f.contentHeight - f.height;
        tryVerify(() => busquedas().length === 1, 1000);
        const p2 = ultima();
        compare(p2, { cmd: "web_search", id: p2.id, query: "", sources: ["wallhaven"], min_w: 3840, min_h: 2160, page: 2 });
        compare(esqueletos(s), 6);
        verify(!hijo(s, "esqueleto").moving);
        // Mientras llega, no pide de nuevo.
        f.contentY -= 20;
        wait(30);
        f.contentY = f.contentHeight - f.height;
        wait(30);
        compare(busquedas().length, 1);
        resultados(p2, "wallhaven", muchos("b", 3), false);
        compare(tiles(s).length, 33);
        verify(hijo(s, "resultado-wallhaven-a0") === primera);
        compare(esqueletos(s), 0);
        // Sin más, no pide.
        f.contentY = f.contentHeight - f.height;
        wait(30);
        compare(busquedas().length, 1);
    }

    // Lejos del final no pide; sin nada que se desplace, el final está a la vista y pide enseguida.
    function test_far_from_the_end_does_not_load() {
        const f = createTemporaryObject(enCuerpo, caso);
        f.carga.setSource(Qt.resolvedUrl("../settings/sections/Apariencia.qml"));
        wait(30);
        web(f.carga.item);
        resultados(ultima(), "wallhaven", muchos("a", 30), true);
        wait(50);
        compare(busquedas().length, 1);
        const s = abrir();
        web(s);
        resultados(ultima(), "wallhaven", [item("wallhaven", "a")], true);
        tryVerify(() => busquedas().length === 2, 1000);
        compare(ultima().page, 2);
    }

    // Si tres páginas seguidas no suman nada, deja de pedir solo: "Seguir buscando" sigue.
    function test_empty_pages_stop_the_chain() {
        const s = abrir();
        web(s);
        resultados(ultima(), "wallhaven", [item("wallhaven", "a")], true);
        tryVerify(() => busquedas().length === 2, 1000);
        // Una que suma vuelve a contar desde cero.
        resultados(ultima(), "wallhaven", [item("wallhaven", "b")], true);
        tryVerify(() => busquedas().length === 3, 1000);
        for (let n = 4; n <= 6; n++) {
            resultados(ultima(), "wallhaven", [], true);
            if (n < 6)
                tryVerify(() => busquedas().length === n, 1000);
        }
        wait(50);
        compare(busquedas().length, 5);
        compare(ultima().page, 5);
        const seguir = hijo(s, "seguir-buscando");
        verify(seguir.visible);
        compare(esqueletos(s), 0);
        mouseClick(seguir);
        compare(busquedas().length, 6);
        compare(ultima().page, 6);
        verify(!seguir.visible);
        // Vuelve a pedir solo, y la cuenta empieza de nuevo.
        resultados(ultima(), "wallhaven", [item("wallhaven", "c")], true);
        tryVerify(() => busquedas().length === 7, 1000);
        compare(ultima().page, 7);
    }

    // Mientras espera para buscar lo que se está escribiendo, no pide la página siguiente de lo
    // de antes.
    function test_no_next_page_while_typing() {
        const s = abrir();
        web(s);
        const b = ultima();
        hijo(s, "buscar-fondos").text = "dunas";
        resultados(b, "wallhaven", [item("wallhaven", "a")], true);
        wait(100);
        compare(busquedas().length, 1);
        tryVerify(() => busquedas().length === 2, 1000);
        compare(ultima().query, "dunas");
        compare(ultima().page, 1);
    }

    // Si la página siguiente falla, al final queda "Reintentar", que pide esa página.
    function test_retry_asks_the_page_that_failed() {
        const s = abrir();
        web(s);
        resultados(ultima(), "wallhaven", [item("wallhaven", "r1")], true);
        tryVerify(() => busquedas().length === 2, 1000);
        const p2 = ultima();
        compare(p2.page, 2);
        resultados(p2, "wallhaven", [], false, "Sin conexión.");
        // El aviso de arriba es para la primera página; lo de antes sigue a la vista.
        verify(!hijo(s, "error-wallhaven").visible);
        verify(hijo(s, "fallo-mas").visible);
        compare(tiles(s).length, 1);
        compare(hijo(s, "encabezado").desc, "1 fondo de 4K o más");
        // No reintenta solo.
        wait(50);
        compare(busquedas().length, 2);
        Stub.proceso.escrito = [];
        mouseClick(hijo(s, "reintentar-mas"));
        compare(busquedas().length, 1);
        compare(ultima().page, 2);
        resultados(ultima(), "wallhaven", [item("wallhaven", "r2")]);
        compare(tiles(s).map(t => t.item.id), ["r1", "r2"]);
        verify(!hijo(s, "fallo-mas").visible);
    }

    // Si el núcleo se reinicia, lo que esperaba respuesta queda con error y se puede reintentar.
    function test_core_restart_fails_what_was_pending() {
        const s = abrir();
        web(s);
        resultados(ultima(), "wallhaven", [item("wallhaven", "n1")]);
        mouseClick(hijo(s, "resultado-wallhaven-n1"));
        const campo = hijo(s, "buscar-fondos");
        campo.text = "rio";
        campo.forceActiveFocus();
        keyClick(Qt.Key_Return);
        Stub.proceso.started();
        const fila = hijo(s, "error-wallhaven");
        verify(fila.visible);
        compare(fila.desc, "Se reinició el núcleo de Smooty. Probá de nuevo.");
        verify(hijo(s, "error-bajada").visible);
        compare(Core.webDl["wallhaven:n1"].state, "error");
        // Y si después llega la bajada, ya no se pone.
        listo("n1", "/f/wallhaven-n1.png");
        compare(Config.c.fondoPropio, "");
    }

    // Lo buscado queda para la sesión: al volver a abrir Apariencia no se busca de nuevo.
    function test_reopening_keeps_the_search() {
        const carga = createTemporaryObject(seccion, caso);
        carga.setSource(Qt.resolvedUrl("../settings/sections/Apariencia.qml"));
        wait(30);
        web(carga.item);
        const campo = hijo(carga.item, "buscar-fondos");
        campo.text = "volcán";
        campo.forceActiveFocus();
        keyClick(Qt.Key_Return);
        mouseClick(hijo(carga.item, "opcion-1440p"));
        resultados(ultima(), "wallhaven", [item("wallhaven", "v1", "", 2560, 1440)]);
        carga.source = "";
        wait(30);
        Stub.proceso.escrito = [];
        const s = abrir();
        const w = web(s);
        compare(busquedas().length, 0);
        compare(hijo(s, "buscar-fondos").text, "volcán");
        compare(w.res, "1440p");
        compare(tiles(s).map(t => t.item.id), ["v1"]);
        // Otra cosa escrita con la sección cerrada sí se busca.
        Settings.webQuery = "lava";
        const otra = abrir();
        web(otra);
        compare(busquedas().length, 1);
        compare(ultima().query, "lava");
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
