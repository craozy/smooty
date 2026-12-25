import QtQuick
import QtTest
import Quickshell.Io
import "../core"

// Aparte: el núcleo arranca antes de que se lea config.json.
TestCase {
    name: "CoreArranque"

    function pedidos() {
        return Stub.proceso.escrito.map(l => JSON.parse(l));
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function test_0_el_nucleo_se_lanza_con_sh() {
        verify(Core);
        // Quickshell mata con SIGKILL a `sh`, y el núcleo ve que se cerró su entrada.
        compare(Stub.proceso.command, ["sh", "-c", '"$0" serve; exit $?', "smooty-core"]);
    }

    function test_1_espera_a_leer_la_config() {
        verify(Core);
        verify(!Config.leido);
        Core.watch("sys");
        Stub.proceso.escrito = [];
        Stub.proceso.started();
        // Lo que se mira no depende de config.json: se vuelve a pedir enseguida.
        compare(pedidos(), [{ cmd: "watch", source: "sys" }]);
        Stub.proceso.escrito = [];
        Stub.archivo.disco = '{"espacios": 7, "modo": "claro"}';
        Stub.archivo.loaded();
        // Un pedido de cada uno, ya con lo que dice el archivo; y cómo están los motores de IA.
        const cmds = pedidos();
        compare(cmds.map(p => p.cmd).sort(), ["ai_status", "night", "palette", "workspace_count"]);
        compare(cmds.find(p => p.cmd === "workspace_count").n, 7);
        compare(cmds.find(p => p.cmd === "palette").dark, false);
        compare(cmds.find(p => p.cmd === "night"), { cmd: "night", on: false, warm: 60, city: "" });
    }

    function test_2_las_fuentes_se_cuentan() {
        Stub.proceso.escrito = [];
        Core.watch("sys");
        Core.unwatch("sys");
        compare(pedidos(), []);
        Core.unwatch("sys");
        compare(pedidos(), [{ cmd: "unwatch", source: "sys" }]);
        // Uno de más no manda nada.
        Core.unwatch("sys");
        compare(pedidos().length, 1);
        Core.watch("net");
        // Al volver a arrancar, primero las fuentes y después lo de config.json.
        Stub.proceso.escrito = [];
        Stub.proceso.started();
        compare(pedidos().map(p => p.cmd), ["watch", "workspace_count", "palette", "themes", "greeter_sync", "wallpaper_dir"]);
        compare(pedidos()[0].source, "net");
    }

    function test_3_pedidos_de_red_brillo_luz_y_clima() {
        Stub.proceso.escrito = [];
        Core.setBrightness(70.4);
        compare(Core.brightness.percent, 70);
        Core.wifiRadio(false);
        Core.wifiConnect("Casa", "");
        Core.wifiConnect("Bar", "clave");
        Core.wifiDisconnect();
        // Sin ciudad no se consulta el clima.
        Core.refreshWeather();
        Config.set("city", "Tucumán");
        Core.refreshWeather();
        Config.set("night", 1);
        compare(pedidos(), [
            { cmd: "set_brightness", percent: 70 },
            { cmd: "wifi_radio", on: false },
            { cmd: "wifi_connect", ssid: "Casa", password: null },
            { cmd: "wifi_connect", ssid: "Bar", password: "clave" },
            { cmd: "wifi_disconnect" },
            { cmd: "weather", city: "Tucumán" },
            { cmd: "night", on: true, warm: 60, city: "" }
        ]);
        // Con la luz cálida prendida, se vuelve a pedir al arrancar.
        Stub.proceso.escrito = [];
        Stub.proceso.started();
        compare(pedidos().filter(p => p.cmd === "night"), [{ cmd: "night", on: true, warm: 60, city: "" }]);
        // Con ciudad, también el clima.
        compare(pedidos().filter(p => p.cmd === "weather"), [{ cmd: "weather", city: "Tucumán" }]);
    }

    function test_4_eventos_nuevos() {
        const net = { available: true, wifi: true, kind: "wifi", ssid: "Casa", signal: 70, networks: [] };
        evento(Object.assign({ ev: "network" }, net));
        compare(Core.net, net);
        const antes = Core.net;
        evento({ ev: "sys", cpu: 18, gpu: null, ram: 41, temp: 52 });
        compare(Core.sys, { cpu: 18, gpu: null, ram: 41, temp: 52 });
        // Lo que no cambió no se vuelve a asignar.
        verify(Core.net === antes);
        evento({ ev: "brightness", available: true, percent: 40 });
        compare(Core.brightness, { available: true, percent: 40 });
        evento({ ev: "night", on: true, tool: "wlsunset" });
        compare(Core.night, { on: true, tool: "wlsunset" });
        evento({ ev: "weather", city: "Tucumán", temp: 24, max: 29, icon: "sunny", desc: "Despejado" });
        compare(Core.weather.temp, 24);
        compare(Core.weather.ev, undefined);
    }
}
