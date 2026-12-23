import QtQuick
import QtTest
import Quickshell.Io
import "../core"

// Si la luz cálida no pudo arrancar, el ajuste vuelve a apagado.
TestCase {
    name: "LuzCalidaFalla"

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function initTestCase() {
        verify(Core);
        Stub.archivo.disco = '{}';
        Stub.archivo.loaded();
    }

    function init() {
        evento({ ev: "night", on: false, tool: "" });
        Config.set("night", 1);
    }

    function test_apagado_despues_de_un_error() {
        evento({ ev: "error", msg: "no está instalado wlsunset ni hyprsunset" });
        // Puede colarse un evento de otra fuente en el medio.
        evento({ ev: "sys", cpu: 1, gpu: null, ram: 2, temp: 3 });
        evento({ ev: "night", on: false, tool: "" });
        compare(Config.c.night, 0);
    }

    function test_apagado_sin_error_no_toca_el_ajuste() {
        // Apagar y prender rápido: llega el `off` anterior con el ajuste ya prendido.
        evento({ ev: "night", on: false, tool: "wlsunset" });
        compare(Config.c.night, 1);
    }
}
