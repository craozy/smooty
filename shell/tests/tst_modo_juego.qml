import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../wallpapers"

// El modo juego: lo que prende y lo que devuelve (salvo lo cambiado a mano), el perfil de energía
// y la frecuencia variable por el núcleo, el encendido solo con un juego y la barra escondida.
// Los eventos del núcleo van armados a mano, como los manda (ver el protocolo).
TestCase {
    id: caso
    name: "ModoJuego"

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function pedidos(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => !cmd || p.cmd === cmd);
    }

    function perfil(current, available) {
        evento({ ev: "power_profile", current: current, available: available || ["power-saver", "balanced", "performance"], error: "" });
    }

    function monitor(name, vrr) {
        return { name: name, desc: "", modes: [], mode: { width: 1920, height: 1080, hz: 144 }, scale: 1, transform: 0, vrr: vrr, x: 0, y: 0 };
    }

    function pantalla(outputs, confirmed) {
        evento({ ev: "display", outputs: outputs, pending: "", confirmed: confirmed || [] });
    }

    function ventanas(list) {
        evento({ ev: "windows", list: list });
    }

    function juego(extra) {
        return Object.assign({ id: "0x1", app: "steam_app_570", title: "Dota 2", workspace: "1", output: "DP-1", focused: true, fullscreen: true, used: 5 }, extra || {});
    }

    function initTestCase() {
        verify(ModoJuego);
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        verify(Config.leido);
        evento({
            ev: "workspaces",
            outputs: [{ output: "DP-1", focused: true, workspaces: [{ id: "1", index: 1, name: "1", active: true, occupied: true }] }]
        });
    }

    function init() {
        Stub.proceso.running = true;
        ModoJuego.set(false);
        ventanas([]);
        Config.setAll({ dnd: 0, blur: "si", calma: "no", jAuto: "no", jBarra: "si", juegos: [], pdndAntes: -1 });
        Motion.still = false;
        perfil("balanced");
        pantalla([monitor("DP-1", "no")]);
        Stub.proceso.escrito = [];
    }

    function cleanupTestCase() {
        ModoJuego.set(false);
    }

    function test_on_and_off_puts_everything_back() {
        ModoJuego.set(true);
        verify(ModoJuego.on);
        verify(!ModoJuego.auto);
        compare(Config.c.dnd, 1);
        compare(Config.c.blur, "no");
        compare(Config.c.calma, "si");
        // Rendimiento y la frecuencia variable siempre, por el núcleo (lo pedido se confirma).
        compare(pedidos("power_profile"), [{ cmd: "power_profile", set: "performance" }]);
        compare(pedidos("set_display").length, 1);
        compare(pedidos("set_display")[0].output, "DP-1");
        compare(pedidos("set_display")[0].mode.vrr, "si");
        compare(pedidos("set_display")[0].mode.hz, 144);
        compare(pedidos("confirm_display").length, 1);
        // La marca, por si la shell se cierra.
        compare(Config.c.gmPrev, { dnd: 0, blur: "si", calma: "no", auto: 0, perfil: "balanced", vrr: { "DP-1": "no" } });
        compare(Panels.tipNow.text, "Modo juego encendido");
        compare(Panels.tipNow.icon, "sports_esports");
        // El núcleo aplicó.
        perfil("performance");
        pantalla([monitor("DP-1", "si")], ["DP-1"]);
        compare(Config.c.pantallas["DP-1"].vrr, "si");
        // Otro evento no vuelve a pedir nada.
        pantalla([monitor("DP-1", "si")]);
        compare(pedidos("set_display").length, 1);
        Stub.proceso.escrito = [];
        ModoJuego.set(false);
        verify(!ModoJuego.on);
        compare(Config.c.dnd, 0);
        compare(Config.c.blur, "si");
        compare(Config.c.calma, "no");
        compare(Config.c.gmPrev, null);
        compare(pedidos("power_profile"), [{ cmd: "power_profile", set: "balanced" }]);
        compare(pedidos("set_display").length, 1);
        compare(pedidos("set_display")[0].mode.vrr, "no");
        compare(pedidos("confirm_display").length, 1);
        compare(Panels.tipNow.text, "Modo juego apagado: todo vuelve a como estaba");
    }

    function test_what_changed_by_hand_stays() {
        ModoJuego.set(true);
        perfil("performance");
        pantalla([monitor("DP-1", "si")]);
        // A mano: Ahorro, el desenfoque, No molestar apagado y la frecuencia variable en
        // pantalla completa.
        perfil("power-saver");
        Config.set("blur", "si");
        Notifs.setDnd(false);
        pantalla([monitor("DP-1", "juego")]);
        Stub.proceso.escrito = [];
        ModoJuego.set(false);
        compare(pedidos("power_profile"), []);
        compare(pedidos("set_display"), []);
        compare(Config.c.blur, "si");
        compare(Config.c.dnd, 0);
        // Lo que nadie tocó vuelve.
        compare(Config.c.calma, "no");
    }

    function test_without_power_profiles_daemon() {
        evento({ ev: "power_profile", current: "", available: [], error: "Falta power-profiles-daemon." });
        ModoJuego.set(true);
        compare(pedidos("power_profile"), []);
        verify(!("perfil" in Config.c.gmPrev));
        // Si después aparece, se pide.
        perfil("balanced");
        compare(pedidos("power_profile"), [{ cmd: "power_profile", set: "performance" }]);
        compare(Config.c.gmPrev.perfil, "balanced");
    }

    function test_already_in_performance_and_always() {
        perfil("performance");
        pantalla([monitor("DP-1", "si")]);
        Stub.proceso.escrito = [];
        ModoJuego.set(true);
        compare(pedidos("power_profile"), []);
        compare(pedidos("set_display"), []);
        ModoJuego.set(false);
        // Lo que ya estaba así queda.
        compare(pedidos("power_profile"), []);
        compare(pedidos("set_display"), []);
    }

    // Los monitores llegan después de prender: se piden y se aplica al llegar.
    function test_monitors_arrive_later() {
        pantalla([]);
        Stub.proceso.escrito = [];
        ModoJuego.set(true);
        compare(pedidos("display_query").length, 1);
        compare(pedidos("set_display"), []);
        pantalla([monitor("DP-1", "no"), monitor("HDMI-A-1", "juego")]);
        compare(pedidos("set_display").map(p => p.output), ["DP-1", "HDMI-A-1"]);
        compare(pedidos("confirm_display").length, 1);
        compare(Config.c.gmPrev.vrr, { "DP-1": "no", "HDMI-A-1": "juego" });
        // Un monitor que no acepta el cambio no se vuelve a pedir.
        pantalla([monitor("DP-1", "no"), monitor("HDMI-A-1", "si")]);
        compare(pedidos("set_display").length, 2);
    }

    // Con un cambio de Ajustes → Pantalla esperando «¿Se ve bien?», el modo juego no toca la
    // frecuencia variable (confirmaría también ese cambio): espera a que no quede nada pendiente.
    function test_waits_for_a_pending_display_change() {
        evento({ ev: "display", outputs: [monitor("DP-1", "no")], pending: "DP-1" });
        Stub.proceso.escrito = [];
        ModoJuego.set(true);
        compare(pedidos("set_display"), []);
        compare(pedidos("confirm_display"), []);
        evento({ ev: "display", outputs: [monitor("DP-1", "no")], pending: "" });
        compare(pedidos("set_display").length, 1);
        compare(pedidos("confirm_display").length, 1);
        evento({ ev: "display", outputs: [monitor("DP-1", "si")], pending: "DP-1" });
        Stub.proceso.escrito = [];
        ModoJuego.set(false);
        compare(pedidos("set_display"), []);
        compare(pedidos("confirm_display"), []);
        evento({ ev: "display", outputs: [monitor("DP-1", "si")], pending: "" });
        compare(pedidos("set_display").length, 1);
        compare(pedidos("set_display")[0].mode.vrr, "no");
        compare(pedidos("confirm_display").length, 1);
    }

    function test_turns_on_by_itself_with_a_game() {
        ventanas([juego()]);
        wait(0);
        verify(!ModoJuego.on);
        Config.set("jAuto", "si");
        // Ya había un juego abierto.
        tryVerify(() => ModoJuego.on);
        verify(ModoJuego.auto);
        compare(Panels.tipNow.text, "Modo juego: se encendió con el juego");
        compare(Config.c.gmPrev.auto, 1);
        ventanas([juego({ fullscreen: false })]);
        tryVerify(() => !ModoJuego.on);
        ventanas([juego({ app: "gamescope" })]);
        tryVerify(() => ModoJuego.on);
        // Apagado a mano con el juego abierto: no se vuelve a prender hasta otro juego.
        ModoJuego.set(false);
        ventanas([juego({ app: "gamescope", title: "otro" })]);
        wait(0);
        verify(!ModoJuego.on);
        ventanas([]);
        // Las apps marcadas como juego, y una cualquiera en pantalla completa no.
        ventanas([juego({ app: "firefox" })]);
        wait(0);
        verify(!ModoJuego.on);
        ventanas([]);
        Config.set("juegos", ["firefox"]);
        ventanas([juego({ app: "firefox" })]);
        tryVerify(() => ModoJuego.on);
        // Prendido a mano no se apaga solo.
        ModoJuego.set(false);
        ventanas([]);
        ModoJuego.set(true);
        ventanas([juego()]);
        wait(0);
        ventanas([]);
        wait(0);
        verify(ModoJuego.on);
    }

    function test_hides_the_bar_with_a_fullscreen_game() {
        ventanas([juego()]);
        verify(!ModoJuego.ocultaBarra("DP-1"));
        ModoJuego.set(true);
        verify(ModoJuego.ocultaBarra("DP-1"));
        verify(!ModoJuego.ocultaBarra("HDMI-A-1"));
        Config.set("jBarra", "no");
        verify(!ModoJuego.ocultaBarra("DP-1"));
        Config.set("jBarra", "si");
        ventanas([juego({ fullscreen: false })]);
        verify(!ModoJuego.ocultaBarra("DP-1"));
        ventanas([juego({ workspace: "2" })]);
        verify(!ModoJuego.ocultaBarra("DP-1"));
    }

    function test_pauses_animated_wallpapers() {
        compare(Wallpapers.motivo("DP-1", "/x/fondo.png"), "fijo");
        ModoJuego.set(true);
        compare(Wallpapers.motivo("DP-1", "/x/fondo.gif"), "juego");
        compare(Wallpapers.motivo("DP-1", "/x/fondo.png"), "fijo");
    }

    // El Pomodoro y el modo juego quieren No molestar: el que termina primero no lo apaga.
    function test_pomodoro_keeps_do_not_disturb() {
        Config.set("pdnd", "si");
        ModoJuego.set(true);
        Temporizador.pomoReset();
        Temporizador.pomoGo();
        compare(Config.c.pdndAntes, 0);
        ModoJuego.set(false);
        compare(Config.c.dnd, 1);
        Temporizador.pomoReset();
        compare(Config.c.dnd, 0);
        compare(Config.c.pdndAntes, -1);
    }

    // Restablecer Ajustes → Sistema borra la marca: el modo juego se apaga y devuelve lo del
    // núcleo.
    function test_config_without_mark_turns_it_off() {
        ModoJuego.set(true);
        perfil("performance");
        Stub.proceso.escrito = [];
        Config.set("gmPrev", null);
        verify(!ModoJuego.on);
        tryVerify(() => pedidos("power_profile").length > 0);
        compare(pedidos("power_profile"), [{ cmd: "power_profile", set: "balanced" }]);
        // Ya volvió todo: no queda marca.
        compare(Config.c.gmPrev, null);
    }
}
