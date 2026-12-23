import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../panels"

// El Dashboard: pide el uso del sistema y el clima, y muestra lo que llega.
TestCase {
    id: caso
    name: "Dashboard"
    when: windowShown
    width: 700
    height: 600
    visible: true

    Component {
        id: dash

        Dash {
            width: 41.8 * Config.em
        }
    }

    function pedidos() {
        return Stub.proceso.escrito.map(l => JSON.parse(l));
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    // Los que se llaman `name`, en el orden en que están.
    function hijos(item, name) {
        let out = item.objectName === name ? [item] : [];
        for (let i = 0; i < item.children.length; i++)
            out = out.concat(hijos(item.children[i], name));
        return out;
    }

    // En Qt < 6.7 el ícono del clima no carga (Icon.qml usa variableAxes) y QML lo avisa.
    function esperarAvisoDelIcono() {
        if (Qt.createComponent("../bar/Icon.qml").status === Component.Error)
            ignoreWarning(new RegExp("Icon\\.qml.*variableAxes"));
    }

    function initTestCase() {
        verify(Core);
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        verify(Config.leido);
    }

    function init() {
        Config.set("city", "");
        Stub.proceso.escrito = [];
    }

    function test_1_watches_sys_while_it_exists() {
        const d = dash.createObject(caso);
        compare(pedidos(), [{ cmd: "watch", source: "sys" }]);
        Stub.proceso.escrito = [];
        d.destroy();
        tryVerify(() => pedidos().length === 1);
        compare(pedidos(), [{ cmd: "unwatch", source: "sys" }]);
    }

    function test_2_gauges_show_the_system_use() {
        const d = createTemporaryObject(dash, caso);
        const valores = () => hijos(d, "valor").map(t => t.text);
        compare(valores(), ["–", "–", "–", "–"]);
        evento({ ev: "sys", cpu: 18, gpu: null, ram: 41, temp: 52 });
        compare(valores(), ["18%", "–", "41%", "52°"]);
    }

    function test_3_weather_card_only_with_a_city() {
        const d = createTemporaryObject(dash, caso);
        const card = hijos(d, "clima")[0];
        verify(!card.visible);
        compare(pedidos().filter(p => p.cmd === "weather"), []);
        Config.set("city", "Tucumán");
        compare(pedidos().filter(p => p.cmd === "weather"), [{ cmd: "weather", city: "Tucumán" }]);
        verify(!card.visible);
        esperarAvisoDelIcono();
        evento({ ev: "weather", city: "Tucumán", temp: 26, max: 31, icon: "partly_cloudy_day", desc: "Algo nublado" });
        verify(card.visible);
        compare(hijos(card, "temperatura")[0].text, "26°");
        compare(hijos(card, "resumen")[0].text, "Algo nublado, máxima 31°");
        // Lo de otra ciudad no se muestra.
        Config.set("city", "Salta");
        verify(!card.visible);
    }

    function test_4_asks_the_weather_on_opening() {
        Config.set("city", "Tucumán");
        Stub.proceso.escrito = [];
        // El clima de la prueba anterior ya está: la tarjeta sale de entrada.
        esperarAvisoDelIcono();
        createTemporaryObject(dash, caso);
        compare(pedidos().filter(p => p.cmd === "weather"), [{ cmd: "weather", city: "Tucumán" }]);
    }
}
