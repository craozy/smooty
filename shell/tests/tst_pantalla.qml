import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../settings"
import "../../core/tests/fixtures/display/juego.js" as J

// Ajustes → Pantalla, dentro de la ventana de verdad: las opciones de cada monitor, la barra de
// "¿Se ve bien?" (la vuelta atrás la hace el núcleo) y la luz.
TestCase {
    id: caso
    name: "Pantalla"
    when: windowShown
    width: 2560
    height: 1440
    visible: true

    // Una barra de mentira: la isla de Ajustes arriba a la derecha.
    Item {
        id: barra
        property var screen: ({ name: "DP-1" })

        function islands() {
            return [{ sel: "#p-set", zone: 2, island: isla }];
        }
    }

    Item {
        id: isla
        x: 2400
        y: 10
        width: 40
        height: 40
    }

    SettingsHost {
        id: host
        width: 2560
        height: 1440
        bar: barra
    }

    function mode(width, height, hz) {
        return { width: width, height: height, hz: hz };
    }

    function dell(cambios) {
        return Object.assign({
            name: "DP-1",
            desc: "Dell U2723QE",
            modes: [mode(3840, 2160, 60), mode(2560, 1440, 143.97), mode(2560, 1440, 60), mode(1920, 1200, 60), mode(1920, 1080, 120), mode(1920, 1080, 60)],
            mode: mode(2560, 1440, 143.97),
            scale: 1,
            transform: 0,
            vrr: "no",
            x: 0,
            y: 0
        }, cambios || {});
    }

    function tele() {
        return {
            name: "HDMI-A-1",
            desc: "LG TV",
            modes: [mode(1920, 1080, 60), mode(1280, 720, 60)],
            mode: mode(1920, 1080, 60),
            scale: 1,
            transform: 0,
            vrr: "no",
            x: 2560,
            y: 0
        };
    }

    function evento(obj) {
        Stub.proceso.stdout.read(JSON.stringify(obj));
    }

    function pantalla(outputs, pending) {
        evento({ ev: "display", outputs: outputs, pending: pending || "" });
    }

    function pedidos(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => !cmd || p.cmd === cmd);
    }

    function seccion() {
        const s = findChild(host, "seccion");
        verify(s);
        tryVerify(() => s.item !== null, 2000, "se cargó la sección");
        return s.item;
    }

    function hijo(nombre, desde) {
        const it = findChild(desde || host, nombre);
        verify(it, nombre);
        return it;
    }

    function abrir() {
        Settings.open("pantalla", "DP-1");
        const s = seccion();
        waitForRendering(s);
        return s;
    }

    // Las Column se acomodan en el próximo cuadro: justo después de un evento, todavía no.
    // Primero las de adentro, que cambian lo que miden las de afuera.
    function acomodar(item) {
        for (let i = 0; i < item.children.length; i++)
            acomodar(item.children[i]);
        if (typeof item.forceLayout === "function")
            item.forceLayout();
    }

    // Corre el cuerpo de la ventana hasta que `item` quede en el medio (puede estar tapado por
    // la barra de "¿Se ve bien?").
    function mostrar(item) {
        acomodar(seccion());
        const cuerpo = hijo("cuerpo");
        const y = item.mapToItem(cuerpo.contentItem, 0, 0).y;
        cuerpo.contentY = Math.max(0, Math.min(y - cuerpo.height / 2, cuerpo.contentHeight - cuerpo.height));
    }

    // Toca la opción `valor` de los botones segmentados `seg`.
    function elegir(seg, valor) {
        const op = hijo("opcion-" + valor, hijo(seg));
        mostrar(op);
        mouseClick(op, op.width / 2, op.height / 2);
    }

    function initTestCase() {
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        compare(Config.em, 16);
        evento({ ev: "compositor", name: "hyprland" });
    }

    function init() {
        // Sin animaciones (Config manda en Motion.still).
        Config.set("calma", "si");
        Settings.close();
        // La sección de la prueba anterior se va del todo (con su `unwatch`).
        tryCompare(host, "visibleHere", false);
        Settings.max = false;
        Settings.moved = false;
        Config.set("pantallas", {});
        Config.set("city", "");
        Config.set("hor", "manual");
        Config.set("generar", "");
        Config.set("night", 0);
        pantalla([], "");
        Stub.proceso.escrito = [];
    }

    function cleanup() {
        Settings.close();
        Config.set("calma", "no");
    }

    function test_queries_on_open() {
        abrir();
        compare(pedidos("display_query"), [{ cmd: "display_query" }]);
        // El brillo se mira solo mientras la sección está abierta.
        compare(pedidos("watch"), [{ cmd: "watch", source: "brightness" }]);
        Settings.close();
        tryVerify(() => pedidos("unwatch").length === 1);
        compare(pedidos("unwatch"), [{ cmd: "unwatch", source: "brightness" }]);
    }

    function test_monitor_row_with_two() {
        const s = abrir();
        pantalla([dell()]);
        verify(!hijo("fila-monitor").visible);
        compare(hijo("mon-nombre").text, "DP-1");
        pantalla([dell(), tele()]);
        verify(hijo("fila-monitor").visible);
        // El de entrada es el del monitor donde está la ventana.
        compare(s.elegido, "DP-1");
        elegir("monitor", "HDMI-A-1");
        compare(s.elegido, "HDMI-A-1");
        compare(hijo("mon-nombre").text, "HDMI-A-1");
        compare(hijo("resolucion").current, "1920x1080");
        compare(hijo("frecuencia").current, 60);
        // Elegir otro monitor no le cambia nada.
        compare(pedidos("set_display"), []);
    }

    function test_pick_1920_sends_highest_rate() {
        abrir();
        pantalla([dell()]);
        const res = hijo("resolucion");
        compare(res.options.map(o => o[1]), ["3840 × 2160", "2560 × 1440", "1920 × 1200", "1920 × 1080"]);
        compare(hijo("frecuencia").options, [[60, "60 Hz"], [143.97, "144 Hz"]]);
        mostrar(res);
        mouseClick(res, res.width / 2, res.height / 2);
        const fila = hijo("fila-3", findChild(host, "ventana").overlay);
        mouseClick(fila, fila.width / 2, fila.height / 2);
        compare(pedidos("set_display"), [{
            cmd: "set_display",
            output: "DP-1",
            mode: { width: 1920, height: 1080, hz: 120, scale: 1, transform: 0, vrr: "no" }
        }]);
    }

    function test_each_option_sends_set_display() {
        abrir();
        pantalla([dell()]);
        const pedido = c => ({ cmd: "set_display", output: "DP-1", mode: Object.assign({ width: 2560, height: 1440, hz: 143.97, scale: 1, transform: 0, vrr: "no" }, c) });
        // Cada respuesta del núcleo trae lo aplicado.
        elegir("frecuencia", 60);
        compare(hijo("frecuencia").current, 60);
        pantalla([dell({ mode: mode(2560, 1440, 60) })], "DP-1");
        elegir("escala", 150);
        pantalla([dell({ mode: mode(2560, 1440, 60), scale: 1.5 })], "DP-1");
        elegir("rotacion", 90);
        pantalla([dell({ mode: mode(2560, 1440, 60), scale: 1.5, transform: 90 })], "DP-1");
        elegir("vrr", "juego");
        compare(pedidos("set_display"), [
            pedido({ hz: 60 }),
            pedido({ hz: 60, scale: 1.5 }),
            pedido({ hz: 60, scale: 1.5, transform: 90 }),
            pedido({ hz: 60, scale: 1.5, transform: 90, vrr: "juego" })
        ]);
        // Sin respuesta del núcleo todavía (Hyprland tarda), el próximo cambio sale de lo
        // pedido, no de lo anterior.
        pantalla([dell()], "");
        Stub.proceso.escrito = [];
        elegir("escala", 125);
        compare(hijo("escala").current, 125);
        elegir("rotacion", 180);
        compare(pedidos("set_display"), [pedido({ scale: 1.25 }), pedido({ scale: 1.25, transform: 180 })]);
        // Lo que ya está no se vuelve a aplicar (no arranca otra cuenta).
        pantalla([dell()], "");
        Stub.proceso.escrito = [];
        elegir("escala", 100);
        elegir("frecuencia", 143.97);
        elegir("vrr", "no");
        compare(pedidos("set_display"), []);
    }

    function test_vrr_note_in_sway() {
        abrir();
        pantalla([dell()]);
        compare(hijo("fila-vrr").desc, "Evita cortes en juegos");
        evento({ ev: "compositor", name: "sway" });
        compare(hijo("fila-vrr").desc, "Evita cortes en juegos. En Sway, Pantalla completa es lo mismo que Siempre.");
        evento({ ev: "compositor", name: "hyprland" });
    }

    // La barra cuenta hacia atrás y al llegar a 0 la shell no manda nada: vuelve atrás el
    // núcleo, y al avisarlo la barra se va. "Conservar" después de que el núcleo volvió no
    // guarda nada.
    function test_keep_bar_counts_and_reverts() {
        abrir();
        pantalla([dell()]);
        const keep = hijo("keep");
        verify(!keep.visible);
        elegir("escala", 150);
        compare(pedidos("set_display").length, 1);
        pantalla([dell({ scale: 1.5 })], "DP-1");
        verify(keep.visible);
        compare(keep.n, 15);
        wait(2100);
        compare(keep.n, 13);
        // El resto de la cuenta, de una.
        keep.n = 1;
        tryCompare(keep, "n", 0, 1500);
        wait(1100);
        compare(keep.n, 0);
        compare(pedidos("revert_display"), []);
        compare(pedidos("confirm_display"), []);
        // Se toca "Conservar" justo cuando el núcleo ya volvió atrás.
        mouseClick(hijo("conservar"));
        compare(pedidos("confirm_display"), [{ cmd: "confirm_display" }]);
        pantalla([dell()], "");
        ignoreWarning("smooty-core: no hay nada para confirmar: ya se volvió atrás");
        evento({ ev: "error", source: "display", msg: "no hay nada para confirmar: ya se volvió atrás" });
        verify(!keep.visible);
        compare(Config.c.pantallas, {});
        compare(hijo("escala").current, 100);
    }

    // Se guardan los monitores que el núcleo dice que conservó, con lo que dice el evento.
    function test_confirm_saves_after_core_answers() {
        abrir();
        pantalla([dell(), tele()]);
        elegir("rotacion", 180);
        pantalla([dell({ transform: 180 }), tele()], "DP-1");
        elegir("monitor", "HDMI-A-1");
        elegir("escala", 125);
        pantalla([dell({ transform: 180 }), Object.assign(tele(), { scale: 1.25 })], "HDMI-A-1");
        mouseClick(hijo("conservar"));
        compare(pedidos("confirm_display"), [{ cmd: "confirm_display" }]);
        // Todavía no respondió.
        compare(Config.c.pantallas, {});
        evento({
            ev: "display",
            outputs: [dell({ transform: 180 }), Object.assign(tele(), { scale: 1.25 })],
            pending: "",
            confirmed: ["DP-1", "HDMI-A-1"]
        });
        compare(Config.c.pantallas, {
            "DP-1": { w: 2560, h: 1440, hz: 143.97, escala: 100, rot: 180, vrr: "no" },
            "HDMI-A-1": { w: 1920, h: 1080, hz: 60, escala: 125, rot: 0, vrr: "no" }
        });
        verify(!hijo("keep").visible);
    }

    // "Pantalla completa" se guarda como "juego" aunque el compositor la dé apagada (no hay
    // un juego abierto). Los eventos son los que emite el núcleo de verdad: los verifica
    // core/tests/display.rs con el mismo archivo.
    function test_juego_saved_from_core_events() {
        abrir();
        evento(J.EVENTS[0]);
        compare(hijo("vrr").current, "no");
        elegir("vrr", "juego");
        compare(pedidos("set_display"), [J.REQUEST]);
        evento(J.EVENTS[1]);
        compare(hijo("vrr").current, "juego");
        mouseClick(hijo("conservar"));
        compare(Config.c.pantallas, {});
        evento(J.EVENTS[2]);
        compare(Config.c.pantallas, { "DP-1": { w: 2560, h: 1440, hz: 143.998, escala: 125, rot: 90, vrr: "juego" } });
    }

    // Tras reiniciar el núcleo (cada inicio de sesión), con "juego" guardado: el núcleo lo
    // informa (lo siembra desde config.json) aunque el compositor la dé apagada, la fila dice
    // "Pantalla completa" y un cambio de escala la conserva. Los mismos datos los verifica
    // core/tests/display.rs (saved_juego_after_restart_through_serve).
    function test_saved_juego_after_core_restart() {
        Config.set("pantallas", { "DP-1": { w: 2560, h: 1440, hz: 143.998, escala: 125, rot: 90, vrr: "juego" } });
        abrir();
        evento(J.RESTARTED);
        compare(hijo("vrr").current, "juego");
        elegir("escala", 150);
        compare(pedidos("set_display"), [J.SCALE_REQUEST]);
    }

    // Solo la frecuencia variable: también se guarda.
    function test_vrr_only_confirm_is_saved() {
        abrir();
        pantalla([dell()]);
        elegir("vrr", "si");
        pantalla([dell({ vrr: "si" })], "DP-1");
        mouseClick(hijo("conservar"));
        evento({ ev: "display", outputs: [dell({ vrr: "si" })], pending: "", confirmed: ["DP-1"] });
        compare(Config.c.pantallas, { "DP-1": { w: 2560, h: 1440, hz: 143.97, escala: 100, rot: 0, vrr: "si" } });
    }

    // Un pedido que el compositor rechazó (sin nada pendiente) no se guarda nunca, aunque
    // después se conserve otro monitor.
    function test_rejected_request_is_not_saved_later() {
        abrir();
        pantalla([dell(), tele()]);
        elegir("vrr", "si");
        compare(pedidos("set_display").length, 1);
        ignoreWarning("smooty-core: no se pudo aplicar: Sway: x");
        evento({ ev: "error", source: "display", msg: "no se pudo aplicar: Sway: x" });
        pantalla([dell(), tele()], "");
        compare(hijo("vrr").current, "no");
        elegir("monitor", "HDMI-A-1");
        elegir("escala", 125);
        pantalla([dell(), Object.assign(tele(), { scale: 1.25 })], "HDMI-A-1");
        mouseClick(hijo("conservar"));
        evento({ ev: "display", outputs: [dell(), Object.assign(tele(), { scale: 1.25 })], pending: "", confirmed: ["HDMI-A-1"] });
        compare(Config.c.pantallas, { "HDMI-A-1": { w: 1920, h: 1080, hz: 60, escala: 125, rot: 0, vrr: "no" } });
    }

    // Si el plazo venció justo antes de "Conservar", la respuesta es la vuelta atrás (sin
    // `confirmed`) y un error: no se guarda nada.
    function test_confirm_race_with_deadline_saves_nothing() {
        abrir();
        pantalla([dell()]);
        elegir("rotacion", 90);
        pantalla([dell({ transform: 90 })], "DP-1");
        mouseClick(hijo("conservar"));
        pantalla([dell()], "");
        ignoreWarning("smooty-core: no hay nada para confirmar: ya se volvió atrás");
        evento({ ev: "error", source: "display", msg: "no hay nada para confirmar: ya se volvió atrás" });
        compare(Config.c.pantallas, {});
        // Otra respuesta sin `confirmed` tampoco guarda.
        pantalla([dell({ transform: 90 })], "");
        compare(Config.c.pantallas, {});
    }

    // Otro error de la pantalla en el medio (por ejemplo, al apagarla) no anula "Conservar".
    function test_other_error_keeps_confirm() {
        abrir();
        pantalla([dell()]);
        elegir("escala", 200);
        pantalla([dell({ scale: 2 })], "DP-1");
        mouseClick(hijo("conservar"));
        ignoreWarning("smooty-core: no se pudo prender o apagar las pantallas: x");
        evento({ ev: "error", source: "display", msg: "no se pudo prender o apagar las pantallas: x" });
        evento({ ev: "display", outputs: [dell({ scale: 2 })], pending: "", confirmed: ["DP-1"] });
        compare(Config.c.pantallas, { "DP-1": { w: 2560, h: 1440, hz: 143.97, escala: 200, rot: 0, vrr: "no" } });
    }

    // Tres toques seguidos: la respuesta a los primeros no tapa lo último pedido.
    function test_quick_taps_keep_the_latest() {
        abrir();
        pantalla([dell()]);
        elegir("escala", 150);
        elegir("rotacion", 90);
        elegir("vrr", "juego");
        const ultimo = { width: 2560, height: 1440, hz: 143.97, scale: 1.5, transform: 90, vrr: "juego" };
        compare(pedidos("set_display")[2].mode, ultimo);
        pantalla([dell({ scale: 1.5 })], "DP-1");
        compare(hijo("rotacion").current, 90);
        compare(hijo("vrr").current, "juego");
        pantalla([dell({ scale: 1.5, transform: 90 })], "DP-1");
        compare(hijo("vrr").current, "juego");
        // Otro toque sale de lo último pedido.
        Stub.proceso.escrito = [];
        elegir("frecuencia", 60);
        compare(pedidos("set_display")[0].mode, Object.assign({}, ultimo, { hz: 60 }));
        // Ya no queda nada pendiente: se ve lo que dice el núcleo.
        pantalla([dell()], "");
        compare(hijo("escala").current, 100);
        compare(hijo("vrr").current, "no");
    }

    // Si el núcleo vuelve a arrancar con la sección abierta, se le piden los monitores.
    function test_queries_again_after_core_restart() {
        abrir();
        Stub.proceso.escrito = [];
        Stub.proceso.started();
        compare(pedidos("display_query"), [{ cmd: "display_query" }]);
    }

    function test_sol_disabled_without_city() {
        abrir();
        const fila = hijo("fila-cuando");
        compare(fila.desc, "Escribí tu ciudad en Sistema");
        compare(hijo("opcion-sol", hijo("cuando")).parent.opacity, .45);
        elegir("cuando", "sol");
        compare(Config.c.hor, "manual");
        Config.set("city", "Rosario");
        compare(fila.desc, "");
        compare(hijo("opcion-sol", hijo("cuando")).parent.opacity, 1);
        elegir("cuando", "sol");
        compare(Config.c.hor, "sol");
        compare(hijo("cuando").current, "sol");
        // Si se borra la ciudad, se ve A mano.
        Config.set("city", "");
        compare(hijo("cuando").current, "manual");
    }

    function test_warm_light_switch_and_intensity() {
        abrir();
        const swi = hijo("luz");
        verify(!swi.checked);
        mostrar(swi);
        mouseClick(swi);
        compare(Config.c.night, 1);
        verify(swi.checked);
        compare(hijo("intensidad").valueText, Config.c.warm + " %");
    }

    function test_brightness_only_when_available() {
        abrir();
        evento({ ev: "brightness", available: false, percent: 0 });
        verify(!hijo("fila-brillo").visible);
        evento({ ev: "brightness", available: true, percent: 70 });
        verify(hijo("fila-brillo").visible);
        compare(hijo("brillo").valueText, "70 %");
    }

    function test_generar_no_shows_note() {
        abrir();
        pantalla([dell()]);
        verify(!hijo("nota-generar").visible);
        Config.set("generar", "no");
        verify(hijo("nota-generar").visible);
        compare(hijo("nota-generar").label, "Se aplica, pero no se guarda: Smooty no maneja la configuración de Hyprland.");
    }
}
