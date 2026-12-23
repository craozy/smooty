import QtQuick
import QtTest
import Quickshell.Io
import "../core"

// Grabar: los pedidos al núcleo, el estado de la isla y el aviso al terminar.
TestCase {
    name: "Grabar"

    function pedidos() {
        return Stub.proceso.escrito.map(l => JSON.parse(l));
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function initTestCase() {
        verify(Core);
        verify(Ctl);
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        verify(Config.leido);
        evento({
            ev: "workspaces",
            outputs: [
                { output: "DP-1", focused: false, workspaces: [] },
                { output: "HDMI-A-1", focused: true, workspaces: [] }
            ]
        });
    }

    function init() {
        Ctl.rec = 0;
        Notifs.clear();
        Stub.proceso.escrito = [];
    }

    function test_toggle_sends_rec() {
        Ctl.toggleRec();
        verify(Ctl.rec !== 0);
        compare(pedidos().length, 1);
        const p = pedidos()[0];
        compare(p.cmd, "rec");
        compare(p.on, true);
        compare(p.output, Panels.focusedScreen());
        compare(p.output, "HDMI-A-1");
        verify(p.path.startsWith("/home/prueba/Videos/Recordings/Recording "), p.path);
        verify(p.path.endsWith(".mp4"), p.path);
        Ctl.toggleRec();
        compare(Ctl.rec, 0);
        compare(pedidos()[1], { cmd: "rec", on: false, output: "", path: "" });
    }

    function test_core_recording_turns_on_the_island() {
        evento({ ev: "rec", on: true, path: "/x/a.mp4", tool: "wf-recorder" });
        verify(Ctl.rec !== 0);
        // Otro evento de lo mismo no reinicia el contador.
        Ctl.rec = 1000;
        evento({ ev: "rec", on: true, path: "/x/a.mp4", tool: "wf-recorder" });
        compare(Ctl.rec, 1000);
    }

    function test_saved_notice() {
        Ctl.toggleRec();
        evento({ ev: "rec", on: false, path: "/x/a.mp4", tool: "wf-recorder" });
        compare(Ctl.rec, 0);
        compare(Notifs.count, 1);
        compare(Notifs.list[0].title, "Grabación guardada");
        compare(Notifs.list[0].body, "Videos/Recordings");
        compare(Notifs.list[0].app, "Smooty");
        compare(Notifs.list[0].symbol, "videocam");
    }

    function test_failure_resets_without_notice() {
        Ctl.toggleRec();
        ignoreWarning("smooty-core: no está instalado wf-recorder ni gpu-screen-recorder");
        evento({ ev: "error", msg: "no está instalado wf-recorder ni gpu-screen-recorder", source: "rec" });
        evento({ ev: "rec", on: false, path: "", tool: "" });
        compare(Ctl.rec, 0);
        compare(Notifs.count, 0);
    }
}
