import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../panels"

// Los atajos por IPC abren y cierran paneles en el monitor con el foco.
TestCase {
    name: "Ipc"

    Ipc {
        id: ipc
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

    function test_objetivo() {
        compare(ipc.target, "panel");
    }

    function test_toggle_en_el_monitor_con_foco() {
        ipc.toggle("ctl");
        compare(Panels.shown, { name: "ctl", screen: "HDMI-A-1" });
        ipc.toggle("ctl");
        compare(Panels.current, "");
    }

    function test_alias_energia() {
        ipc.toggle("energia");
        compare(Panels.shown, { name: "pow", screen: "HDMI-A-1" });
    }

    function test_close() {
        ipc.toggle("notes");
        ipc.close();
        compare(Panels.current, "");
    }
}
