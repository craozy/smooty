import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../panels"
import "../settings/sections"

// El modo juego a la vista: su panel (qué cambió), el mosaico del Centro de control y el grupo
// «Rendimiento y juegos» de Ajustes → Energía, con el perfil de energía.
TestCase {
    id: caso
    name: "ModoJuegoVista"
    when: windowShown
    width: 760
    height: 2400
    visible: true

    property int cerrado: 0

    QtObject {
        id: ventana
        property Item overlay: capa
    }

    JuegoPanel {
        id: panel
        width: 380
        panel: ({ name: "game", transient: false, close: () => caso.cerrado++ })
    }

    JuegoTile {
        id: mosaico
        y: 560
        width: 380
    }

    Energia {
        id: seccion
        y: 700
        width: 700
        win: ventana
    }

    Item {
        id: capa
        anchors.fill: parent
        z: 10
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function pedidos(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function hijo(raiz, nombre) {
        const c = findChild(raiz, nombre);
        verify(c, nombre);
        return c;
    }

    function valor(fila) {
        return hijo(hijo(panel, "fila-" + fila), "valor").text;
    }

    function perfil(current, available, error) {
        evento({ ev: "power_profile", current: current, available: available || ["power-saver", "balanced", "performance"], error: error || "" });
    }

    function initTestCase() {
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        verify(Config.leido);
        Stub.proceso.running = true;
        evento({ ev: "workspaces", outputs: [{ output: "DP-1", focused: true, workspaces: [] }] });
    }

    function init() {
        ModoJuego.set(false);
        Config.setAll({ dnd: 0, blur: "si", calma: "no", jAuto: "no", jBarra: "si" });
        Motion.still = true;
        perfil("balanced");
        evento({ ev: "display", pending: "", outputs: [{ name: "DP-1", desc: "", modes: [], mode: { width: 1920, height: 1080, hz: 60 }, scale: 1, transform: 0, vrr: "no", x: 0, y: 0 }] });
        Stub.proceso.escrito = [];
        caso.cerrado = 0;
        Settings.close();
    }

    function test_panel_says_what_changed() {
        ModoJuego.set(true);
        Motion.still = true;
        compare(valor("dnd"), "Encendido");
        compare(valor("fondos"), "En pausa, si ponés uno");
        compare(valor("animaciones"), "Apagados");
        compare(valor("vrr"), "Nunca");
        perfil("performance");
        compare(valor("perfil"), "Rendimiento");
        evento({ ev: "display", pending: "", outputs: [{ name: "DP-1", desc: "", modes: [], mode: { width: 1920, height: 1080, hz: 60 }, scale: 1, transform: 0, vrr: "si", x: 0, y: 0 }] });
        compare(valor("vrr"), "Siempre");
        compare(valor("barra"), "Se oculta");
        Config.set("jBarra", "no");
        compare(valor("barra"), "Queda a la vista");
        // A mano: ya no está como lo dejó el modo juego.
        Config.set("blur", "si");
        compare(valor("animaciones"), "Como los dejaste");
        compare(hijo(panel, "nota").text, "Al apagarlo todo vuelve a como estaba, salvo lo que cambies a mano mientras tanto.");
        perfil("", [], "Falta power-profiles-daemon.");
        compare(valor("perfil"), "Falta power-profiles-daemon.");
    }

    function test_panel_turns_it_off_and_opens_settings() {
        ModoJuego.set(true);
        Motion.still = true;
        mouseClick(hijo(panel, "apagar"));
        verify(!ModoJuego.on);
        compare(caso.cerrado, 1);
        mouseClick(hijo(panel, "ajustes"));
        verify(Settings.shown);
        compare(Settings.tab, "energia");
        compare(Settings.jump, "mc-gm");
    }

    function test_panel_note_when_it_turned_on_by_itself() {
        Config.set("jAuto", "si");
        evento({ ev: "windows", list: [{ id: "1", app: "steam_app_1", title: "", workspace: "1", output: "DP-1", focused: true, fullscreen: true, used: 1 }] });
        tryVerify(() => ModoJuego.on);
        compare(hijo(panel, "nota").text, "Se encendió solo porque abriste un juego: se apaga cuando lo cerrás.");
        compare(hijo(mosaico, "estado").text, "Encendido con el juego");
        evento({ ev: "windows", list: [] });
        tryVerify(() => !ModoJuego.on);
    }

    function test_control_center_tile() {
        compare(hijo(mosaico, "estado").text, "Apagado");
        verify(!mosaico.checked);
        Config.set("jAuto", "si");
        compare(hijo(mosaico, "estado").text, "Se enciende solo con un juego");
        mouseClick(mosaico);
        verify(ModoJuego.on);
        verify(mosaico.checked);
        // El perfil de verdad: hasta que el núcleo lo cambie, el de antes.
        compare(hijo(mosaico, "estado").text, "Encendido · Equilibrado");
        perfil("performance");
        compare(hijo(mosaico, "estado").text, "Encendido · Rendimiento");
        // Sin power-profiles-daemon, solo encendido.
        perfil("", [], "Falta power-profiles-daemon.");
        compare(hijo(mosaico, "estado").text, "Encendido");
        mouseClick(mosaico);
        verify(!ModoJuego.on);
    }

    function test_power_profile_in_settings() {
        const seg = hijo(seccion, "perfil");
        compare(seg.current, "balanced");
        compare(seg.options.map(o => o[1]), ["Ahorro", "Equilibrado", "Rendimiento"]);
        compare(seg.disabled, []);
        compare(hijo(seccion, "fila-perfil").desc, "Ahorro estira la batería; Rendimiento sube los relojes");
        seg.picked("power-saver");
        compare(pedidos("power_profile"), [{ cmd: "power_profile", set: "power-saver" }]);
        // Sin Rendimiento en este equipo.
        perfil("balanced", ["power-saver", "balanced"]);
        compare(seg.disabled, ["performance"]);
        // Lo puso el modo juego.
        perfil("balanced");
        ModoJuego.set(true);
        perfil("performance");
        compare(hijo(seccion, "fila-perfil").desc, "Lo puso el Modo juego");
        ModoJuego.set(false);
        // Un cambio que el núcleo no pudo hacer: el aviso, aunque haya perfiles.
        perfil("balanced", undefined, "No se pudo cambiar el perfil de energía.");
        compare(hijo(seccion, "fila-perfil").desc, "No se pudo cambiar el perfil de energía.");
        // Sin power-profiles-daemon: todo apagado y el aviso del núcleo.
        perfil("", [], "Falta power-profiles-daemon.");
        compare(seg.disabled, ["power-saver", "balanced", "performance"]);
        compare(hijo(seccion, "fila-perfil").desc, "Falta power-profiles-daemon.");
    }

    function test_game_mode_options_in_settings() {
        const prendido = hijo(seccion, "modoJuego");
        verify(!prendido.checked);
        compare(hijo(seccion, "fila-juego").desc, "Apagado · Super + G");
        prendido.toggled();
        verify(ModoJuego.on);
        compare(hijo(seccion, "fila-juego").desc, "Encendido");
        prendido.toggled();
        verify(!ModoJuego.on);
        // El atajo, como está en Ajustes → Atajos.
        evento({ ev: "binds", actions: [{ id: "juego", label: "Modo juego", group: "sistema", keys: "Super + Mayús + G" }] });
        compare(hijo(seccion, "fila-juego").desc, "Apagado · Super + Mayús + G");
        hijo(seccion, "jAuto").toggled();
        compare(Config.c.jAuto, "si");
        hijo(seccion, "jBarra").toggled();
        compare(Config.c.jBarra, "no");
        verify(hijo(seccion, "mc-gm"));
    }
}
