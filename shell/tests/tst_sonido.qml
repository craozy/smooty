import QtQuick
import QtTest
import Quickshell.Io
import Quickshell.Services.Pipewire
import "../core"
import "../settings/sections"

// Ajustes → Sonido, con nodos de mentira en el stub de Pipewire.
TestCase {
    id: caso
    name: "Sonido"
    when: windowShown
    width: 800
    height: 1600
    visible: true

    component Audio: QtObject {
        property real volume: .5
        property bool muted: false
    }

    component Nodo: QtObject {
        property string name: ""
        property string description: ""
        property string nickname: ""
        property bool isSink: true
        property bool isStream: false
        // Las banderas de `PwNodeType`; 0 si el test no las necesita.
        property int type: 0
        property var properties: ({})
        property var audio: Audio {}
    }

    Nodo { id: parlantes; name: "alsa_output.pci"; description: "Parlantes" }
    Nodo { id: auriculares; name: "bluez_output.1"; description: "Auriculares" }
    Nodo { id: micro; name: "alsa_input.usb"; description: "Micrófono USB"; isSink: false }
    Nodo { id: musica; name: "mpv"; isStream: true; properties: ({ "application.name": "Música" }) }
    Nodo { id: juego; name: "juego"; isStream: true }
    // `Audio/Duplex`: Audio | Source | Sink.
    Nodo { id: duplex; name: "alsa.duplex"; description: "Placa dúplex"; type: 25 }

    Component {
        id: sonido

        Sonido {
            width: 700
        }
    }

    property var seccion: null

    function initTestCase() {
        verify(Core);
        Stub.archivo.disco = '{}';
        Stub.archivo.loaded();
    }

    function init() {
        Config.set("mas", 0);
        Config.set("ruido", 0);
        evento(true);
        for (const n of [parlantes, auriculares, micro, musica, juego]) {
            n.audio.volume = .5;
            n.audio.muted = false;
        }
        Pipewire.nodes = { values: [parlantes, auriculares, micro, musica] };
        Pipewire.defaultAudioSink = parlantes;
        Pipewire.defaultAudioSource = micro;
        Pipewire.preferredDefaultAudioSink = null;
        Pipewire.preferredDefaultAudioSource = null;
        seccion = createTemporaryObject(sonido, caso);
        verify(seccion);
        waitForRendering(seccion);
    }

    function evento(disponible) {
        Stub.proceso.stdout.read(JSON.stringify({ ev: "ruido", available: disponible, on: false }));
    }

    // Todos los descendientes a la vista con ese nombre, en orden.
    function todos(item, nombre, out) {
        out = out || [];
        for (let i = 0; i < item.children.length; i++) {
            const c = item.children[i];
            if (!c.visible)
                continue;
            if (c.objectName === nombre)
                out.push(c);
            todos(c, nombre, out);
        }
        return out;
    }

    function uno(item, nombre) {
        const l = todos(item, nombre);
        compare(l.length, 1, nombre);
        return l[0];
    }

    // Aprieta el deslizador en su extremo derecho: el 100 %.
    function alTope(fila) {
        const barra = uno(fila, "barra");
        mouseClick(barra, barra.width - 1, barra.height / 2);
    }

    function test_filas() {
        const salidas = todos(seccion, "salida-fila");
        compare(salidas.length, 2);
        compare(salidas.map(f => f.label), ["Parlantes", "Auriculares"]);
        compare(salidas.map(f => f.desc), ["Salida analógica", "Bluetooth"]);
        compare(salidas.map(f => uno(f, "usar").text), ["En uso", "Usar"]);
        compare(salidas.map(f => uno(f, "usar").kind), ["p", ""]);
        // Los grupos dan forma a las filas generadas.
        compare(salidas.map(f => f.first), [true, false]);
        compare(salidas.map(f => f.last), [false, false]);
        compare(todos(seccion, "app-fila").length, 1);
        compare(uno(seccion, "app").label, "Música");
        compare(todos(seccion, "entrada-fila").map(f => f.label), ["Micrófono USB"]);
        compare(todos(seccion, "sin-apps").length, 0);
    }

    function test_salida_que_aparece_despues() {
        Pipewire.nodes = { values: [] };
        waitForRendering(seccion);
        compare(uno(seccion, "general").first, true);
        Pipewire.nodes = { values: [parlantes, auriculares] };
        tryVerify(() => todos(seccion, "salida-fila")[0].first);
        compare(uno(seccion, "general").first, false);
    }

    function test_sin_flujos() {
        Pipewire.nodes = { values: [parlantes] };
        waitForRendering(seccion);
        compare(todos(seccion, "app-fila").length, 0);
        compare(uno(seccion, "sin-apps").text, "Ninguna app está sonando.");
    }

    function test_usar() {
        mouseClick(uno(todos(seccion, "salida-fila")[1], "usar"));
        compare(Pipewire.preferredDefaultAudioSink, auriculares);
        compare(Pipewire.preferredDefaultAudioSource, null);
        const otro = createTemporaryQmlObject("import QtQuick; QtObject { property string name: 'otro'; property string description: 'Otro'; property string nickname: ''; property bool isSink: false; property bool isStream: false; property var audio: QtObject {} }", caso);
        Pipewire.nodes = { values: [parlantes, micro, otro] };
        waitForRendering(seccion);
        mouseClick(uno(todos(seccion, "entrada-fila")[1], "usar"));
        compare(Pipewire.preferredDefaultAudioSource, otro);
    }

    function test_volumenes() {
        musica.audio.muted = true;
        alTope(uno(seccion, "general"));
        compare(parlantes.audio.volume, 1);
        alTope(uno(seccion, "app-fila"));
        compare(musica.audio.volume, 1);
        compare(musica.audio.muted, false);
        alTope(uno(seccion, "nivel"));
        compare(micro.audio.volume, 1);
    }

    function test_mas_de_cien() {
        mouseClick(uno(seccion, "mas"));
        compare(Config.c.mas, 1);
        alTope(uno(seccion, "general"));
        compare(parlantes.audio.volume, 1.5);
        compare(uno(seccion, "general-opt").valueText, "150 %");
        compare(uno(uno(seccion, "general"), "barra").value, 100);
    }

    function test_reduccion_de_ruido() {
        const sw = uno(seccion, "ruido");
        compare(sw.enabled, true);
        compare(uno(seccion, "ruido-fila").desc, "");
        mouseClick(sw);
        compare(Config.c.ruido, 1);
        compare(sw.checked, true);
        evento(false);
        compare(sw.enabled, false);
        // Muestra el ajuste, no lo que informa el núcleo.
        compare(sw.checked, true);
        compare(uno(seccion, "ruido-fila").desc, "Hace falta noise-suppression-for-voice");
        mouseClick(sw);
        compare(Config.c.ruido, 1);
    }

    function test_seguir_el_mismo_flujo() {
        const fila = uno(seccion, "app-fila");
        musica.properties = { "application.name": "Otra" };
        compare(uno(seccion, "app-fila"), fila);
        compare(uno(fila, "app").label, "Otra");
        musica.properties = { "application.name": "Música" };
    }

    function test_flujo_nuevo_no_corta_el_arrastre() {
        const fila = uno(seccion, "app-fila");
        const salida = todos(seccion, "salida-fila")[0];
        const barra = uno(fila, "barra");
        mousePress(barra, barra.width * .2, barra.height / 2);
        Pipewire.nodes = { values: [parlantes, auriculares, micro, musica, juego] };
        waitForRendering(seccion);
        compare(todos(seccion, "app-fila").length, 2);
        compare(todos(seccion, "app-fila")[0], fila);
        compare(todos(seccion, "salida-fila")[0], salida);
        mouseMove(barra, barra.width - 1, barra.height / 2);
        mouseRelease(barra, barra.width - 1, barra.height / 2);
        compare(musica.audio.volume, 1);
        compare(juego.audio.volume, .5);
        // Irse el otro tampoco rehace la fila.
        Pipewire.nodes = { values: [parlantes, auriculares, micro, musica] };
        compare(uno(seccion, "app-fila"), fila);
    }

    function test_mas_de_cien_puesto_desde_afuera() {
        parlantes.audio.volume = 1.3;
        compare(uno(seccion, "general-opt").valueText, "130 %");
        compare(uno(uno(seccion, "general"), "barra").value, 100);
        // Solo se recorta cuando la persona lo mueve.
        compare(parlantes.audio.volume, 1.3);
        alTope(uno(seccion, "general"));
        compare(parlantes.audio.volume, 1);
    }

    function test_duplex_en_las_dos_listas() {
        Pipewire.nodes = { values: [duplex] };
        waitForRendering(seccion);
        compare(uno(seccion, "salida-fila").desc, "Salida analógica");
        compare(uno(seccion, "entrada-fila").desc, "Entrada");
    }

    function test_dos_flujos_de_la_misma_app() {
        juego.properties = { "application.name": "Música", "media.name": "Radio" };
        musica.properties = { "application.name": "Música", "media.name": "Tema" };
        Pipewire.nodes = { values: [musica, juego] };
        waitForRendering(seccion);
        compare(todos(seccion, "app").map(a => a.label), ["Música · Tema", "Música · Radio"]);
        juego.properties = { "application.name": "Juego" };
        compare(todos(seccion, "app").map(a => a.label), ["Música", "Juego"]);
        juego.properties = ({});
        musica.properties = { "application.name": "Música" };
    }
}
