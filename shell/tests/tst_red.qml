import QtQuick
import QtTest
import Quickshell.Io
import Quickshell.Bluetooth as Qs
import "../core"
import "../settings/sections" as Sec

// Ajustes → Red y Ajustes → Bluetooth.
TestCase {
    id: caso
    name: "RedYBluetooth"
    when: windowShown
    width: 900
    height: 900
    visible: true

    Component {
        id: cRed

        Sec.Red {
            width: 700
        }
    }

    Component {
        id: cBt

        Sec.Bluetooth {
            width: 700
        }
    }

    Component {
        id: cAdaptador

        QtObject {
            property bool enabled: true
            property bool discovering: false
        }
    }

    Component {
        id: cAparato

        QtObject {
            property string address
            property string name
            property string icon
            property bool connected: false
            property bool paired: false
            property bool batteryAvailable: false
            property real battery: 0
            property bool pairing: false
            property bool trusted: false
            property var llamadas: []

            function pair() { llamadas.push("pair"); pairing = true; }
            function connect() { llamadas.push("connect"); }
            function disconnect() { llamadas.push("disconnect"); }
        }
    }

    function initTestCase() {
        verify(Config);
        verify(Core);
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        verify(Config.leido);
    }

    function init() {
        Stub.proceso.escrito.length = 0;
    }

    function cleanup() {
        Qs.Bluetooth.defaultAdapter = null;
        Qs.Bluetooth.devices = { values: [] };
    }

    function pedidos() {
        return Stub.proceso.escrito.map(l => JSON.parse(l));
    }

    function pedidosDe(cmd) {
        return pedidos().filter(p => p.cmd === cmd);
    }

    function red(wifi, networks, kind) {
        Stub.proceso.stdout.read(JSON.stringify({
            ev: "network", available: true, wifi: wifi, kind: kind || "wifi", ssid: "", signal: 0, networks: networks
        }));
    }

    function ap(ssid, signal, secure, active) {
        return { ssid: ssid, signal: signal, secure: secure, active: !!active };
    }

    function crear(componente) {
        const s = createTemporaryObject(componente, caso);
        verify(s);
        wait(50);
        return s;
    }

    // Las filas a la vista con ese nombre de objeto, en el orden en que se ven.
    function visibles(item, nombre) {
        const out = [];
        const mirar = it => {
            for (let i = 0; i < it.children.length; i++) {
                const c = it.children[i];
                if (c.objectName === nombre && c.visible)
                    out.push(c);
                mirar(c);
            }
        };
        mirar(item);
        return out;
    }

    function uno(item, nombre) {
        const l = visibles(item, nombre);
        compare(l.length, 1, nombre);
        return l[0];
    }

    function filas(s) {
        return visibles(s, "fila").sort((a, b) => a.y - b.y);
    }

    function textos(s) {
        return filas(s).map(f => f.label + " | " + f.desc);
    }

    function clic(item) {
        wait(50);
        mouseClick(item);
    }

    function boton(fila) {
        return uno(fila, "accion");
    }

    function escribir(campo, texto) {
        const entrada = findChild(campo, "entrada");
        mouseClick(campo);
        verify(entrada.activeFocus);
        for (let i = 0; i < texto.length; i++)
            keyClick(texto[i]);
    }

    function test_red_watches_net_while_it_exists() {
        const s = createTemporaryObject(cRed, caso);
        compare(pedidos(), [{ cmd: "watch", source: "net" }]);
        s.destroy();
        tryVerify(() => pedidos().length === 2);
        compare(pedidos()[1], { cmd: "unwatch", source: "net" });
    }

    function test_red_rows_switch_and_cable() {
        const s = crear(cRed);
        red(true, [ap("Cafe", 30, false), ap("Casa", 50, true, true), ap("Vecino", 80, true)], "ethernet");
        tryCompare(uno(s, "ethernet"), "desc", "Conectado");
        tryVerify(() => textos(s).join() === ["Casa | Conectada", "Vecino | Con clave", "Cafe | Abierta"].join());
        verify(!filas(s)[0].first);
        tryVerify(() => filas(s)[2].last);
        clic(boton(filas(s)[0]));
        compare(pedidosDe("wifi_disconnect").length, 1);

        clic(uno(s, "wifi"));
        compare(pedidosDe("wifi_radio"), [{ cmd: "wifi_radio", on: false }]);
        red(false, [], "none");
        compare(filas(s).length, 0);
        compare(uno(s, "ethernet").desc, "Sin cable");
        tryVerify(() => uno(s, "wifi-fila").last);
    }

    function test_open_network_connects_directly() {
        const s = crear(cRed);
        red(true, [ap("Cafe", 30, false)]);
        clic(boton(filas(s)[0]));
        compare(pedidosDe("wifi_connect"), [{ cmd: "wifi_connect", ssid: "Cafe", password: null }]);
        compare(visibles(s, "clave").length, 0);
    }

    function test_secure_network_sends_password_only_with_the_button() {
        const s = crear(cRed);
        red(true, [ap("Vecino", 80, true), ap("Cafe", 30, false)]);
        clic(boton(filas(s)[0]));
        compare(pedidosDe("wifi_connect").length, 0);
        const campo = uno(s, "clave");
        verify(campo.password);
        compare(campo.placeholder, "Contraseña");
        // Debajo de su red y antes de la siguiente.
        const fila = uno(s, "fila-clave");
        tryVerify(() => fila.y > filas(s)[0].y && fila.y < filas(s)[1].y);

        // Toma el foco al abrirse.
        tryVerify(() => findChild(campo, "entrada").activeFocus);
        for (const c of "secreta1")
            keyClick(c);
        // Enter no manda la contraseña: solo el botón.
        keyClick(Qt.Key_Return);
        compare(pedidosDe("wifi_connect").length, 0);

        // Las lecturas nuevas reordenan sin borrar lo escrito.
        red(true, [ap("Vecino", 20, true), ap("Cafe", 90, false), ap("Otra", 95, true)]);
        tryVerify(() => filas(s).length === 3);
        compare(uno(s, "clave"), campo);
        compare(campo.text, "secreta1");
        verify(findChild(campo, "entrada").activeFocus);
        tryVerify(() => fila.y > filas(s)[2].y);
        tryVerify(() => fila.last && !filas(s)[2].last);
        compare(pedidosDe("wifi_connect").length, 0);

        clic(uno(s, "conectar-clave"));
        compare(pedidosDe("wifi_connect"), [{ cmd: "wifi_connect", ssid: "Vecino", password: "secreta1" }]);
        tryVerify(() => visibles(s, "clave").length === 0);
        compare(pedidosDe("wifi_connect").length, 1);
    }

    function error(source, msg) {
        Stub.proceso.stdout.read(JSON.stringify({ ev: "error", source: source, msg: msg }));
    }

    function pedirClave(s) {
        clic(boton(filas(s)[0]));
        const campo = uno(s, "clave");
        tryVerify(() => findChild(campo, "entrada").activeFocus);
        return campo;
    }

    function test_empty_password_uses_the_saved_profile() {
        const s = crear(cRed);
        red(true, [ap("Vecino", 80, true)]);
        pedirClave(s);
        clic(uno(s, "conectar-clave"));
        compare(pedidosDe("wifi_connect"), [{ cmd: "wifi_connect", ssid: "Vecino", password: null }]);
    }

    function test_escape_closes_the_password_without_sending() {
        const s = crear(cRed);
        red(true, [ap("Vecino", 80, true)]);
        pedirClave(s);
        keyClick("a");
        keyClick(Qt.Key_Escape);
        tryVerify(() => visibles(s, "clave").length === 0);
        compare(pedidosDe("wifi_connect").length, 0);
    }

    function test_connection_failure_shows_on_the_network_row() {
        const s = crear(cRed);
        red(true, [ap("Vecino", 80, true), ap("Cafe", 30, false)]);
        tryVerify(() => filas(s).length === 2);
        pedirClave(s);
        keyClick("x");
        clic(uno(s, "conectar-clave"));
        tryVerify(() => visibles(s, "clave").length === 0);
        ignoreWarning(/no se pudo conectar a Vecino/);
        error("net", "no se pudo conectar a Vecino: clave incorrecta");
        compare(filas(s)[0].desc, "no se pudo conectar a Vecino: clave incorrecta");
        verify(Qt.colorEqual(filas(s)[0].descColor, Theme.err));
        compare(filas(s)[1].desc, "Abierta");
        // Los errores de otros no se muestran acá.
        ignoreWarning(/otra cosa/);
        error("night", "otra cosa");
        compare(filas(s)[0].desc, "no se pudo conectar a Vecino: clave incorrecta");
        // El próximo intento lo borra.
        clic(boton(filas(s)[1]));
        compare(filas(s)[0].desc, "Con clave");
        verify(Qt.colorEqual(filas(s)[0].descColor, Theme.dim));
    }

    function test_radio_failure_shows_on_the_switch_row() {
        const s = crear(cRed);
        red(true, []);
        clic(uno(s, "wifi"));
        ignoreWarning(/no se pudo apagar/);
        error("net", "no se pudo apagar el wifi: x");
        compare(uno(s, "wifi-fila").desc, "no se pudo apagar el wifi: x");
        clic(uno(s, "wifi"));
        compare(uno(s, "wifi-fila").desc, "");
    }

    function test_unpaired_device_pairs_trusts_and_connects() {
        const a = createTemporaryObject(cAdaptador, caso);
        const nuevo = createTemporaryObject(cAparato, caso, { address: "9", name: "Parlante" });
        Qs.Bluetooth.devices = { values: [nuevo] };
        Qs.Bluetooth.defaultAdapter = a;
        const s = crear(cBt);
        tryVerify(() => filas(s).length === 1);
        clic(boton(filas(s)[0]));
        compare(nuevo.llamadas, ["pair"]);
        compare(filas(s)[0].desc, "Vinculando…");
        // Otro toque mientras tanto no repite el pedido.
        clic(boton(filas(s)[0]));
        compare(nuevo.llamadas, ["pair"]);
        // BlueZ puede avisar el fin del pedido antes que `paired`.
        nuevo.pairing = false;
        nuevo.paired = true;
        compare(nuevo.llamadas, ["pair", "connect"]);
        verify(nuevo.trusted);
        compare(filas(s)[0].desc, "Vinculado");
    }

    function test_failed_pairing_goes_back_to_available() {
        const a = createTemporaryObject(cAdaptador, caso);
        const nuevo = createTemporaryObject(cAparato, caso, { address: "9", name: "Parlante" });
        Qs.Bluetooth.devices = { values: [nuevo] };
        Qs.Bluetooth.defaultAdapter = a;
        const s = crear(cBt);
        tryVerify(() => filas(s).length === 1);
        clic(boton(filas(s)[0]));
        nuevo.pairing = false;
        tryVerify(() => filas(s)[0].desc === "Disponible", 4000);
        // Vinculado después por otro lado: no se conecta solo.
        nuevo.paired = true;
        compare(nuevo.llamadas, ["pair"]);
    }

    function test_password_row_closes_with_wifi_off() {
        const s = crear(cRed);
        red(true, [ap("Vecino", 80, true)]);
        clic(boton(filas(s)[0]));
        uno(s, "clave");
        red(false, []);
        red(true, [ap("Vecino", 80, true)]);
        tryVerify(() => filas(s).length === 1);
        compare(visibles(s, "clave").length, 0);
    }

    function test_bluetooth_without_adapter() {
        const s = crear(cBt);
        compare(uno(s, "sin-bluetooth").text, "No hay Bluetooth en esta compu.");
        compare(visibles(s, "bt-fila").length, 0);
    }

    function test_bluetooth_off_shows_no_rows() {
        const a = createTemporaryObject(cAdaptador, caso, { enabled: false });
        Qs.Bluetooth.devices = { values: [createTemporaryObject(cAparato, caso, { address: "1", name: "Joystick", paired: true })] };
        Qs.Bluetooth.defaultAdapter = a;
        const s = crear(cBt);
        compare(filas(s).length, 0);
        compare(visibles(s, "buscar-fila").length, 0);
        compare(visibles(s, "sin-bluetooth").length, 0);
        clic(uno(s, "bt"));
        verify(a.enabled);
        tryVerify(() => filas(s).length === 1);
        uno(s, "buscar-fila");
    }

    function test_bluetooth_rows_and_search() {
        const a = createTemporaryObject(cAdaptador, caso);
        const pad = createTemporaryObject(cAparato, caso, { address: "1", name: "Joystick", paired: true, icon: "input-gaming" });
        const auris = createTemporaryObject(cAparato, caso, { address: "2", name: "Auriculares", connected: true, paired: true, batteryAvailable: true, battery: .8, icon: "audio-headset" });
        Qs.Bluetooth.devices = { values: [pad, auris] };
        Qs.Bluetooth.defaultAdapter = a;
        const s = crear(cBt);
        tryVerify(() => textos(s).join() === ["Auriculares | Conectado, batería al 80 %", "Joystick | Vinculado"].join());
        compare(filas(s).map(f => f.icono), ["headphones", "bluetooth"]);
        clic(boton(filas(s)[0]));
        clic(boton(filas(s)[1]));
        compare(auris.llamadas, ["disconnect"]);
        compare(pad.llamadas, ["connect"]);

        // La fila sigue el estado del aparato.
        pad.connected = true;
        auris.connected = false;
        tryVerify(() => textos(s)[0] === "Joystick | Conectado");
        compare(textos(s)[1], "Auriculares | Vinculado");
        // Las esquinas siguen al nuevo orden (la última es "Buscar dispositivos").
        tryVerify(() => !filas(s)[0].first && !filas(s)[1].last && uno(s, "buscar-fila").last);

        const buscar = uno(uno(s, "buscar-fila"), "buscar-btn");
        compare(buscar.text, "Buscar");
        clic(buscar);
        verify(a.discovering);
        compare(buscar.text, "Parar");
        clic(buscar);
        verify(!a.discovering);

        // Al salir de la sección se corta la búsqueda que empezó acá.
        clic(buscar);
        s.destroy();
        tryVerify(() => !a.discovering);
    }
}
