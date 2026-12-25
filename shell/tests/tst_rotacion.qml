import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../core/core.js" as K
import "../core/rotacion.js" as R
import "../wallpapers"

// La rotación automática de fondos: cuándo cambia, qué pone y sus controles en Apariencia, en el
// selector y en Restablecer.
TestCase {
    id: caso
    name: "Rotacion"
    when: windowShown
    width: 1000
    height: 2600
    visible: true

    readonly property real minuto: 60000
    // Tres imágenes que existen, como si fueran de la carpeta: así las miniaturas cargan sin avisos.
    readonly property var archivos: ["cian.png", "magenta.png", "cuadrantes.png"].map(n => Qt.resolvedUrl("fixtures/" + n).toString().replace("file://", ""))
    // Los incluidos en Smooty.
    readonly property var incluidos: K.FONDOS.map(n => Core.fondosDir + n + ".jpg")

    Component {
        id: rotacion

        Rotacion {}
    }

    Component {
        id: seccion

        Loader {
            width: 800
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
    }

    function init() {
        Quickshell.screens = [{ name: "DP-1", width: 1920, height: 1080 }];
        Ctl.locked = false;
        Config.setAll({ rotar: "no", cada: "60", orden: "azar", rotado: 0, fondo: 0, fondoPropio: "", semilla: 0, carpeta: "", calma: "no", fuente: "wallpaper" });
        Motion.still = true;
        evento({ ev: "wallpapers", dir: "/home/prueba/Pictures/Wallpapers", files: archivos });
        Settings.screen = "DP-1";
        Panels.close();
        Stub.proceso.escrito = [];
        espia.clear();
    }

    function cleanup() {
        Panels.close();
        Core.endPreview();
        Ctl.locked = false;
        Motion.still = false;
    }

    function evento(ev) {
        Stub.proceso.stdout.read(JSON.stringify(ev));
    }

    function pedidos(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function hijo(padre, nombre) {
        const it = findChild(padre, nombre);
        verify(it, nombre);
        return it;
    }

    // Prende la rotación como si el último cambio hubiera sido hace `hace` ms.
    function prender(cambios, hace) {
        Config.setAll(Object.assign({ rotar: "si", rotado: Date.now() - hace }, cambios));
        Motion.still = true;
    }

    function rotar() {
        const r = createTemporaryObject(rotacion, caso);
        verify(r);
        return r;
    }

    function abrir(nombre) {
        const carga = createTemporaryObject(seccion, caso);
        carga.setSource(Qt.resolvedUrl("../settings/sections/" + nombre + ".qml"));
        verify(carga.item, nombre);
        wait(30);
        return carga.item;
    }

    function origen(i) {
        const a = espia.signalArguments[i];
        return [a[0], a[1], a[2]];
    }

    // El fondo que está puesto.
    function puesto() {
        return K.wallpaperPath(Config.c, Core.fondosDir, Config.home);
    }

    function cerca(t) {
        verify(Math.abs(t - Date.now()) < 2000, String(t));
    }

    function test_turning_on_schedules_the_next_change() {
        const r = rotar();
        wait(50);
        verify(!r.programada);
        compare(pedidos("watch"), []);
        Config.setAll(R.toggle(Config.c, Date.now()));
        Motion.still = true;
        tryVerify(() => r.programada, 1000);
        cerca(Config.c.rotado);
        compare(r.due, Config.c.rotado + 60 * minuto);
        verify(r.intervalo > 0 && r.intervalo <= minuto, String(r.intervalo));
        // Mira la carpeta, para sumar los que lleguen.
        compare(pedidos("watch"), [{ cmd: "watch", source: "wallpapers" }]);
        compare(pedidos("wallpaper_dir"), [{ cmd: "wallpaper_dir", path: "" }]);
        wait(100);
        compare(espia.count, 0);
        compare(Config.c.fondoPropio, "");
        Config.setAll(R.toggle(Config.c, Date.now()));
        Motion.still = true;
        tryVerify(() => !r.programada, 1000);
        compare(pedidos("unwatch"), [{ cmd: "unwatch", source: "wallpapers" }]);
    }

    function test_applies_when_due_from_the_centre_of_each_screen() {
        Quickshell.screens = [{ name: "DP-1", width: 1920, height: 1080 }, { name: "HDMI-A-1", width: 2560, height: 1440 }];
        prender({ cada: "15", orden: "orden", fondoPropio: archivos[0], semilla: 1 }, 15 * minuto - 400);
        const r = rotar();
        wait(100);
        compare(espia.count, 0);
        compare(Config.c.fondoPropio, archivos[0]);
        tryCompare(espia, "count", 2, 3000);
        compare(origen(0), ["DP-1", 960, 540]);
        compare(origen(1), ["HDMI-A-1", 1280, 720]);
        compare(Config.c.fondoPropio, archivos[1]);
        compare(Config.c.semilla, 0);
        cerca(Config.c.rotado);
        tryVerify(() => r.programada, 1000);
        compare(r.due, Config.c.rotado + 15 * minuto);
    }

    function test_in_order_like_mis_fondos() {
        // Primero los incluidos en Smooty, después los de la carpeta, y da la vuelta.
        prender({ orden: "orden" }, 61 * minuto);
        rotar();
        tryCompare(espia, "count", 1, 2000);
        compare(Config.c.fondo, 1);
        compare(Config.c.fondoPropio, "");
        compare(puesto(), incluidos[1]);
        Config.setAll({ fondo: 3, semilla: 1 });
        Motion.still = true;
        Ctl.nextWall();
        compare(Config.c.fondoPropio, archivos[0]);
        compare(Config.c.semilla, 0);
        Config.set("fondoPropio", archivos[2]);
        Motion.still = true;
        Ctl.nextWall();
        compare(Config.c.fondoPropio, "");
        compare(Config.c.fondo, 0);
    }

    function test_at_random_shows_all_before_repeating() {
        prender({}, minuto);
        rotar();
        wait(50);
        // Desde el primero incluido: los otros seis, sin repetir.
        const vistos = [];
        for (let i = 0; i < 6; i++) {
            const antes = puesto();
            Ctl.nextWall();
            verify(puesto() !== antes);
            vistos.push(puesto());
        }
        compare(vistos.slice().sort(), incluidos.slice(1).concat(archivos).sort());
        compare(espia.count, 6);
    }

    function test_locked_waits_until_unlocked() {
        Ctl.locked = true;
        prender({ orden: "orden", fondoPropio: archivos[0] }, 61 * minuto);
        const r = rotar();
        wait(300);
        compare(espia.count, 0);
        compare(Config.c.fondoPropio, archivos[0]);
        // Siguiente tampoco cambia con la sesión bloqueada.
        Ctl.nextWall();
        compare(espia.count, 0);
        Ctl.locked = false;
        tryCompare(espia, "count", 1, 2000);
        compare(Config.c.fondoPropio, archivos[1]);
        cerca(Config.c.rotado);
        tryVerify(() => r.programada, 1000);
    }

    function test_unlocked_before_it_is_due_does_not_change() {
        Ctl.locked = true;
        prender({}, 10 * minuto);
        const r = rotar();
        Ctl.locked = false;
        wait(500);
        compare(espia.count, 0);
        tryVerify(() => r.programada, 1000);
    }

    function test_at_startup_with_the_time_past_changes_once() {
        prender({ orden: "orden", fondoPropio: archivos[1] }, 5 * 60 * minuto);
        const r = rotar();
        tryCompare(espia, "count", 1, 2000);
        wait(400);
        compare(espia.count, 1);
        compare(Config.c.fondoPropio, archivos[2]);
        compare(r.due, Config.c.rotado + 60 * minuto);
    }

    function test_waits_for_the_folder_list() {
        // Hasta que el núcleo diga qué hay en la carpeta no se sabe con qué fondos contar.
        evento({ ev: "wallpapers", dir: "", files: [] });
        prender({ orden: "orden", fondoPropio: archivos[0] }, 61 * minuto);
        const r = rotar();
        wait(200);
        Ctl.nextWall();
        compare(espia.count, 0);
        verify(!r.programada);
        evento({ ev: "wallpapers", dir: "/home/prueba/Pictures/Wallpapers", files: archivos });
        tryCompare(espia, "count", 1, 2000);
        compare(Config.c.fondoPropio, archivos[1]);
    }

    function test_empty_folder_uses_the_included_ones() {
        evento({ ev: "wallpapers", dir: "/home/prueba/Pictures/Wallpapers", files: [] });
        prender({ orden: "orden" }, 61 * minuto);
        rotar();
        tryCompare(espia, "count", 1, 2000);
        compare(puesto(), incluidos[1]);
        const s = abrir("Apariencia");
        compare(hijo(s, "estado-rotacion").text, "Próximo cambio en 1 h.");
        verify(hijo(s, "nota-rotacion").text.indexOf("Usa tus 4 fondos.") === 0);
    }

    function test_hand_pick_restarts_the_count() {
        prender({}, 50 * minuto);
        const r = rotar();
        wait(50);
        Ctl.wallFrom("DP-1", 10, 10);
        cerca(Config.c.rotado);
        compare(r.due, Config.c.rotado + 60 * minuto);
        compare(espia.count, 1);
        // Apagada no la toca.
        Config.setAll({ rotar: "no", rotado: 5 });
        Motion.still = true;
        Ctl.wallFrom("DP-1", 10, 10);
        compare(Config.c.rotado, 5);
    }

    function test_thumbs_next_and_cada_in_apariencia() {
        prender({ orden: "orden", fondoPropio: archivos[0] }, 50 * minuto);
        rotar();
        const s = abrir("Apariencia");
        const grupo = hijo(s, "mc-rot");
        verify(grupo.visible);
        compare(hijo(s, "estado-rotacion").text, "Próximo cambio en 10 min.");
        compare(hijo(s, "nota-rotacion").text, "Usa tus 7 fondos. Los que bajes de Wallhaven se suman solos. Mientras la pantalla está bloqueada no cambia, y elegir uno a mano reinicia la cuenta.");
        // Siguiente: el que sigue, desde el centro, y la cuenta de nuevo.
        mouseClick(hijo(grupo, "siguiente"));
        compare(espia.count, 1);
        compare(origen(0), ["DP-1", 960, 540]);
        compare(Config.c.fondoPropio, archivos[1]);
        cerca(Config.c.rotado);
        tryCompare(hijo(s, "estado-rotacion"), "text", "Próximo cambio en 1 h.", 2000);
        // Cambiar "Cada" también.
        Config.set("rotado", Date.now() - 20 * minuto);
        Motion.still = true;
        mouseClick(hijo(grupo, "opcion-15"));
        compare(Config.c.cada, "15");
        cerca(Config.c.rotado);
        tryCompare(hijo(s, "estado-rotacion"), "text", "Próximo cambio en 15 min.", 2000);
        mouseClick(hijo(grupo, "opcion-orden"));
        compare(Config.c.orden, "orden");
        compare(hijo(grupo, "orden").desc, "Como están en la carpeta");
        mouseClick(hijo(grupo, "opcion-azar"));
        compare(hijo(grupo, "orden").desc, "No repite ninguno hasta mostrarlos todos");
        // Una miniatura elegida a mano.
        Config.set("rotado", Date.now() - 20 * minuto);
        Motion.still = true;
        const grilla = hijo(s, "grilla");
        mouseClick(hijo(grilla, "miniatura-6"));
        compare(Config.c.fondoPropio, archivos[2]);
        cerca(Config.c.rotado);
    }

    function test_rows_disabled_when_off() {
        const s = abrir("Apariencia");
        const grupo = hijo(s, "mc-rot");
        compare(hijo(s, "estado-rotacion").text, "Apagada.");
        for (const n of ["seg-cada", "seg-orden", "siguiente"])
            verify(!hijo(grupo, n).enabled, n);
        // Las filas enteras se atenúan (el texto también), menos la del interruptor.
        for (const n of ["fila-cada", "orden", "fila-siguiente"]) {
            fuzzyCompare(hijo(hijo(grupo, n), "texto").opacity, .45, .01);
            verify(!hijo(grupo, n).enabled, n);
        }
        compare(hijo(hijo(grupo, "fila-rotar"), "texto").opacity, 1);
        verify(hijo(grupo, "sw-rotar").enabled);
        verify(!hijo(grupo, "sw-rotar").checked);
        mouseClick(hijo(grupo, "sw-rotar"));
        compare(Config.c.rotar, "si");
        cerca(Config.c.rotado);
        verify(hijo(grupo, "sw-rotar").checked);
        for (const n of ["seg-cada", "seg-orden", "siguiente"])
            verify(hijo(grupo, n).enabled, n);
        for (const n of ["fila-cada", "orden", "fila-siguiente"])
            compare(hijo(hijo(grupo, n), "texto").opacity, 1);
        compare(hijo(s, "estado-rotacion").text, "Próximo cambio en 1 h.");
        // Siguiente apagada no hace nada.
        Config.set("rotar", "no");
        Motion.still = true;
        mouseClick(hijo(grupo, "siguiente"));
        compare(espia.count, 0);
    }

    function test_chip_in_apariencia() {
        const s = abrir("Apariencia");
        const chip = hijo(s, "rotacion");
        verify(chip.visible);
        compare(chip.text, "Rotación");
        verify(!chip.on);
        mouseClick(chip);
        compare(Config.c.rotar, "si");
        cerca(Config.c.rotado);
        verify(chip.on);
        compare(chip.text, "Cada 1 h");
        Config.set("cada", "dia");
        Motion.still = true;
        compare(chip.text, "Una vez por día");
        // También en la pestaña Web, donde no está el grupo.
        s.pestana = "web";
        verify(chip.visible);
        verify(!hijo(s, "mc-rot").visible);
        mouseClick(chip);
        compare(Config.c.rotar, "no");
        compare(chip.text, "Rotación");
    }

    function test_search_goes_to_the_group() {
        const s = abrir("Apariencia");
        s.pestana = "web";
        Settings.jump = "mc-rot";
        compare(s.pestana, "mis");
        Settings.jump = "";
    }

    function test_chip_in_selector() {
        Panels.toggle("fondos", "DP-1");
        const v = createTemporaryObject(selector, caso);
        verify(v);
        wait(30);
        const chip = hijo(v, "rotacion");
        compare(chip.text, "Rotación");
        mouseClick(chip);
        compare(Config.c.rotar, "si");
        compare(chip.text, "Cada 1 h");
        // También en la Web.
        v.pick("web");
        verify(chip.visible);
        mouseClick(chip);
        compare(Config.c.rotar, "no");
    }

    function test_restablecer_turns_it_off() {
        prender({ cada: "15", orden: "orden" }, minuto);
        const s = abrir("Sistema");
        mouseClick(hijo(s, "restablecer"));
        compare(Config.c.rotar, "no");
        compare(Config.c.cada, "60");
        compare(Config.c.orden, "azar");
    }

    function test_chip_spins_once_per_change() {
        prender({ orden: "orden" }, 10 * minuto);
        rotar();
        const s = abrir("Apariencia");
        const chip = hijo(s, "rotacion");
        Motion.still = false;
        Ctl.nextWall();
        verify(chip.girando);
        tryVerify(() => !chip.girando, 2000);
        // Elegir uno a mano no la hace girar.
        Ctl.wallFrom("DP-1", 1, 1);
        verify(!chip.girando);
        // Con movimiento reducido, nunca (lo pone la configuración: cada cambio la vuelve a leer).
        Config.set("calma", "si");
        Ctl.nextWall();
        verify(!chip.girando);
    }

    // Un fondo de la web que se tocó y todavía baja gana: la rotación no lo pisa.
    function test_a_pending_web_pick_wins() {
        prender({ orden: "orden", fondoPropio: archivos[0] }, 50 * minuto);
        const r = rotar();
        wait(50);
        const bajado = Qt.resolvedUrl("fixtures/wallhaven-k7.png").toString().replace("file://", "");
        Core.webPick({ source: "wallhaven", id: "rot1", full: "https://wallhaven.cc/rot1.png", ext: "png" }, "", "DP-1", null, null);
        verify(Core.webPending);
        // Tocar uno de la web empieza la cuenta de nuevo, como elegirlo a mano.
        cerca(Config.c.rotado);
        // Y aunque toque cambiar mientras baja, espera.
        Config.set("rotado", Date.now() - 61 * minuto);
        Motion.still = true;
        wait(300);
        Ctl.nextWall();
        compare(espia.count, 0);
        compare(Config.c.fondoPropio, archivos[0]);
        evento({ ev: "web_download", source: "wallhaven", id: "rot1", state: "listo", progress: 1, path: bajado, msg: "" });
        verify(!Core.webPending);
        compare(Config.c.fondoPropio, bajado);
        compare(espia.count, 1);
        cerca(Config.c.rotado);
        wait(300);
        compare(Config.c.fondoPropio, bajado);
        compare(espia.count, 1);
        tryVerify(() => r.programada, 1000);
    }

    // Si la bajada falla, la rotación vuelve a mirar si toca.
    function test_rechecks_after_a_failed_web_pick() {
        prender({ orden: "orden", fondoPropio: archivos[0] }, 50 * minuto);
        rotar();
        wait(50);
        Core.webPick({ source: "wallhaven", id: "rot2", full: "https://wallhaven.cc/rot2.png", ext: "png" }, "", "DP-1", null, null);
        Config.set("rotado", Date.now() - 61 * minuto);
        Motion.still = true;
        wait(200);
        compare(espia.count, 0);
        evento({ ev: "web_download", source: "wallhaven", id: "rot2", state: "error", progress: 0, path: "", msg: "se cortó" });
        tryCompare(espia, "count", 1, 2000);
        compare(Config.c.fondoPropio, archivos[1]);
    }

    function test_a_future_last_change_is_now() {
        prender({}, -5 * 60 * minuto);
        const r = rotar();
        tryVerify(() => Math.abs(Config.c.rotado - Date.now()) < 2000, 1000);
        compare(espia.count, 0);
        tryVerify(() => r.programada, 1000);
    }

    function test_waits_while_the_selector_is_open() {
        prender({ orden: "orden", fondoPropio: archivos[0] }, 61 * minuto);
        Panels.toggle("fondos", "DP-1");
        compare(Panels.current, "fondos");
        rotar();
        wait(300);
        Ctl.nextWall();
        compare(espia.count, 0);
        Panels.close();
        tryCompare(espia, "count", 1, 2000);
        compare(Config.c.fondoPropio, archivos[1]);
    }

    function test_current_one_deleted_from_the_folder() {
        prender({ orden: "orden", fondoPropio: archivos[1] }, 10 * minuto);
        const r = rotar();
        evento({ ev: "wallpapers", dir: "/home/prueba/Pictures/Wallpapers", files: [archivos[0], archivos[2]] });
        // En orden, sin saber dónde estaba, empieza por el primero.
        Ctl.nextWall();
        compare(puesto(), incluidos[0]);
        // Al azar, el borrado no vuelve.
        Config.set("orden", "azar");
        Motion.still = true;
        for (let i = 0; i < 12; i++) {
            Ctl.nextWall();
            verify(puesto() !== archivos[1]);
        }
        verify(r);
    }
}
