import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"

// Ajustes → Apariencia y Movimiento.
TestCase {
    id: caso
    name: "Apariencia"
    when: windowShown
    width: 900
    height: 2600
    visible: true

    // Dos imágenes que existen: así las miniaturas cargan sin avisos.
    readonly property var archivos: [Core.fondosDir + "salar.jpg", Core.fondosDir + "noche.jpg"]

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
        Motion.still = true;
        for (const k of ["fondo", "fondoPropio", "semilla", "fuente", "motor", "tema", "blur", "carpeta", "calma"])
            Config.set(k, ({ fondo: 0, fondoPropio: "", semilla: 0, fuente: "wallpaper", motor: "smooty", tema: "jacaranda", blur: "si", carpeta: "", calma: "no" })[k]);
        evento({ ev: "compositor", name: "hyprland" });
        caps({});
        evento({ ev: "palette", seeds: [[300, .14], [20, .2]], colors: Core.colors });
        evento({ ev: "wallpapers", dir: "/home/prueba/Pictures/Wallpapers", files: archivos });
        Settings.screen = "DP-1";
        Quickshell.ejecutado = [];
        Stub.proceso.escrito = [];
        Panels.close();
        espia.clear();
    }

    function cleanup() {
        Panels.close();
        Motion.still = false;
    }

    function evento(ev) {
        Stub.proceso.stdout.read(JSON.stringify(ev));
    }

    function caps(cambios) {
        evento(Object.assign({ ev: "caps", os: "CachyOS", matugen: true, rnnoise: true, nvim: true, zen: "", others: [], chooser: "" }, cambios));
    }

    function pedidos() {
        return Stub.proceso.escrito.map(l => JSON.parse(l));
    }

    function abrir(nombre) {
        const carga = createTemporaryObject(seccion, caso);
        carga.setSource(Qt.resolvedUrl("../settings/sections/" + nombre + ".qml"));
        verify(carga.item, nombre);
        // Las filas se acomodan antes de tocar nada.
        wait(30);
        return carga;
    }

    function hijo(padre, nombre) {
        const it = findChild(padre, nombre);
        verify(it, nombre);
        return it;
    }

    function miniaturas(s) {
        const grilla = hijo(s, "grilla");
        const out = [];
        for (let i = 0; i < grilla.children.length; i++) {
            const c = grilla.children[i];
            if (c.objectName.indexOf("miniatura-") === 0)
                out.push(c);
        }
        return out;
    }

    // El proceso que copia la imagen elegida a la carpeta.
    function copias() {
        return Stub.procesos.filter(p => Array.isArray(p.command) && p.command[0] === "sh" && p.command[3] === "copiar-fondo");
    }

    function test_watches_folder_while_it_exists() {
        const carga = abrir("Apariencia");
        compare(pedidos().filter(p => p.cmd === "watch"), [{ cmd: "watch", source: "wallpapers" }]);
        compare(pedidos().filter(p => p.cmd === "wallpaper_dir"), [{ cmd: "wallpaper_dir", path: "" }]);
        Stub.proceso.escrito = [];
        Config.set("carpeta", "/datos/fondos");
        compare(pedidos().filter(p => p.cmd === "wallpaper_dir"), [{ cmd: "wallpaper_dir", path: "/datos/fondos" }]);
        Stub.proceso.escrito = [];
        carga.source = "";
        wait(30);
        compare(pedidos().filter(p => p.cmd === "unwatch"), [{ cmd: "unwatch", source: "wallpapers" }]);
    }

    function test_thumbs_and_choosing() {
        const s = abrir("Apariencia").item;
        compare(miniaturas(s).length, 7);
        compare(hijo(s, "carpeta").desc, "Pictures/Wallpapers\nPara cambiarla hace falta zenity o kdialog");
        caps({ chooser: "zenity" });
        compare(hijo(s, "carpeta").desc, "Pictures/Wallpapers");
        verify(miniaturas(s)[0].chosen);
        mouseClick(miniaturas(s)[4]);
        compare(Config.c.fondoPropio, archivos[0]);
        compare(espia.count, 1);
        compare(espia.signalArguments[0][0], "DP-1");
        const p = miniaturas(s)[4].mapToItem(null, miniaturas(s)[4].width / 2, miniaturas(s)[4].height / 2);
        fuzzyCompare(espia.signalArguments[0][1], p.x, 1);
        fuzzyCompare(espia.signalArguments[0][2], p.y, 1);
        verify(miniaturas(s)[4].chosen);
        verify(!miniaturas(s)[0].chosen);
        Config.set("semilla", 1);
        mouseClick(miniaturas(s)[2]);
        compare(Config.c.fondo, 2);
        compare(Config.c.fondoPropio, "");
        compare(Config.c.semilla, 0);
        compare(espia.count, 2);
    }

    function test_opens_the_selector() {
        evento({ ev: "binds", actions: [{ id: "fondo", label: "Elegir fondo de pantalla", group: "apps", keys: "Super + Mayús + W", mods_only: false }] });
        const s = abrir("Apariencia").item;
        const fila = hijo(s, "selector");
        compare(fila.desc, "Super + Mayús + W");
        Config.set("atajos", { fondo: "Super + F2" });
        compare(fila.desc, "Super + F2");
        Config.set("atajos", {});
        mouseClick(fila, fila.width - 3 * Config.em, fila.height / 2);
        compare(Panels.current, "fondos");
        compare(Panels.shown.screen, "DP-1");
    }

    function test_notch_rows_only_with_the_notch() {
        Config.set("barra", "islas");
        const s = abrir("Barra").item;
        for (const n of ["costados", "ncolor", "nancho", "lente"])
            verify(!hijo(s, n).visible, n);
        mouseClick(hijo(s, "opcion-notch"));
        compare(Config.c.barra, "notch");
        for (const n of ["costados", "ncolor", "nancho", "lente"])
            verify(hijo(s, n).visible, n);
        wait(30);
        mouseClick(hijo(s, "opcion-sueltos"));
        compare(Config.c.costados, "sueltos");
        mouseClick(hijo(s, "opcion-tema"));
        compare(Config.c.ncolor, "tema");
        mouseClick(hijo(s, "sw-lente"));
        compare(Config.c.lente, "si");
        Config.setAll({ barra: "islas", costados: "pestanas", ncolor: "negro", lente: "no" });
    }

    function test_plus_without_chooser_opens_folder() {
        const s = abrir("Apariencia").item;
        mouseClick(miniaturas(s)[6]);
        compare(Quickshell.ejecutado, [["xdg-open", "/home/prueba/Pictures/Wallpapers"]]);
    }

    function test_plus_copies_and_chooses_the_copy() {
        caps({ chooser: "zenity" });
        const antes = Stub.procesos.length;
        const s = abrir("Apariencia").item;
        const nuevos = Stub.procesos.slice(antes);
        mouseClick(miniaturas(s)[6]);
        const selector = nuevos.find(p => p.command && p.command[0] === "zenity");
        verify(selector);
        selector.stdout.text = "/tmp/mio/foto.png\n";
        selector.exited(0, 0);
        const copia = copias().pop();
        compare(copia.command.slice(4), ["/home/prueba/Pictures/Wallpapers", "/tmp/mio/foto.png"]);
        verify(copia.running);
        // Se elige recién cuando terminó de copiar.
        compare(Config.c.fondoPropio, "");
        copia.stdout.text = archivos[1];
        copia.running = false;
        copia.exited(0, 0);
        compare(Config.c.fondoPropio, archivos[1]);
        compare(espia.count, 1);
    }

    function test_drop_takes_only_images() {
        const s = abrir("Apariencia").item;
        const thumbs = hijo(s, "miniaturas");
        const avisos = Notifs.count;
        thumbs.soltar(["file:///tmp/notas.txt"], 10, 10);
        compare(Notifs.count, avisos + 1);
        compare(Notifs.list[0].title, "No pude abrir la imagen");
        compare(Notifs.list[0].body, "Probá con un JPG, PNG o WebP, un GIF o un video corto");
        compare(Notifs.list[0].symbol, "broken_image");
        thumbs.soltar(["file:///tmp/mis%20fotos/r%C3%ADo.JPG"], 10, 10);
        const copia = copias().pop();
        compare(copia.command[5], "/tmp/mis fotos/río.JPG");
        copia.running = false;
        copia.exited(1, 0);
        compare(Notifs.count, avisos + 2);
        compare(Config.c.fondoPropio, "");
        // Videos cortos y GIF también.
        for (const nombre of ["mar.MP4", "humo.webm", "lluvia.mkv", "gato.gif"]) {
            thumbs.soltar(["file:///tmp/" + nombre], 10, 10);
            const c = copias().pop();
            compare(c.command[5], "/tmp/" + nombre);
            c.running = false;
            c.exited(1, 0);
        }
    }

    function test_color_origin() {
        const s = abrir("Apariencia").item;
        verify(hijo(s, "color-principal").visible);
        const muestras = hijo(s, "muestras");
        compare(muestras.seeds.length, 2);
        mouseClick(hijo(muestras, "color-1"));
        compare(Config.c.semilla, 1);
        verify(!hijo(s, "temas").visible);
        Config.set("fuente", "tema");
        verify(hijo(s, "temas").visible);
        verify(!hijo(s, "color-principal").visible);
        verify(!hijo(s, "motor").visible);
    }

    function test_matugen() {
        Config.set("motor", "matugen");
        const s = abrir("Apariencia").item;
        verify(!hijo(s, "color-principal").visible);
        const seg = hijo(s, "seg-motor");
        caps({ matugen: false });
        compare(hijo(s, "motor").desc, "Hace falta instalar matugen");
        // Elegido sin estar instalado: se puede volver a Smooty.
        verify(seg.enabled);
        mouseClick(hijo(seg, "opcion-smooty"));
        compare(Config.c.motor, "smooty");
        verify(!seg.enabled);
        mouseClick(hijo(seg, "opcion-matugen"));
        compare(Config.c.motor, "smooty");
        caps({ matugen: true });
        compare(hijo(s, "motor").desc, "");
        verify(seg.enabled);
    }

    function test_blur_unsupported() {
        const s = abrir("Apariencia").item;
        const fila = hijo(s, "desenfoque"), seg = hijo(s, "seg-desenfoque");
        verify(seg.enabled);
        compare(fila.desc, "");
        evento({ ev: "compositor", name: "sway" });
        verify(!seg.enabled);
        compare(fila.desc, "Sway no desenfoca.");
        evento({ ev: "compositor", name: "niri" });
        compare(fila.desc, "Niri todavía no desenfoca las capas.");
    }

    function test_other_wallpaper_programs() {
        const s = abrir("Apariencia").item;
        verify(!hijo(s, "otros").visible);
        caps({ others: ["swaybg"] });
        verify(hijo(s, "otros").visible);
        compare(hijo(s, "otros").label, "Hay otro programa de fondo corriendo: swaybg");
    }

    function test_movement_demo_opens_and_closes_dash() {
        const s = abrir("Movimiento").item;
        mouseClick(hijo(s, "probar"));
        compare(Panels.current, "dash");
        compare(Panels.shown.screen, "DP-1");
        wait(800);
        compare(Panels.current, "dash");
        tryCompare(Panels, "current", "", 1000);
    }

    function test_movement_demo_closes_when_section_goes() {
        const carga = abrir("Movimiento");
        mouseClick(hijo(carga.item, "probar"));
        compare(Panels.current, "dash");
        carga.source = "";
        tryCompare(Panels, "current", "", 200);
    }

    function test_reduced_motion() {
        const s = abrir("Movimiento").item;
        mouseClick(hijo(s, "calma"));
        compare(Config.c.calma, "si");
        verify(hijo(s, "calma").checked);
    }
}
