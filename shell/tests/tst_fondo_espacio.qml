import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../core/core.js" as K
import "../bar"
import "../background"
import "../wallpapers"

// Un fondo distinto por escritorio: asignarlos en Apariencia, el cambio al pasar de espacio
// (con el círculo desde su botón de la barra), cada monitor con el de su espacio activo, y la
// rotación, la Web y el selector, que cambian solo el del espacio actual.
TestCase {
    id: caso
    name: "FondoEspacio"
    when: windowShown
    width: 1000
    height: 2600
    visible: true

    readonly property string cian: String(Qt.resolvedUrl("fixtures/cian.png")).replace("file://", "")
    readonly property string magenta: String(Qt.resolvedUrl("fixtures/magenta.png")).replace("file://", "")
    readonly property string cuadrantes: String(Qt.resolvedUrl("fixtures/cuadrantes.png")).replace("file://", "")

    Tags {
        id: espacios
        x: 300
        y: 10
        output: "DP-1"
    }

    Component {
        id: fondo

        Fondo {
            width: 1000
            height: 600
        }
    }

    Component {
        id: seccion

        Loader {
            width: 800
        }
    }

    Component {
        id: rotacion

        Rotacion {}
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
    }

    function init() {
        Quickshell.screens = [{ name: "DP-1", width: 1920, height: 1080 }, { name: "HDMI-A-1", width: 2560, height: 1440 }];
        Ctl.locked = false;
        Config.setAll({ porEspacio: "no", fondosEspacio: {}, fondo: 0, fondoPropio: "", semilla: 0, espacios: 5, rotar: "no", rotado: 0, orden: "orden", carpeta: "", calma: "no", fuente: "wallpaper", lugar: "arriba" });
        Motion.still = true;
        evento({ ev: "compositor", name: "niri" });
        evento({ ev: "wallpapers", dir: "/home/prueba/Pictures/Wallpapers", files: [cian, magenta] });
        salidas(1, 1);
        Panels.close();
        Settings.screen = "DP-1";
        Settings.jump = "";
        Stub.proceso.escrito = [];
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

    function ws(active) {
        return [1, 2, 3, 4, 5].map(i => ({ id: "w" + i, index: i, name: String(i), active: i === active, occupied: false }));
    }

    // El espacio activo de DP-1 (con el foco, si `foco` no dice otra cosa) y el de HDMI-A-1.
    function salidas(dp, hdmi, foco) {
        evento({ ev: "workspaces", outputs: [{ output: "DP-1", focused: foco !== "HDMI-A-1", workspaces: ws(dp) }, { output: "HDMI-A-1", focused: foco === "HDMI-A-1", workspaces: ws(hdmi) }] });
    }

    function hijo(padre, nombre) {
        const it = findChild(padre, nombre);
        verify(it, nombre);
        return it;
    }

    function incluido(n) {
        return Core.fondosDir + n + ".jpg";
    }

    function puesto() {
        return K.wallpaperPath(Config.c, Core.fondosDir, Config.home);
    }

    // Prendido, con estos fondos por espacio; el de ahora es el del espacio 1 de DP-1.
    function prender(mapa) {
        Config.setAll({ porEspacio: "si", fondosEspacio: mapa });
        Motion.still = true;
    }

    function abrir() {
        const carga = createTemporaryObject(seccion, caso);
        carga.setSource(Qt.resolvedUrl("../settings/sections/Apariencia.qml"));
        verify(carga.item);
        wait(30);
        return carga.item;
    }

    function monitor(nombre) {
        const f = createTemporaryObject(fondo, caso, { screenName: nombre });
        verify(f);
        return f;
    }

    // Lo que dicen las insignias de una miniatura.
    function insignias(tile) {
        const fila = hijo(tile, "espacios");
        const out = [];
        for (let i = 0; i < fila.children.length; i++) {
            const c = fila.children[i];
            if (c.objectName.indexOf("insignia-") === 0 && c.visible)
                out.push(c.objectName.slice(9));
        }
        return out.join(",");
    }

    function test_turning_it_on_gives_each_workspace_a_wallpaper() {
        salidas(2, 1);
        Config.setAll({ fondo: 1 });
        Motion.still = true;
        const s = abrir();
        const fila = hijo(s, "mc-esc");
        compare(fila.label, "Un fondo distinto por escritorio");
        compare(fila.desc, "Todos los espacios usan el mismo");
        verify(!hijo(s, "chips-espacio").visible);
        verify(!hijo(s, "nota-espacio").visible);
        mouseClick(hijo(s, "sw-espacio"));
        compare(Config.c.porEspacio, "si");
        compare(fila.desc, "Al cambiar de espacio cambia el fondo");
        // El 2 (el actual) se queda con salar; los demás siguen Mis fondos desde ahí.
        compare(Config.c.fondosEspacio, { 1: "cordillera", 2: "salar", 3: "quebrada", 4: "noche", 5: cian });
        compare(puesto(), incluido("salar"));
        // Un chip por espacio de la barra, con el actual elegido.
        verify(hijo(s, "chips-espacio").visible);
        for (let i = 1; i <= 5; i++)
            compare(hijo(s, "chip-espacio-" + i).on, i === 2, String(i));
        verify(!findChild(s, "chip-espacio-6"));
        compare(hijo(s, "ayuda-espacio").text, "Elegí un espacio y tocá un fondo para dárselo. Estás en el 2.");
        // La rotación dice que cambia solo el del espacio actual.
        verify(hijo(s, "nota-espacio").visible);
        // Apagarlo conserva lo de cada espacio para la próxima.
        mouseClick(hijo(s, "sw-espacio"));
        compare(Config.c.porEspacio, "no");
        compare(Config.c.fondosEspacio[5], cian);
        verify(!hijo(s, "chips-espacio").visible);
    }

    function test_a_chip_and_a_thumbnail_assign_that_workspace() {
        prender({ 1: "cordillera", 2: "salar", 3: "cordillera" });
        const s = abrir();
        // Cada miniatura dice a qué espacios va.
        compare(insignias(hijo(s, "miniatura-0")), "1,3");
        compare(insignias(hijo(s, "miniatura-1")), "2");
        compare(insignias(hijo(s, "miniatura-2")), "");
        verify(hijo(s, "miniatura-0").chosen);
        mouseClick(hijo(s, "chip-espacio-3"));
        verify(hijo(s, "chip-espacio-3").on);
        verify(!hijo(s, "chip-espacio-1").on);
        // El elegido es el del espacio del chip; su número va resaltado.
        verify(hijo(s, "miniatura-0").chosen);
        verify(hijo(hijo(s, "miniatura-0"), "insignia-3").resaltada);
        verify(!hijo(hijo(s, "miniatura-0"), "insignia-1").resaltada);
        // Otro espacio: se le asigna sin tocar el de ahora.
        mouseClick(hijo(s, "miniatura-2"));
        compare(Config.c.fondosEspacio[3], "quebrada");
        compare(puesto(), incluido("cordillera"));
        compare(espia.count, 0);
        verify(hijo(s, "miniatura-2").chosen);
        verify(!hijo(s, "miniatura-0").chosen);
        compare(insignias(hijo(s, "miniatura-2")), "3");
        compare(insignias(hijo(s, "miniatura-0")), "1");
        // Una imagen de la carpeta, con su ruta.
        mouseClick(hijo(s, "miniatura-5"));
        compare(Config.c.fondosEspacio[3], magenta);
        // El espacio actual: se pone, con el círculo desde la miniatura.
        mouseClick(hijo(s, "chip-espacio-1"));
        mouseClick(hijo(s, "miniatura-1"));
        compare(puesto(), incluido("salar"));
        compare(Config.c.fondosEspacio[1], "salar");
        compare(espia.count, 1);
        compare(Config.c.fondosEspacio[3], magenta);
    }

    function test_the_chosen_chip_follows_the_current_workspace() {
        prender({ 1: "cordillera", 2: "salar" });
        const s = abrir();
        verify(hijo(s, "chip-espacio-1").on);
        salidas(4, 1);
        verify(hijo(s, "chip-espacio-4").on);
        compare(hijo(s, "ayuda-espacio").text, "Elegí un espacio y tocá un fondo para dárselo. Estás en el 4.");
    }

    function test_switching_workspace_grows_from_its_button() {
        prender({ 1: "cordillera", 2: cian, 3: "noche" });
        const f = monitor("DP-1");
        compare(f.espacio, 1);
        tryCompare(f.reveal, "shownReady", true);
        compare(f.reveal.path, incluido("cordillera"));
        waitForRendering(espacios);
        salidas(2, 1);
        compare(f.espacio, 2);
        compare(f.reveal.path, cian);
        // El círculo sale del botón del espacio 2 en la barra.
        const b = hijo(espacios, "espacio1");
        const centro = b.mapToItem(null, b.width / 2, b.height / 2);
        compare(f.origin.x, centro.x);
        compare(f.origin.y, centro.y);
        // Los colores siguen al fondo del espacio en el que estás; la cuenta de la rotación, no.
        compare(puesto(), cian);
        compare(espia.count, 0);
        salidas(3, 1);
        compare(f.reveal.path, incluido("noche"));
        const c = hijo(espacios, "espacio2");
        compare(f.origin.x, c.mapToItem(null, c.width / 2, c.height / 2).x);
        compare(Config.c.fondo, 3);
        compare(Config.c.fondoPropio, "");
        // Lo que tenía cada uno queda como estaba.
        compare(Config.c.fondosEspacio, { 1: "cordillera", 2: cian, 3: "noche" });
    }

    function test_without_the_workspaces_island_it_grows_from_the_bar_edge() {
        prender({ 1: "cordillera", 2: cian });
        const f = monitor("HDMI-A-1");
        salidas(1, 2, "HDMI-A-1");
        compare(f.reveal.path, cian);
        compare(f.origin.x, 500);
        compare(f.origin.y, 0);
        Config.set("lugar", "abajo");
        Motion.still = true;
        salidas(1, 1, "HDMI-A-1");
        compare(f.origin.y, 600);
    }

    function test_each_monitor_shows_its_active_workspace() {
        prender({ 1: "cordillera", 2: cian, 3: magenta });
        const dp = monitor("DP-1"), hdmi = monitor("HDMI-A-1");
        salidas(1, 2);
        compare(dp.reveal.path, incluido("cordillera"));
        compare(hdmi.reveal.path, cian);
        // El que no tiene el foco cambia solo el suyo: los colores siguen al del foco.
        salidas(1, 3);
        compare(hdmi.reveal.path, magenta);
        compare(dp.reveal.path, incluido("cordillera"));
        compare(puesto(), incluido("cordillera"));
        // El foco pasa al otro monitor: los colores pasan a su espacio.
        salidas(1, 3, "HDMI-A-1");
        compare(puesto(), magenta);
        compare(dp.reveal.path, incluido("cordillera"));
    }

    function test_turned_off_every_workspace_shows_the_same() {
        Config.setAll({ fondosEspacio: { 1: "cordillera", 2: cian }, fondo: 1 });
        Motion.still = true;
        const f = monitor("DP-1");
        salidas(2, 1);
        compare(f.reveal.path, incluido("salar"));
        compare(puesto(), incluido("salar"));
        compare(Config.c.fondosEspacio, { 1: "cordillera", 2: cian });
    }

    function test_rotation_changes_only_the_current_workspace() {
        prender({ 1: "cordillera", 2: "salar" });
        salidas(2, 1);
        compare(puesto(), incluido("salar"));
        Config.setAll({ rotar: "si", rotado: Date.now() });
        Motion.still = true;
        const r = createTemporaryObject(rotacion, caso);
        verify(r);
        espia.clear();
        Ctl.nextWall();
        // En orden, el que sigue a salar.
        compare(puesto(), incluido("quebrada"));
        compare(Config.c.fondosEspacio, { 1: "cordillera", 2: "quebrada" });
        // El círculo, solo en el monitor del espacio que cambió.
        compare(espia.count, 1);
        compare(espia.signalArguments[0][0], "DP-1");
    }

    function test_an_unassigned_workspace_keeps_the_wallpaper_it_found() {
        prender({ 1: "cordillera", 2: "salar" });
        const f = monitor("DP-1");
        salidas(3, 1);
        // Al entrar a uno sin fondo se le da el de ahora, y es el suyo desde entonces.
        compare(Config.c.fondosEspacio, { 1: "cordillera", 2: "salar", 3: "cordillera" });
        salidas(2, 1);
        compare(puesto(), incluido("salar"));
        salidas(3, 1);
        compare(puesto(), incluido("cordillera"));
        compare(f.reveal.path, incluido("cordillera"));
        // También uno más allá de los de la barra.
        salidas(2, 1);
        evento({ ev: "workspaces", outputs: [{ output: "DP-1", focused: true, workspaces: ws(0).concat([{ id: "w7", index: 7, name: "7", active: true, occupied: false }]) }] });
        compare(Config.c.fondosEspacio[7], "salar");
        compare(f.reveal.path, incluido("salar"));
    }

    function test_switching_workspace_keeps_the_rotation_bag() {
        prender({ 1: "cordillera", 2: "salar" });
        Config.setAll({ rotar: "si", rotado: Date.now(), orden: "azar" });
        Motion.still = true;
        const r = createTemporaryObject(rotacion, caso);
        verify(r);
        wait(30);
        r._mazo = [incluido("salar"), incluido("noche"), cian];
        // El de otro espacio que aparece al pasar a él no cuenta como visto.
        salidas(2, 1);
        compare(puesto(), incluido("salar"));
        compare(r._mazo, [incluido("salar"), incluido("noche"), cian]);
        // Uno elegido a mano, sí.
        Config.setAll({ fondo: 3, semilla: 0 });
        Motion.still = true;
        compare(r._mazo, [incluido("salar"), cian]);
    }

    function test_restablecer_turns_it_off_and_forgets_them() {
        prender({ 1: "cordillera", 2: "salar" });
        const carga = createTemporaryObject(seccion, caso);
        carga.setSource(Qt.resolvedUrl("../settings/sections/Sistema.qml"));
        verify(carga.item);
        wait(30);
        mouseClick(hijo(carga.item, "restablecer"));
        compare(Config.c.porEspacio, "no");
        compare(Config.c.fondosEspacio, {});
    }

    function test_web_and_selector_go_to_the_current_workspace() {
        prender({ 1: "cordillera", 2: "salar" });
        salidas(2, 1);
        Core.webPick({ source: "wallhaven", id: "k7", thumb: "", full: "https://w.wallhaven.cc/full/k7.png", w: 3840, h: 2160, ext: "png" }, cuadrantes, "DP-1", Qt.point(10, 10), null);
        compare(puesto(), cuadrantes);
        compare(Config.c.fondosEspacio, { 1: "cordillera", 2: cuadrantes });
        Panels.toggle("fondos", "DP-1");
        const s = createTemporaryObject(selector, caso);
        verify(s);
        s.panel = { close: () => Panels.close() };
        s.choose(incluido("noche"));
        s.use();
        compare(Config.c.fondosEspacio, { 1: "cordillera", 2: "noche" });
        compare(puesto(), incluido("noche"));
    }

    function test_search_jumps_to_the_switch() {
        Settings.jump = "mc-web";
        const s = abrir();
        compare(s.pestana, "web");
        Settings.jump = "mc-esc";
        compare(s.pestana, "mis");
        Settings.jump = "mc-fav";
        compare(s.pestana, "web");
        Settings.jump = "";
    }
}
