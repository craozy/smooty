import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../panels"

// Los atajos por IPC: paneles en el monitor con el foco, captura, grabación y bloqueo.
TestCase {
    name: "Ipc"

    Ipc {
        id: ipc
    }

    // Los IpcHandler del Scope.
    function blancos() {
        const out = [];
        for (let i = 0; i < ipc.data.length; i++)
            out.push(ipc.data[i]);
        return out;
    }

    // El IpcHandler de cada blanco.
    function blanco(nombre) {
        const h = blancos().filter(o => o.target === nombre);
        compare(h.length, 1, nombre);
        return h[0];
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function initTestCase() {
        verify(Core);
        evento({
            ev: "workspaces",
            outputs: [
                { output: "DP-1", focused: false, workspaces: [] },
                { output: "HDMI-A-1", focused: true, workspaces: [] }
            ]
        });
    }

    function init() {
        Panels.close();
    }

    function test_objetivos() {
        compare(blancos().map(o => o.target).sort(), ["alttab", "atajos", "dictate", "emojis", "juego", "lock", "panel", "rec", "settings", "shot"]);
    }

    function test_settings_toggle_y_open() {
        blanco("panel").toggle("ctl");
        blanco("settings").open("fondo");
        verify(Settings.shown);
        compare(Settings.screen, "HDMI-A-1");
        compare(Settings.tab, "apariencia");
        compare(Panels.current, "");
        blanco("settings").toggle();
        verify(!Settings.shown);
        blanco("settings").toggle();
        verify(Settings.shown);
        compare(Settings.screen, "HDMI-A-1");
        Settings.close();
    }

    function test_toggle_en_el_monitor_con_foco() {
        blanco("panel").toggle("ctl");
        compare(Panels.shown, { name: "ctl", screen: "HDMI-A-1" });
        blanco("panel").toggle("ctl");
        compare(Panels.current, "");
    }

    function test_alias_energia() {
        blanco("panel").toggle("energia");
        compare(Panels.shown, { name: "pow", screen: "HDMI-A-1" });
    }

    function test_alias_lanzador_y_portapapeles() {
        blanco("panel").toggle("lanzador");
        compare(Panels.shown, { name: "run", screen: "HDMI-A-1" });
        blanco("panel").toggle("portapapeles");
        compare(Panels.shown, { name: "clip", screen: "HDMI-A-1" });
    }

    function test_shot_area() {
        blanco("panel").toggle("ctl");
        blanco("shot").area();
        verify(Shot.selecting);
        compare(Panels.current, "");
        Shot.cancel();
        // Todavía vacía: la completa la captura.
        blanco("shot").screen();
    }

    function test_rec_toggle() {
        const antes = Ctl.rec;
        blanco("rec").toggle();
        verify(Ctl.rec !== antes);
        blanco("rec").toggle();
        compare(Ctl.rec, antes);
    }

    function test_z_lock() {
        blanco("panel").toggle("ctl");
        blanco("lock").lock();
        verify(Ctl.locked);
        compare(Panels.current, "");
    }

    // Super + . y Super + G.
    function test_emojis_y_juego() {
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        blanco("emojis").toggle();
        compare(Panels.current, "emoji");
        compare(Panels.shown.screen, "HDMI-A-1");
        blanco("emojis").toggle();
        compare(Panels.current, "");
        blanco("juego").toggle();
        verify(ModoJuego.on);
        blanco("juego").toggle();
        verify(!ModoJuego.on);
    }

    function test_close() {
        blanco("panel").toggle("notes");
        blanco("panel").close();
        compare(Panels.current, "");
    }
}
