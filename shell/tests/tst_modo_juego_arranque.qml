import QtQuick
import QtTest
import Quickshell.Io
import "../core"

// Aparte: la shell se cerró (o se cayó) con el modo juego prendido. Lo de antes quedó en la marca
// `gmPrev`: al volver a arrancar vuelve todo (salvo lo cambiado a mano) y la marca se borra. Lo
// del núcleo vuelve cuando el núcleo dice cómo está.
TestCase {
    name: "ModoJuegoArranque"

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function pedidos(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function test_everything_comes_back_after_a_restart() {
        // Como en shell.qml: el modo juego existe antes de leer config.json.
        verify(!ModoJuego.on);
        verify(!Config.leido);
        Stub.proceso.running = true;
        Stub.archivo.disco = JSON.stringify({
            iaMig: 1, t3Mig: 1, dnd: 1, blur: "no", calma: "si",
            gmPrev: { dnd: 0, blur: "si", calma: "si", auto: 1, perfil: "power-saver", vrr: { "DP-1": "juego" } }
        });
        Stub.archivo.loaded();
        tryVerify(() => Config.c.dnd === 0);
        verify(!ModoJuego.on);
        compare(Config.c.blur, "si");
        compare(Config.c.calma, "si");
        // Lo del núcleo sigue en la marca hasta que vuelva: si la shell se reinicia de nuevo antes,
        // se devuelve igual.
        compare(Config.c.gmPrev, { auto: 0, perfil: "power-saver", vrr: { "DP-1": "juego" } });
        tryVerify(() => JSON.stringify(JSON.parse(Stub.archivo.disco).gmPrev) === JSON.stringify(Config.c.gmPrev));
        verify(pedidos("display_query").length > 0);
        // El núcleo dice cómo está: vuelve lo que sigue como lo dejó el modo juego.
        Stub.proceso.escrito = [];
        evento({ ev: "power_profile", current: "performance", available: ["power-saver", "balanced", "performance"], error: "" });
        compare(pedidos("power_profile"), [{ cmd: "power_profile", set: "power-saver" }]);
        compare(Config.c.gmPrev, { auto: 0, vrr: { "DP-1": "juego" } });
        evento({ ev: "display", pending: "", outputs: [{ name: "DP-1", desc: "", modes: [], mode: { width: 2560, height: 1440, hz: 165 }, scale: 1, transform: 0, vrr: "si", x: 0, y: 0 }] });
        compare(pedidos("set_display").length, 1);
        compare(pedidos("set_display")[0].mode.vrr, "juego");
        compare(pedidos("confirm_display").length, 1);
        compare(Config.c.gmPrev, null);
        tryVerify(() => JSON.parse(Stub.archivo.disco).gmPrev === null);
        // Una sola vez.
        evento({ ev: "power_profile", current: "performance", available: ["power-saver", "balanced", "performance"], error: "" });
        compare(pedidos("power_profile").length, 1);
    }
}
