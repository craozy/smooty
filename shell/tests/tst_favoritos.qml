import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"

// Favoritos de la web: el corazón de cada resultado, el chip con la cuenta, ver solo los marcados
// (de cualquier búsqueda), filtrarlos, que queden guardados y bajarlos desde ahí.
TestCase {
    id: caso
    name: "Favoritos"
    when: windowShown
    width: 900
    height: 2600
    visible: true

    readonly property string cian: String(Qt.resolvedUrl("fixtures/cian.png"))
    readonly property string magenta: String(Qt.resolvedUrl("fixtures/magenta.png"))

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
        Config.setAll({ fondo: 0, fondoPropio: "", semilla: 0, fuente: "wallpaper", carpeta: "", calma: "no", favoritos: [] });
        Motion.still = true;
        evento({ ev: "compositor", name: "hyprland" });
        evento({ ev: "wallpapers", dir: "/home/prueba/Pictures/Wallpapers", files: [] });
        evento({ ev: "display", outputs: [{ name: "DP-1", desc: "", modes: [], mode: { width: 1920, height: 1080, hz: 60 }, scale: 1, transform: 0, vrr: "no", x: 0, y: 0 }], pending: "" });
        Settings.screen = "DP-1";
        Settings.jump = "";
        Settings.webQuery = "";
        Settings.webRes = "";
        Settings.webDone = "";
        Stub.proceso.escrito = [];
        espia.clear();
    }

    function cleanup() {
        Motion.still = false;
    }

    function evento(ev) {
        Stub.proceso.stdout.read(JSON.stringify(ev));
    }

    function pedidos(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function ultima() {
        const b = pedidos("web_search");
        verify(b.length > 0, "sin búsquedas");
        return b[b.length - 1];
    }

    function item(id, w, h, thumb) {
        return { source: "wallhaven", id: id, title: "", thumb: thumb || caso.cian, full: "https://w.wallhaven.cc/full/" + id + ".png", w: w || 1920, h: h || 1080, ext: "png", have: "" };
    }

    // Lo que se guarda de un resultado marcado.
    function guardado(id, query, w, h) {
        const it = item(id, w, h);
        return { source: it.source, id: id, title: "", query: query, thumb: it.thumb, full: it.full, w: it.w, h: it.h, ext: "png" };
    }

    function resultados(items) {
        const b = ultima();
        evento({ ev: "web_results", id: b.id, source: "wallhaven", page: b.page, items: items, more: false, error: "" });
    }

    function hijo(padre, nombre) {
        const it = findChild(padre, nombre);
        verify(it, nombre);
        return it;
    }

    function abrir() {
        const carga = createTemporaryObject(seccion, caso);
        carga.setSource(Qt.resolvedUrl("../settings/sections/Apariencia.qml"));
        verify(carga.item);
        wait(30);
        mouseClick(hijo(carga.item, "pestana-web"));
        wait(30);
        return carga.item;
    }

    function buscar(s, texto) {
        const campo = hijo(s, "buscar-fondos");
        campo.text = texto;
        campo.forceActiveFocus();
        keyClick(Qt.Key_Return);
    }

    function ids(s) {
        const grilla = hijo(s, "resultados");
        const out = [];
        for (let i = 0; i < grilla.children.length; i++) {
            const c = grilla.children[i];
            if (c.objectName.indexOf("resultado-") === 0 && c.visible)
                out.push(c.objectName.slice("resultado-wallhaven-".length));
        }
        return out.join(",");
    }

    function test_the_heart_keeps_it_without_downloading() {
        const s = abrir();
        buscar(s, "montañas");
        resultados([item("a1"), item("b2")]);
        const tile = hijo(s, "resultado-wallhaven-a1");
        const corazon = hijo(tile, "corazon"), tilde = hijo(tile, "tilde");
        // El corazón arriba a la izquierda; la tilde de "ya bajado", abajo a la derecha.
        verify(corazon.visible);
        verify(corazon.x < tile.width / 4 && corazon.y < tile.height / 4, corazon.x + "," + corazon.y);
        verify(tilde.x > tile.width / 2 && tilde.y > tile.height / 2, tilde.x + "," + tilde.y);
        verify(!corazon.on);
        mouseClick(corazon);
        compare(Config.c.favoritos, [guardado("a1", "montañas")]);
        verify(corazon.on);
        compare(pedidos("web_download"), []);
        compare(espia.count, 0);
        compare(Config.c.fondoPropio, "");
        // Tocarlo de nuevo lo saca.
        mouseClick(corazon);
        compare(Config.c.favoritos, []);
        verify(!corazon.on);
    }

    function test_a_full_list_refuses_a_new_heart() {
        const llenos = [];
        for (let i = 0; i < 200; i++)
            llenos.push(guardado("lleno" + i, "x"));
        Config.set("favoritos", llenos);
        Motion.still = true;
        const s = abrir();
        buscar(s, "montañas");
        resultados([item("nuevo"), item("lleno3")]);
        const aviso = hijo(s, "favoritos-llenos");
        verify(!aviso.visible);
        // Lleno: no lo suma ni saca el más viejo, y lo dice.
        mouseClick(hijo(hijo(s, "resultado-wallhaven-nuevo"), "corazon"));
        compare(Config.c.favoritos.length, 200);
        compare(Config.c.favoritos[199].id, "lleno199");
        verify(!hijo(hijo(s, "resultado-wallhaven-nuevo"), "corazon").on);
        verify(aviso.visible);
        compare(aviso.label, "Ya tenés 200 favoritos");
        compare(aviso.desc, "Sacá alguno para guardar otro.");
        // Sacar uno hace lugar y el aviso se va.
        mouseClick(hijo(hijo(s, "resultado-wallhaven-lleno3"), "corazon"));
        verify(!aviso.visible);
        mouseClick(hijo(hijo(s, "resultado-wallhaven-nuevo"), "corazon"));
        compare(Config.c.favoritos.length, 200);
        compare(Config.c.favoritos[0].id, "nuevo");
    }

    function test_the_chip_counts_and_shows_only_favourites() {
        const s = abrir();
        const chip = hijo(s, "mc-fav");
        compare(chip.count, 0);
        verify(!hijo(chip, "cuenta-favoritos").visible);
        buscar(s, "montañas");
        resultados([item("c1"), item("c2"), item("c3")]);
        mouseClick(hijo(hijo(s, "resultado-wallhaven-c1"), "corazon"));
        buscar(s, "mar");
        resultados([item("d1"), item("d2")]);
        mouseClick(hijo(hijo(s, "resultado-wallhaven-d2"), "corazon"));
        compare(chip.count, 2);
        compare(hijo(chip, "cuenta-favoritos").text, "2");
        verify(hijo(chip, "cuenta-favoritos").visible);
        // Solo los marcados, de cualquier búsqueda, el último primero. Sin buscar de nuevo.
        const antes = pedidos("web_search").length;
        hijo(s, "buscar-fondos").text = "";
        mouseClick(chip);
        verify(chip.on);
        compare(ids(s), "d2,c1");
        compare(hijo(s, "encabezado").label, "Tus favoritos");
        compare(hijo(s, "encabezado").desc, "2 de 2 guardados, de cualquier búsqueda");
        wait(450);
        compare(pedidos("web_search").length, antes);
        // Se puede sacar uno desde ahí.
        mouseClick(hijo(hijo(s, "resultado-wallhaven-c1"), "corazon"));
        compare(ids(s), "d2");
        compare(hijo(s, "encabezado").desc, "1 de 1 guardado, de cualquier búsqueda");
        // Al apagarlo vuelven los resultados de la búsqueda.
        mouseClick(chip);
        verify(!chip.on);
        resultados([item("e1")]);
        compare(ids(s), "e1");
    }

    function test_typing_filters_favourites_without_searching() {
        Config.set("favoritos", [guardado("f1", "montañas nevadas"), guardado("f2", "ciudad de noche"), guardado("f3", "mar")]);
        Motion.still = true;
        const s = abrir();
        mouseClick(hijo(s, "mc-fav"));
        compare(ids(s), "f1,f2,f3");
        const antes = pedidos("web_search").length;
        hijo(s, "buscar-fondos").text = "MONTANAS";
        compare(ids(s), "f1");
        compare(hijo(s, "encabezado").label, "Favoritos con «MONTANAS»");
        compare(hijo(s, "encabezado").desc, "1 de 3 guardados, de cualquier búsqueda");
        hijo(s, "buscar-fondos").forceActiveFocus();
        keyClick(Qt.Key_Return);
        wait(450);
        compare(pedidos("web_search").length, antes);
        // El botón de borrar vuelve a mostrarlos todos, sin buscar.
        mouseClick(hijo(s, "borrar-busqueda"));
        compare(ids(s), "f1,f2,f3");
        compare(pedidos("web_search").length, antes);
    }

    function test_favourites_are_kept_in_the_config() {
        // Como si llegaran de config.json: se ven al abrir. Antes se guarda lo pendiente, que le
        // ganaría a lo del disco.
        tryVerify(() => Object.keys(Config._cambios).length === 0, 2000);
        Stub.archivo.disco = JSON.stringify({ favoritos: [guardado("g1", "bosque"), { source: "wallhaven", id: "../x" }] });
        Stub.archivo.loaded();
        Motion.still = true;
        compare(Config.c.favoritos, [guardado("g1", "bosque")]);
        const s = abrir();
        compare(hijo(s, "mc-fav").count, 1);
        mouseClick(hijo(s, "mc-fav"));
        compare(ids(s), "g1");
        // Marcar uno lo guarda en el disco.
        mouseClick(hijo(hijo(s, "resultado-wallhaven-g1"), "corazon"));
        compare(Config.c.favoritos, []);
        tryVerify(() => JSON.parse(Stub.archivo.disco).favoritos.length === 0, 2000);
    }

    function test_download_from_favourites() {
        Config.set("favoritos", [guardado("h1", "lago", 3840, 2160)]);
        Motion.still = true;
        const s = abrir();
        mouseClick(hijo(s, "mc-fav"));
        const tile = hijo(s, "resultado-wallhaven-h1");
        mouseClick(tile);
        compare(pedidos("web_download"), [{ cmd: "web_download", source: "wallhaven", id: "h1", full: "https://w.wallhaven.cc/full/h1.png", ext: "png" }]);
        verify(hijo(tile, "aro").visible);
        evento({ ev: "web_download", source: "wallhaven", id: "h1", state: "listo", progress: 1, path: "/home/prueba/Pictures/Wallpapers/wallhaven-h1.png", msg: "" });
        compare(Config.c.fondoPropio, "/home/prueba/Pictures/Wallpapers/wallhaven-h1.png");
        compare(espia.count, 1);
    }

    function test_empty_favourites() {
        const s = abrir();
        resultados([item("i1")]);
        mouseClick(hijo(s, "mc-fav"));
        const vacio = hijo(s, "vacio-favoritos");
        verify(vacio.visible);
        verify(!hijo(s, "vacio").visible);
        compare(vacio.title, "Todavía no marcaste ninguno");
        compare(hijo(s, "vacio-favoritos-texto").text, "Tocá el corazón de un fondo para guardarlo acá sin bajarlo.");
        const ver = hijo(s, "ver-favoritos");
        compare(ver.text, "Ver todos");
        mouseClick(ver);
        verify(!hijo(s, "mc-fav").on);
        compare(ids(s), "i1");
        // Ninguno coincide con lo escrito.
        Config.set("favoritos", [guardado("j1", "playa"), guardado("j2", "selva", 1920, 1080)]);
        Motion.still = true;
        mouseClick(hijo(s, "mc-fav"));
        hijo(s, "buscar-fondos").text = "nieve";
        verify(vacio.visible);
        compare(vacio.title, "Ningún favorito coincide con «nieve»");
        compare(hijo(s, "vacio-favoritos-texto").text, "La búsqueda filtra por nombre dentro de tus favoritos.");
        verify(!ver.visible);
        // Ninguno de la resolución elegida: ofrece la que tiene.
        hijo(s, "buscar-fondos").text = "";
        mouseClick(hijo(s, "opcion-4k"));
        compare(vacio.title, "Ninguno de tus favoritos es de 4K");
        compare(hijo(s, "vacio-favoritos-texto").text, "Hay 2 en 1080p o más.");
        verify(ver.visible);
        compare(ver.text, "Ver en 1080p");
        mouseClick(ver);
        compare(Settings.webRes, "1080p");
        compare(ids(s), "j1,j2");
        verify(!vacio.visible);
    }
}
