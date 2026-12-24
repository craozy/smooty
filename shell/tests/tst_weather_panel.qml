import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../panels"

// El panel del tiempo: el de ahora, las horas y los días, y qué cambia al tocar un día.
TestCase {
    id: caso
    name: "PanelDelTiempo"
    when: windowShown
    width: 700
    height: 900
    visible: true

    Component {
        id: panel

        WeatherPanel {
            width: 31.8 * Config.em
        }
    }

    function pedidos() {
        const r = Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === "weather");
        Stub.proceso.escrito = [];
        return r;
    }

    // Los que se llaman `name`, en el orden en que están.
    function hijos(item, name) {
        let out = item.objectName === name ? [item] : [];
        for (let i = 0; i < item.children.length; i++)
            out = out.concat(hijos(item.children[i], name));
        return out;
    }

    function texto(p, name) {
        return hijos(p, name)[0].text;
    }

    function dos(n) {
        return String(n).padStart(2, "0");
    }

    // Siete días desde hoy, en una ciudad con la hora de Greenwich.
    function mandar(extra) {
        const hoy = new Date(), hours = [], days = [];
        for (let i = 0; i < 168; i++)
            hours.push({ temp: 15 + i % 24 / 2, icon: "cloud", rain: 0 });
        for (let i = 0; i < 7; i++) {
            const d = new Date(Date.UTC(hoy.getUTCFullYear(), hoy.getUTCMonth(), hoy.getUTCDate() + i));
            days.push({ date: d.getUTCFullYear() + "-" + dos(d.getUTCMonth() + 1) + "-" + dos(d.getUTCDate()), icon: i === 1 ? "rainy" : "cloud",
                desc: i === 1 ? "Lluvia" : "Nublado", max: 25 + i, min: 10 + i, rain: i === 1 ? 90 : 0, humidity: 70 + i, wind: 20, uv: 5, sunrise: "06:04", sunset: "19:52" });
        }
        Stub.proceso.stdout.read(JSON.stringify(Object.assign({ ev: "weather", city: "Tucumán", temp: 21, max: 25, min: 10, icon: "partly_cloudy_day", desc: "Algo nublado",
            feels: 23, humidity: 58, wind: 12, offset: 0, hours: hours, days: days }, extra || {})));
    }

    function initTestCase() {
        verify(Core);
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        verify(Config.leido);
        // En Qt < 6.7 los íconos no cargan (Icon.qml usa variableAxes) y QML lo avisa.
        if (Qt.createComponent("../bar/Icon.qml").status === Component.Error)
            skip("sin Icon.qml");
    }

    function init() {
        Motion.still = true;
        Config.set("city", "Tucumán");
        pedidos();
    }

    function cleanup() {
        Config.set("city", "");
    }

    function test_1_without_city_or_data() {
        Config.set("city", "");
        const p = createTemporaryObject(panel, caso);
        const vacio = hijos(p, "vacio")[0];
        verify(vacio.visible);
        compare(vacio.text, "Escribí tu ciudad en Ajustes → Sistema para ver el pronóstico.");
        compare(pedidos(), []);
        Config.set("city", "Tucumán");
        compare(pedidos(), [{ cmd: "weather", city: "Tucumán" }]);
        compare(vacio.text, "Todavía no hay pronóstico.");
        verify(!hijos(p, "ahora")[0].visible);
        mandar();
        verify(!vacio.visible);
        verify(hijos(p, "ahora")[0].visible);
        // Uno sin pronóstico, como el de un núcleo viejo.
        mandar({ days: undefined, hours: undefined });
        verify(vacio.visible);
    }

    function test_2_now_hours_and_days() {
        mandar();
        const p = createTemporaryObject(panel, caso);
        compare(pedidos(), [{ cmd: "weather", city: "Tucumán" }]);
        compare(texto(p, "temperatura"), "21°");
        compare(texto(p, "descripcion"), "Algo nublado");
        compare(texto(p, "titulo"), "Tucumán");
        compare(texto(p, "linea1"), "Sensación 23°");
        compare(texto(p, "linea2"), "Máx 25° · mín 10°");
        compare(hijos(p, "dato").map(d => d.text).slice(0, 3), ["58 %", "12 km/h", "5 medio"]);
        compare(hijos(p, "tempHora").length, 8);
        compare(hijos(p, "hora")[0].text, "Ahora");
        const dias = hijos(p, "dia");
        compare(dias.length, 7);
        compare(texto(dias[0], "nombre"), "Hoy");
        compare(texto(dias[1], "lluvia"), "90 %");
        compare(texto(dias[6], "maxima"), "31°");
        verify(dias[0].selected);
        // Más calor, más a la derecha.
        verify(hijos(dias[6], "barra")[0].x > hijos(dias[0], "barra")[0].x);
        // Todo entra a lo ancho.
        for (const n of ["dato", "hora", "maxima", "linea2", "aviso"]) {
            for (const h of hijos(p, n)) {
                const x = h.mapToItem(p, 0, 0).x;
                verify(x >= 0 && x + h.width <= p.width + .5, n);
            }
        }
    }

    function test_3_a_day_and_back() {
        mandar();
        const p = createTemporaryObject(panel, caso);
        waitForRendering(p);
        const dias = hijos(p, "dia"), alto = p.implicitHeight;
        mouseClick(dias[1]);
        verify(dias[1].selected);
        verify(!dias[0].selected);
        compare(texto(p, "temperatura"), "26°");
        compare(texto(p, "titulo"), "Mañana");
        compare(texto(p, "descripcion"), "Lluvia");
        compare(texto(p, "tituloHoras"), "Mañana, hora por hora");
        compare(hijos(p, "hora")[0].text, "00:00");
        compare(p.implicitHeight, alto);
        // Un dato nuevo no cambia lo elegido, y las filas son las mismas.
        mandar({ temp: 22 });
        verify(hijos(p, "dia")[1] === dias[1]);
        compare(texto(p, "titulo"), "Mañana");
        // Otra vez el mismo: vuelve a hoy.
        mouseClick(dias[1]);
        compare(texto(p, "temperatura"), "22°");
        mouseClick(dias[3]);
        mouseClick(dias[0]);
        compare(texto(p, "titulo"), "Tucumán");
        // Otra ciudad, otra vez desde hoy.
        mouseClick(dias[2]);
        Config.set("city", "Salta");
        compare(p.sel, 0);
        verify(!p.ready);
    }
}
