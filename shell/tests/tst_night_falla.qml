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

    // Core avisa cada error del núcleo por la consola: acá es esperado.
    function error(msg) {
        ignoreWarning("smooty-core: " + msg);
        evento({ ev: "error", msg: msg });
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
        error("no está instalado wlsunset ni hyprsunset");
        // Puede colarse un evento de otra fuente en el medio.
        evento({ ev: "sys", cpu: 1, gpu: null, ram: 2, temp: 3 });
        evento({ ev: "night", on: false, tool: "" });
        compare(Config.c.night, 0);
    }

    function test_cada_error_del_hilo_de_la_luz_data() {
        return [
            { tag: "sin programa", msg: "no está instalado wlsunset ni hyprsunset" },
            { tag: "no arranca", msg: "no se pudo arrancar wlsunset: permiso denegado" },
            { tag: "termina", msg: "hyprsunset terminó enseguida: " },
            { tag: "vigilar", msg: "no se pudo vigilar wlsunset: x" },
            { tag: "pánico", msg: "falló la luz cálida: x" }
        ];
    }

    function test_cada_error_del_hilo_de_la_luz(data) {
        error(data.msg);
        evento({ ev: "night", on: false, tool: "" });
        compare(Config.c.night, 0);
    }

    function test_un_error_ajeno_no_cuenta() {
        error("no se pudo conectar a Casa");
        evento({ ev: "night", on: false, tool: "wlsunset" });
        compare(Config.c.night, 1);
    }

    function test_apagado_sin_error_no_toca_el_ajuste() {
        // Apagar y prender rápido: llega el `off` anterior con el ajuste ya prendido.
        evento({ ev: "night", on: false, tool: "wlsunset" });
        compare(Config.c.night, 1);
    }
}
