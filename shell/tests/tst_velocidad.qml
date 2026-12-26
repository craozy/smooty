import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../bar"
import "../panels"

// La velocidad de internet: la isla con sus estilos y unidades, el panel, y `net_watch` prendido
// solo mientras el módulo está en la barra o su panel abierto. El núcleo se simula con eventos
// armados a mano (`net_speed`).
TestCase {
    id: caso
    name: "Velocidad"
    when: windowShown
    width: 700
    height: 700
    visible: true

    Component {
        id: cIsla
        Speed {}
    }

    Component {
        id: cPanel
        SpeedPanel {
            width: 380
        }
    }

    readonly property bool sinIconos: Qt.createComponent("../bar/Icon.qml").status === Component.Error

    function iconos(n) {
        if (sinIconos)
            for (let i = 0; i < n; i++)
                ignoreWarning(new RegExp("Icon\\.qml.*variableAxes"));
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function mandados() {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === "net_watch").map(p => p.on);
    }

    function muestra(rx, tx) {
        evento({ ev: "net_speed", iface: "wlan0", rx: rx, tx: tx, today_rx: 3.2e9, today_tx: 4.1e8 });
    }

    function valor(isla, nombre) {
        return findChild(findChild(isla, nombre), "valor").text;
    }

    function initTestCase() {
        verify(Core);
        verify(Stub.proceso);
    }

    function init() {
        Config.set("lengua", "es");
        Config.set("trafico", "ambos");
        Config.set("unidad", "mb");
        Motion.still = true;
        Stub.proceso.escrito = [];
    }

    function cleanup() {
        Motion.still = false;
    }

    function test_estilos_y_unidades() {
        const a = createTemporaryObject(cIsla, caso, { sample: { down: 12.4e6, up: 3.2e5, downs: [1, 2, 3], ups: [1, 1, 2] } });
        verify(findChild(a, "bajada").visible);
        verify(findChild(a, "subida").visible);
        verify(!findChild(a, "grafico").visible);
        compare(valor(a, "bajada"), "12,4 MB/s");
        compare(valor(a, "subida"), "320 KB/s");
        const ambos = a.full;
        Config.set("unidad", "mbit");
        compare(valor(a, "bajada"), "99,2 Mbit/s");
        compare(valor(a, "subida"), "2,6 Mbit/s");
        a.look = "bajada";
        verify(findChild(a, "bajada").visible);
        verify(!findChild(a, "subida").visible);
        verify(a.full < ambos);
        iconos(1);
        a.look = "grafico";
        verify(!findChild(a, "bajada").visible);
        verify(findChild(a, "grafico").visible);
        verify(findChild(a, "grafico").d.line !== "");
        // Una muestra no le pide nada al núcleo.
        compare(mandados(), []);
    }

    function test_mide_solo_con_el_modulo_o_el_panel() {
        const a = createTemporaryObject(cIsla, caso);
        compare(mandados(), [true]);
        muestra(2e6, 1e5);
        muestra(4e6, 2e5);
        compare(Velocidad.downs, [2e6, 4e6]);
        compare(valor(a, "bajada"), "4,0 MB/s");
        // El panel abierto no lo vuelve a pedir; cerrado, sigue mientras la isla esté.
        const p = createTemporaryObject(cPanel, caso);
        compare(mandados(), [true]);
        p.destroy();
        wait(0);
        compare(mandados(), [true]);
        a.destroy();
        wait(0);
        compare(mandados(), [true, false]);
        // Solo el panel, sin la isla en la barra.
        const q = createTemporaryObject(cPanel, caso);
        compare(mandados(), [true, false, true]);
        // Si el núcleo se reinicia, lo vuelve a pedir.
        Stub.proceso.escrito = [];
        Stub.proceso.started();
        compare(mandados(), [true]);
        q.destroy();
        wait(0);
        compare(mandados(), [true, false]);
    }

    function test_el_panel_muestra_la_red_el_ultimo_minuto_y_hoy() {
        evento({ ev: "network", available: true, wifi: true, kind: "wifi", ssid: "Casa 5G", signal: 74, networks: [] });
        const p = createTemporaryObject(cPanel, caso);
        muestra(12.4e6, 3.2e5);
        muestra(2e6, 1e5);
        compare(findChild(p, "interfaz").text, "wlan0 · Wi-Fi «Casa 5G»");
        compare(findChild(p, "senal").text, "Señal 74 %");
        compare(findChild(findChild(p, "bajada"), "ahora").text, "2,0 MB/s");
        verify(findChild(findChild(p, "bajada"), "pico").text.indexOf("12,4 MB/s") >= 0);
        verify(findChild(findChild(p, "subida"), "pico").text.indexOf("320 KB/s") >= 0);
        const hoy = findChild(p, "hoy").text;
        verify(hoy.indexOf("Hoy: ") === 0, hoy);
        verify(hoy.indexOf("3,2 GB") > 0 && hoy.indexOf("410 MB") > 0, hoy);
        // Por cable.
        evento({ ev: "network", available: true, wifi: false, kind: "ethernet", ssid: "", signal: 0, networks: [] });
        evento({ ev: "net_speed", iface: "enp3s0", rx: 1, tx: 1, today_rx: 0, today_tx: 0 });
        compare(findChild(p, "interfaz").text, "enp3s0 · Cable");
        verify(!findChild(p, "senal").visible);
    }

    function test_el_ultimo_minuto_empieza_de_cero_al_volver_a_mirar() {
        const a = createTemporaryObject(cIsla, caso);
        muestra(1e6, 1e5);
        compare(Velocidad.downs.length, 1);
        a.destroy();
        wait(0);
        // Sin nadie mirando, lo que llegue no se anota.
        muestra(5e6, 1e5);
        compare(Velocidad.downs.length, 1);
        createTemporaryObject(cIsla, caso);
        compare(Velocidad.downs.length, 0);
        compare(Velocidad.down, 0);
    }
}
