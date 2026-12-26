import QtQuick
import QtTest
import Quickshell
import Quickshell.Bluetooth
import Quickshell.Io
import "../core"
import "../bar"
import "../panels"

// Los auriculares Bluetooth en el estado: se ven si informan batería (el de menor batería, con
// varios), en el estilo elegido, en el Centro de control, y avisan al bajar a 15 %.
TestCase {
    id: caso
    name: "Auriculares"
    when: windowShown
    width: 700
    height: 900
    visible: true

    Component {
        id: cEstado
        Status {}
    }

    Component {
        id: cControl
        Control {
            width: 430
        }
    }

    // Como un BluetoothDevice de Quickshell: la batería de 0 a 1.
    Component {
        id: cAparato

        QtObject {
            property string name: "Buds"
            property string address: "00:11"
            property string icon: "audio-headset"
            property bool connected: true
            property bool paired: true
            property bool batteryAvailable: true
            property real battery: .8
        }
    }

    readonly property bool sinIconos: Qt.createComponent("../bar/Icon.qml").status === Component.Error

    function iconos(n) {
        if (sinIconos)
            for (let i = 0; i < n; i++)
                ignoreWarning(new RegExp("Icon\\.qml.*variableAxes"));
    }

    function aparato(props) {
        return createTemporaryObject(cAparato, caso, props || {});
    }

    function auriculares(isla) {
        return findChild(isla, "auriculares");
    }

    function numero(stat) {
        return findChild(stat, "numero");
    }

    function init() {
        Config.set("lengua", "es");
        Config.set("estado", "iconos");
        Config.set("auris", "ambos");
        Motion.still = true;
        Notifs.clear();
    }

    function cleanup() {
        Bluetooth.devices = { values: [] };
        Motion.still = false;
        Notifs.clear();
    }

    function test_estilos_con_muestra() {
        // Red, volumen, auriculares y batería; los auriculares otra vez al dejar de ocultarlos.
        iconos(5);
        const e = createTemporaryObject(cEstado, caso, { sample: { net: "wifi", wifi: 70, volume: 50, battery: 80, headphones: 76 } });
        const a = auriculares(e);
        verify(a.visible);
        compare(a.icon, "headphones");
        compare(numero(a).text, "76 %");
        verify(numero(a).visible);
        verify(!a.alert);
        const conNumero = e.full;
        // Solo ícono: sin el número.
        Config.set("auris", "icono");
        compare(a.text, "");
        verify(e.full < conNumero);
        // Texto, también con el número; Anillo, el anillo.
        Config.set("auris", "ambos");
        e.look = "texto";
        compare(a.text, "76 %");
        e.look = "anillo";
        verify(a.ring);
        compare(a.value, 76);
        // Ocultar.
        Config.set("auris", "ocultar");
        verify(!a.visible);
        // Con poca batería, en err.
        Config.set("auris", "ambos");
        e.look = "iconos";
        e.sample = { net: "wifi", wifi: 70, volume: 50, battery: 80, headphones: 15 };
        verify(a.alert);
        compare(numero(a).color, a.th.err);
        // Sin auriculares, nada.
        e.sample = { net: "wifi", wifi: 70, volume: 50, battery: 80 };
        verify(!a.visible);
    }

    function test_si_no_entra_se_esconden_antes_que_el_volumen() {
        iconos(4);
        const e = createTemporaryObject(cEstado, caso, { sample: { net: "wifi", wifi: 70, volume: 50, battery: 80, headphones: 76 } });
        verify("#ghp" in e.parts);
        compare(e.parts["#ghp"], auriculares(e).whole + e.gap);
        e.cut = ["#ghp"];
        verify(!auriculares(e).visible);
    }

    function test_de_bluetooth_el_de_menor_bateria() {
        const buds = aparato({ battery: .4 });
        const casco = aparato({ name: "Casco", address: "00:22", icon: "audio-headphones", battery: .76 });
        const teclado = aparato({ name: "Teclado", address: "00:33", icon: "input-keyboard", battery: .1 });
        const viejos = aparato({ name: "Viejos", address: "00:44", icon: "audio-headphones", batteryAvailable: false });
        Bluetooth.devices = { values: [teclado, casco, viejos, buds] };
        compare(Auriculares.level, 40);
        compare(Auriculares.list.map(h => h.name), ["Buds", "Casco"]);
        // El volumen y los auriculares (sin red ni batería).
        iconos(2);
        const e = createTemporaryObject(cEstado, caso);
        compare(e.auris, 40);
        // Al desconectarse, cuenta el otro; sin ninguno que informe, no se ve.
        buds.connected = false;
        compare(e.auris, 76);
        casco.batteryAvailable = false;
        compare(e.auris, -1);
        verify(!e.withAuris);
    }

    function test_avisa_al_bajar_a_15() {
        // En la shell lo crea shell.qml al arrancar.
        compare(Auriculares.level, -1);
        const buds = aparato({ battery: .3 });
        Bluetooth.devices = { values: [buds] };
        compare(Notifs.count, 0);
        buds.battery = .16;
        compare(Notifs.count, 0);
        buds.battery = .15;
        compare(Notifs.count, 1);
        compare(Notifs.list[0].title, "Auriculares con poca batería: 15 %");
        compare(Notifs.list[0].body, "Guardalos un rato en el estuche para cargarlos");
        // Una vez por bajada: subir un poco (16 %, 18 %) no lo vuelve a armar.
        buds.battery = .12;
        compare(Notifs.count, 1);
        buds.battery = .16;
        buds.battery = .14;
        buds.battery = .18;
        buds.battery = .13;
        compare(Notifs.count, 1);
        // Pasando el 20 %, sí.
        buds.battery = .5;
        buds.battery = .1;
        compare(Notifs.count, 2);
        // Desconectados con poca batería y otra vez conectados, sin cargar: no avisa de nuevo.
        buds.connected = false;
        buds.connected = true;
        compare(Notifs.count, 2);
        // Desconectados, cargados en el estuche y conectados otra vez: se arma.
        buds.connected = false;
        buds.battery = .9;
        buds.connected = true;
        buds.battery = .15;
        compare(Notifs.count, 3);
    }

    function test_centro_de_control() {
        // Los íconos del panel (son 11, como en tst_control_night) y el de los auriculares.
        iconos(12);
        const c = createTemporaryObject(cControl, caso);
        verify(!findChild(c, "auriculares").visible);
        const buds = aparato({ battery: .8 });
        Bluetooth.devices = { values: [buds] };
        verify(findChild(c, "auriculares").visible);
        compare(findChild(findChild(c, "bateria-auriculares"), "nivel").text, "80 %");
        // Con dos, cada uno con su nombre.
        const casco = aparato({ name: "Casco", address: "00:22", battery: .1 });
        Bluetooth.devices = { values: [buds, casco] };
        tryVerify(() => {
            const t = [];
            for (let i = 0; i < c.children.length; i++) {
                const n = findChild(c.children[i], "nivel");
                if (n)
                    t.push(n.text);
            }
            return t.length > 0;
        });
        compare(Auriculares.list.map(h => h.name + " " + h.level), ["Casco 10", "Buds 80"]);
    }
}
