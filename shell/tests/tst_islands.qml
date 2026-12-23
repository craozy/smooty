import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../bar"
import "../bar/islands.js" as I

// Lo que las islas de sistema y clima le piden al núcleo.
TestCase {
    id: caso
    name: "Islas"
    when: windowShown
    width: 400
    height: 200
    visible: true

    Component {
        id: cSys
        Sys {}
    }

    Component {
        id: cWea
        Weather {}
    }

    // Los pedidos al núcleo desde la última vez, solo los de `cmd`.
    function pedidos(cmd) {
        const r = Stub.proceso.escrito.map(l => JSON.parse(l)).filter(c => cmd.indexOf(c.cmd) >= 0);
        Stub.proceso.escrito = [];
        return r;
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function initTestCase() {
        // Core se crea acá, y con él el proceso de mentira.
        verify(Core.net !== null);
    }

    function init() {
        Stub.proceso.escrito = [];
    }

    // Con Qt < 6.7 Icon.qml no carga: el aviso de cada ícono que se carga es esperado.
    function sinIconos(n) {
        if (Qt.createComponent("../bar/Icon.qml").status !== Component.Error)
            return;
        for (let i = 0; i < n; i++)
            ignoreWarning(new RegExp("variableAxes"));
    }

    function test_sys_watches_while_fit_keeps_it() {
        const watch = [{ cmd: "watch", source: "sys" }], unwatch = [{ cmd: "unwatch", source: "sys" }];
        const s = createTemporaryObject(cSys, caso);
        compare(pedidos(["watch", "unwatch"]), watch);
        verify(!s.shown);
        sinIconos(2);
        evento({ ev: "sys", cpu: 18, gpu: 34, ram: 1, temp: null });
        verify(s.shown);
        compare(pedidos(["watch", "unwatch"]), []);
        const ancho = s.full;
        s.cut = ["#p-sys"];
        compare(pedidos(["watch", "unwatch"]), unwatch);
        // Escondida sigue contando para `fit()`, con el mismo ancho.
        verify(s.shown);
        compare(s.full, ancho);
        // Otro cambio en lo escondido no pide nada de nuevo.
        s.cut = ["#p-sys", "#volp"];
        compare(pedidos(["watch", "unwatch"]), []);
        s.cut = [];
        compare(pedidos(["watch", "unwatch"]), watch);
        s.destroy();
        wait(20);
        compare(pedidos(["watch", "unwatch"]), unwatch);
    }

    function test_weather_refreshes_and_retries() {
        const salta = [{ cmd: "weather", city: "Salta" }];
        Config.set("city", "");
        const w = createTemporaryObject(cWea, caso);
        compare(pedidos(["weather"]), []);
        verify(!w.reloj.running);
        Config.set("city", "Salta");
        compare(pedidos(["weather"]), salta);
        // Sin datos reintenta, cada vez más espaciado.
        verify(w.reloj.running);
        compare(w.reloj.interval, I.FIRST_RETRY);
        w.reloj.triggered();
        compare(pedidos(["weather"]), salta);
        compare(w.reloj.interval, 2 * I.FIRST_RETRY);
        sinIconos(1);
        evento({ ev: "weather", city: "Salta", temp: 26, max: 31, icon: "partly_cloudy_day", desc: "x" });
        verify(w.shown);
        compare(w.reloj.interval, I.REFRESH);
        pedidos(["weather"]);
        // Escondida no consulta; al volver a verse, sí.
        w.visible = false;
        verify(!w.reloj.running);
        compare(pedidos(["weather"]), []);
        w.visible = true;
        compare(pedidos(["weather"]), salta);
        verify(w.reloj.running);
        Config.set("city", "");
        verify(!w.shown);
        verify(!w.reloj.running);
    }
}
