import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"

// Qué panel está abierto y en qué monitor.
TestCase {
    name: "PanelsEstado"

    SignalSpy {
        id: pasos
        target: Panels
        signalName: "flashed"
    }

    function initTestCase() {
        // Los singletons se crean al usarlos.
        verify(Core);
    }

    function init() {
        Ctl.locked = false;
        Shot.cancel();
        Panels.close();
        pasos.clear();
        Quickshell.screens = [];
    }

    function test_toggle_abre_y_cierra() {
        compare(Panels.current, "");
        Panels.toggle("dash", "DP-1");
        compare(Panels.current, "dash");
        compare(Panels.shown, { name: "dash", screen: "DP-1" });
        Panels.toggle("dash", "DP-1");
        compare(Panels.current, "");
        compare(Panels.shown, { name: "", screen: "" });
    }

    function test_otro_panel_u_otro_monitor_lo_cambia() {
        Panels.toggle("dash", "DP-1");
        Panels.toggle("dash", "HDMI-A-1");
        compare(Panels.shown, { name: "dash", screen: "HDMI-A-1" });
        Panels.toggle("ctl", "HDMI-A-1");
        compare(Panels.shown, { name: "ctl", screen: "HDMI-A-1" });
    }

    function test_bloqueada_no_abre_nada() {
        Ctl.locked = true;
        Panels.toggle("dash", "DP-1");
        Panels.toggle("osd", "");
        compare(Panels.current, "");
        compare(pasos.count, 0);
        Ctl.locked = false;
    }

    // Abrir un panel de verdad deja de elegir el área de una captura; uno de paso, no.
    function test_abrir_un_panel_cancela_la_captura() {
        Shot.selecting = true;
        Panels.toggle("osd", "");
        verify(Shot.selecting);
        Panels.toggle("dash", "DP-1");
        verify(!Shot.selecting);
        compare(Panels.current, "dash");
    }

    function test_alias_energia() {
        Panels.toggle("energia", "DP-1");
        compare(Panels.current, "pow");
        compare(Panels.shown.screen, "DP-1");
    }

    function test_nombre_desconocido_no_cambia_nada() {
        Panels.toggle("ctl", "DP-1");
        ignoreWarning(/nada/);
        Panels.toggle("nada");
        compare(Panels.shown, { name: "ctl", screen: "DP-1" });
        compare(pasos.count, 0);
    }

    function test_los_de_paso_emiten_flashed() {
        Panels.toggle("notes", "DP-1");
        Panels.toggle("osd", "");
        compare(pasos.count, 1);
        compare(pasos.signalArguments[0][0], "osd");
        compare(Panels.current, "notes");
        Panels.toggle("toast", "DP-1");
        compare(pasos.count, 2);
        compare(pasos.signalArguments[1][0], "toast");
        compare(Panels.current, "notes");
    }

    function test_flash_va_al_monitor_enfocado() {
        Stub.proceso.stdout.read(JSON.stringify({ ev: "workspaces", outputs: [
            { output: "DP-1", focused: false, workspaces: [] },
            { output: "HDMI-A-1", focused: true, workspaces: [] }
        ] }));
        compare(Panels.focusedScreen(), "HDMI-A-1");
        Panels.flash("osd");
        compare(pasos.signalArguments[0][0], "osd");
        compare(pasos.signalArguments[0][1], "HDMI-A-1");
    }

    function test_sin_monitor_es_el_principal() {
        Quickshell.screens = [{ name: "DP-1" }, { name: "HDMI-A-1" }];
        // Abierto por IPC sin monitor y cerrado con un clic en la isla del principal.
        Panels.toggle("ctl", "");
        compare(Panels.shown, { name: "ctl", screen: "DP-1" });
        Panels.toggle("ctl", "DP-1");
        compare(Panels.current, "");
        // Y al revés.
        Panels.toggle("dash", "DP-1");
        Panels.toggle("dash", "");
        compare(Panels.current, "");
    }

    function test_sin_monitores_queda_vacio() {
        Panels.toggle("ctl", "");
        compare(Panels.shown, { name: "ctl", screen: "" });
        Panels.toggle("ctl", "");
        compare(Panels.current, "");
    }
}
