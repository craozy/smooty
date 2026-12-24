import QtQuick
import QtTest
import Quickshell.Io
import Quickshell.Services.Mpris
import Quickshell.Services.Pipewire
import Quickshell.Services.UPower
import "../core"
import "../bar"
import "../bar/islands.js" as I
import "../widgets/widgets.js" as W

// Los estilos de las islas de música, estado (red, volumen y batería) y sistema.
TestCase {
    id: caso
    name: "EstilosMusicaEstado"
    when: windowShown
    width: 600
    height: 200
    visible: true

    Component {
        id: cMusica
        Music {}
    }

    Component {
        id: cEstado
        Status {}
    }

    Component {
        id: cSistema
        Sys {}
    }

    Component {
        id: cReproductor
        MprisPlayer {
            trackTitle: "De verdad"
            isPlaying: true
            length: 200
            position: 50
        }
    }

    readonly property var cancion: ({ title: "Zamba", progress: .4, playing: true, colors: ["#ff0000", "#0000ff"] })
    readonly property var estado: ({ net: "wifi", wifi: 70, volume: 45, battery: 78 })
    readonly property var sistema: ({ cpu: 30, gpu: 50, history: [10, 20, 30, 40] })

    readonly property bool sinIconos: Qt.createComponent("../bar/Icon.qml").status === Component.Error

    // Con Qt < 6.7 Icon.qml no carga: el aviso de cada ícono que se carga es esperado.
    function iconos(n) {
        if (sinIconos)
            for (let i = 0; i < n; i++)
                ignoreWarning(new RegExp("variableAxes"));
    }

    function hijo(item, nombre) {
        if (item.objectName === nombre)
            return item;
        for (const lista of [item.children || [], item.resources || []]) {
            for (let i = 0; i < lista.length; i++) {
                const r = hijo(lista[i], nombre);
                if (r)
                    return r;
            }
        }
        return null;
    }

    // Visible de verdad: el item y todos los de arriba, hasta la isla.
    function seVe(item) {
        for (let i = item; i !== null; i = i.parent) {
            if (!i.visible)
                return false;
        }
        return item !== null;
    }

    // Los colores del tinte con el tono `h`, como `--mh` del prototipo.
    function tintes(h) {
        return [Qt.color(W.oklch(.66, .17, h + 40)), Qt.color(W.oklch(.52, .16, h))];
    }

    function pedidos(cmd) {
        const r = Stub.proceso.escrito.map(l => JSON.parse(l)).filter(c => cmd.indexOf(c.cmd) >= 0);
        Stub.proceso.escrito = [];
        return r;
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function initTestCase() {
        verify(Core.net !== null);
    }

    function init() {
        Mpris.players = { values: [] };
        Config.set("bateria", "si");
        Config.set("volnum", "si");
        Config.set("cancion", "si");
        // Después de Config.set: cada cambio de la config vuelve a poner `still` según `calma`.
        Motion.still = true;
        UPower.displayDevice.isLaptopBattery = false;
        UPower.displayDevice.isPresent = false;
        Stub.proceso.escrito = [];
    }

    function cleanup() {
        Motion.still = false;
    }

    // Música.

    function test_musica_mini_muestra_el_progreso_en_un_anillo() {
        const m = createTemporaryObject(cMusica, caso, { look: "mini", sample: cancion });
        verify(m.shown);
        const anillo = hijo(m, "anillo");
        verify(seVe(anillo));
        compare(anillo.value, .4);
        verify(!hijo(m, "cancion").visible);
        verify(!hijo(m, "eq").visible);
        verify(!hijo(m, "tinte").visible);
        // Lo que ocupa es la portada con su anillo.
        compare(m.full, m.natural([hijo(m, "mini").width]));
        compare(Object.keys(m.parts).length, 0);
    }

    function test_musica_ambiente_tine_detras_del_titulo() {
        const m = createTemporaryObject(cMusica, caso, { look: "ambiente", sample: cancion });
        const tinte = hijo(m, "tinte");
        verify(seVe(tinte));
        // El tono es el del color más vivo de la muestra.
        const esperado = tintes(I.vividHue([Qt.color("#ff0000"), Qt.color("#0000ff")]));
        compare(tinte.a, esperado[0]);
        compare(tinte.b, esperado[1]);
        const titulo = hijo(m, "cancion");
        verify(titulo.visible);
        compare(titulo.text, "Zamba");
        verify(!hijo(m, "mini").visible);
        // El tinte no ocupa lugar: mide lo mismo que Clásico.
        const clasico = createTemporaryObject(cMusica, caso, { look: "clasico", sample: cancion });
        compare(m.full, clasico.full);
        compare(titulo.x, hijo(clasico, "cancion").x);
    }

    function test_musica_clasico_y_desconocido() {
        for (const look of ["clasico", "raro"]) {
            const m = createTemporaryObject(cMusica, caso, { look: look, sample: cancion });
            compare(m.style, "clasico");
            verify(hijo(m, "eq").visible);
            verify(hijo(m, "cancion").visible);
            verify(!hijo(m, "tinte").visible);
            verify(!hijo(m, "mini").visible);
        }
    }

    function test_musica_por_defecto_sigue_la_config() {
        Config.set("musica", "mini");
        const m = createTemporaryObject(cMusica, caso, { sample: cancion });
        compare(m.style, "mini");
        Config.set("musica", "clasico");
        compare(m.style, "clasico");
    }

    function test_musica_con_muestra_no_lee_el_reproductor() {
        const r = createTemporaryObject(cReproductor, caso);
        Mpris.players = { values: [r] };
        const m = createTemporaryObject(cMusica, caso, { sample: cancion });
        compare(hijo(m, "cancion").text, "Zamba");
        compare(m.player, null);
        // Sin muestra, el reproductor de verdad; sin reproductor no se muestra.
        const real = createTemporaryObject(cMusica, caso, { look: "mini" });
        compare(hijo(real, "cancion").text, "De verdad");
        compare(hijo(real, "anillo").value, .25);
        Mpris.players = { values: [] };
        verify(!real.shown);
    }

    function test_musica_ambiente_de_verdad_toma_los_colores_de_la_tapa() {
        const r = createTemporaryObject(cReproductor, caso, { trackArtUrl: "https://x/tapa.jpg" });
        Mpris.players = { values: [r] };
        const m = createTemporaryObject(cMusica, caso, { look: "ambiente" });
        // Una tapa de la red no se lee: los colores son los de la tapa armada con el título.
        const armada = tintes(W.coverSpec("De verdad").h);
        const tinte = hijo(m, "tinte");
        compare(tinte.a, armada[0]);
        compare(tinte.b, armada[1]);
        const q = hijo(m, "colores");
        compare(String(q.source), "");
        // Una tapa en un archivo, sí: el tono de su color más vivo, con las mismas cuentas.
        r.trackArtUrl = "file:///tmp/tapa.png";
        compare(String(q.source), "file:///tmp/tapa.png");
        const leidos = [Qt.color("#808080"), Qt.color("#2a8f3c")];
        q.colors = leidos;
        const deLaTapa = tintes(I.vividHue(leidos));
        compare(tinte.a, deLaTapa[0]);
        compare(tinte.b, deLaTapa[1]);
        // Como el de Quickshell, el cuantizador sin imagen se queda con los colores de antes:
        // una tapa de la red después de una en archivo vuelve a la tapa armada.
        r.trackArtUrl = "https://x/otra.jpg";
        compare(String(q.source), "");
        compare(q.colors.length, 2);
        compare(tinte.a, armada[0]);
        compare(tinte.b, armada[1]);
        Mpris.players = { values: [] };
    }

    function test_musica_ambiente_cambia_el_tono_con_movimiento() {
        const m = createTemporaryObject(cMusica, caso, { look: "ambiente", sample: cancion });
        const tinte = hijo(m, "tinte");
        const verde = { title: "Otra", progress: 0, playing: false, colors: ["#2a8f3c"] };
        const fin = tintes(I.vividHue([Qt.color("#2a8f3c")]));
        // Quieto: salta al tono nuevo.
        m.sample = verde;
        compare(tinte.a, fin[0]);
        m.sample = cancion;
        // Con movimiento, gira de a poco y termina en el tono nuevo.
        Motion.still = false;
        m.sample = verde;
        verify(!Qt.colorEqual(tinte.a, fin[0]));
        // Los dos colores pueden llegar a su hex final en distinto momento.
        tryCompare(tinte, "a", fin[0], 2000);
        tryCompare(tinte, "b", fin[1], 2000);
    }

    // Estado.

    function test_estado_texto_cada_icono_con_su_porcentaje() {
        iconos(3);
        const s = createTemporaryObject(cEstado, caso, { look: "texto", sample: estado });
        const esperado = { red: ["wifi", "70 %"], volumen: ["volume_up", "45 %"], bateria: ["battery_5_bar", "78 %"] };
        for (const k in esperado) {
            const g = hijo(s, k);
            verify(g.visible, k);
            compare(hijo(g, "icono").text, esperado[k][0]);
            const n = hijo(g, "numero");
            verify(n.visible, k);
            compare(n.text, esperado[k][1]);
            verify(!hijo(g, "anillo").visible);
        }
    }

    function test_estado_anillo_un_anillo_por_valor() {
        iconos(3);
        const s = createTemporaryObject(cEstado, caso, { look: "anillo", sample: estado });
        const esperado = { red: .7, volumen: .45, bateria: .78 };
        for (const k in esperado) {
            const g = hijo(s, k);
            verify(g.visible, k);
            const a = hijo(g, "anillo");
            verify(a.visible, k);
            compare(a.value, esperado[k]);
            verify(!hijo(g, "numero").visible, k);
        }
        compare(Object.keys(s.parts).length, 0);
    }

    function test_estado_iconos_como_antes() {
        iconos(3);
        const s = createTemporaryObject(cEstado, caso, { look: "iconos", sample: estado });
        verify(!hijo(hijo(s, "red"), "numero").visible);
        verify(!hijo(hijo(s, "bateria"), "numero").visible);
        const vol = hijo(hijo(s, "volumen"), "numero");
        verify(vol.visible);
        compare(vol.text, "45 %");
        verify("#volp" in s.parts);
        // `fit()` puede esconder el número sin que cambie el ancho entero.
        const ancho = s.full;
        s.cut = ["#volp"];
        verify(!vol.visible);
        compare(s.full, ancho);
        s.cut = [];
        Config.set("volnum", "no");
        verify(!vol.visible);
        verify(!("#volp" in s.parts));
    }

    function test_estado_desconocido_es_iconos() {
        iconos(3);
        const s = createTemporaryObject(cEstado, caso, { look: "raro", sample: estado });
        compare(s.style, "iconos");
        Config.set("estado", "anillo");
        iconos(3);
        const t = createTemporaryObject(cEstado, caso, { sample: estado });
        compare(t.style, "anillo");
        Config.set("estado", "iconos");
    }

    function test_bateria_se_ve_solo_si_esta_y_se_pide() {
        iconos(3);
        const s = createTemporaryObject(cEstado, caso, { look: "texto", sample: estado });
        const bat = hijo(s, "bateria");
        verify(bat.visible);
        const con = s.full;
        Config.set("bateria", "no");
        verify(!bat.visible);
        verify(s.full < con);
        iconos(1);
        Config.set("bateria", "si");
        verify(bat.visible);
        s.sample = { net: "wifi", wifi: 70, volume: 45, battery: null };
        verify(!bat.visible);
    }

    function test_bateria_de_verdad_viene_de_upower() {
        iconos(1);
        const s = createTemporaryObject(cEstado, caso, { look: "texto" });
        const bat = hijo(s, "bateria");
        // Sin batería (una PC de escritorio) no aparece.
        verify(!bat.visible);
        iconos(1);
        UPower.displayDevice.percentage = .5;
        UPower.displayDevice.isPresent = true;
        UPower.displayDevice.isLaptopBattery = true;
        verify(bat.visible);
        compare(hijo(bat, "numero").text, "50 %");
        compare(hijo(bat, "icono").text, "battery_3_bar");
        UPower.displayDevice.isPresent = false;
        verify(!bat.visible);
    }

    // La rueda sobre el volumen.

    QtObject {
        id: audio
        property bool muted: false
        property real volume: .4
    }

    SignalSpy {
        id: osd
        target: Panels
        signalName: "flashed"
    }

    // La isla de verdad con la salida al 40 %, y girar la rueda en el medio de uno de sus valores.
    function conSalida(look) {
        audio.muted = false;
        audio.volume = .4;
        Pipewire.defaultAudioSink = { id: 1, ready: true, audio: audio };
        evento({ ev: "network", available: true, wifi: true, kind: "wifi", ssid: "casa", signal: 70, networks: [] });
        const s = createTemporaryObject(cEstado, caso, { look: look });
        waitForRendering(s);
        osd.clear();
        return s;
    }

    function girar(s, valor, delta) {
        const v = hijo(s, valor);
        const p = v.mapToItem(s, v.width / 2, 0);
        // Casi en el borde de la barra: vale todo el alto.
        mouseWheel(s, p.x, 2, 0, delta);
    }

    function test_rueda_cambia_el_volumen_data() {
        return [{ tag: "iconos" }, { tag: "texto" }, { tag: "anillo" }];
    }

    function test_rueda_cambia_el_volumen(d) {
        iconos(2);
        const s = conSalida(d.tag);
        girar(s, "volumen", 120);
        fuzzyCompare(audio.volume, .45, .001);
        compare(osd.count, 1);
        compare(osd.signalArguments[0][0], "osd");
        girar(s, "volumen", -240);
        fuzzyCompare(audio.volume, .35, .001);
        compare(Panels.current, "");
        Pipewire.defaultAudioSink = null;
    }

    function test_rueda_solo_sobre_el_volumen() {
        iconos(2);
        const s = conSalida("texto");
        verify(hijo(s, "red").visible);
        girar(s, "red", 120);
        compare(audio.volume, .4);
        compare(osd.count, 0);
        Pipewire.defaultAudioSink = null;
    }

    function test_rueda_silencio_y_puntas() {
        iconos(2);
        const s = conSalida("iconos");
        audio.muted = true;
        girar(s, "volumen", -120);
        verify(audio.muted);
        fuzzyCompare(audio.volume, .35, .001);
        girar(s, "volumen", 120);
        verify(!audio.muted);
        wait(450);
        audio.volume = 1;
        osd.clear();
        girar(s, "volumen", 120);
        compare(audio.volume, 1);
        // Ya estaba al máximo: el OSD se ve igual.
        compare(osd.count, 1);
        Pipewire.defaultAudioSink = null;
    }

    function test_rueda_con_un_panel_abierto_no_muestra_el_osd() {
        iconos(2);
        const s = conSalida("iconos");
        Panels.toggle("dash", "DP-1");
        girar(s, "volumen", 120);
        fuzzyCompare(audio.volume, .45, .001);
        compare(osd.count, 0);
        Panels.close();
        Pipewire.defaultAudioSink = null;
    }

    // PipeWire todavía no contestó: los pasos siguientes no se pierden.
    function test_rueda_sigue_desde_lo_pedido() {
        iconos(2);
        const s = conSalida("iconos");
        girar(s, "volumen", 120);
        audio.volume = .4;
        girar(s, "volumen", 120);
        fuzzyCompare(audio.volume, .5, .001);
        wait(450);
        audio.volume = .2;
        girar(s, "volumen", 120);
        fuzzyCompare(audio.volume, .25, .001);
        Pipewire.defaultAudioSink = null;
    }

    function test_rueda_sin_salida_o_con_muestra() {
        iconos(5);
        const s = createTemporaryObject(cEstado, caso, { look: "iconos" });
        waitForRendering(s);
        osd.clear();
        girar(s, "volumen", 120);
        const m = createTemporaryObject(cEstado, caso, { sample: estado });
        waitForRendering(m);
        girar(m, "volumen", 120);
        compare(osd.count, 0);
    }

    function test_estado_mira_la_red_solo_sin_muestra() {
        iconos(3);
        const m = createTemporaryObject(cEstado, caso, { sample: estado });
        compare(pedidos(["watch", "unwatch"]), []);
        m.destroy();
        wait(20);
        compare(pedidos(["watch", "unwatch"]), []);
        iconos(1);
        const s = createTemporaryObject(cEstado, caso);
        compare(pedidos(["watch", "unwatch"]), [{ cmd: "watch", source: "net" }]);
        s.destroy();
        wait(20);
        compare(pedidos(["watch", "unwatch"]), [{ cmd: "unwatch", source: "net" }]);
    }

    // Sistema.

    function test_sistema_onda_dibuja_la_historia() {
        iconos(2);
        const s = createTemporaryObject(cSistema, caso, { look: "onda", sample: sistema });
        verify(s.shown);
        const cpu = hijo(s, "cpu");
        const onda = hijo(cpu, "onda");
        verify(onda.visible);
        compare(onda.line, I.spark([10, 20, 30, 40], onda.width, onda.height).line);
        compare(onda.area, I.spark([10, 20, 30, 40], onda.width, onda.height).area);
        verify(!hijo(cpu, "numero").visible);
        // La GPU dibuja lo que fue llegando: una sola lectura todavía no es una línea.
        const ondaGpu = hijo(hijo(s, "gpu"), "onda");
        verify(ondaGpu.visible);
        compare(ondaGpu.line, "");
        s.sample = { cpu: 35, gpu: 70, history: [10, 20, 30, 40, 35] };
        compare(ondaGpu.line, I.spark([50, 70], ondaGpu.width, ondaGpu.height).line);
        compare(onda.line, I.spark([10, 20, 30, 40, 35], onda.width, onda.height).line);
        // Con la historia de la GPU en la muestra, dibuja esa, al mismo paso que la CPU.
        s.sample = { cpu: 35, gpu: 70, history: [10, 20, 30, 40, 35], gpuHistory: [60, 65, 70] };
        compare(ondaGpu.line, I.spark([60, 65, 70], ondaGpu.width, ondaGpu.height).line);
    }

    function test_sistema_anillo_y_texto() {
        iconos(2);
        const a = createTemporaryObject(cSistema, caso, { look: "anillo", sample: sistema });
        compare(hijo(hijo(a, "cpu"), "anillo").value, .3);
        compare(hijo(hijo(a, "gpu"), "anillo").value, .5);
        verify(!hijo(hijo(a, "cpu"), "numero").visible);
        iconos(2);
        const t = createTemporaryObject(cSistema, caso, { look: "texto", sample: sistema });
        const n = hijo(hijo(t, "cpu"), "numero");
        verify(n.visible);
        compare(n.text, "30 %");
        compare(hijo(hijo(t, "gpu"), "numero").text, "50 %");
        verify(!hijo(hijo(t, "cpu"), "anillo").visible);
        verify(!hijo(hijo(t, "cpu"), "onda").visible);
        // Sin GPU queda solo la CPU.
        t.sample = { cpu: 12, gpu: null, history: [] };
        verify(!hijo(t, "gpu").visible);
        compare(hijo(hijo(t, "cpu"), "numero").text, "12 %");
    }

    function test_sistema_desconocido_es_texto() {
        iconos(2);
        const s = createTemporaryObject(cSistema, caso, { look: "raro", sample: sistema });
        compare(s.style, "texto");
        verify(hijo(hijo(s, "cpu"), "numero").visible);
    }

    function test_sistema_con_muestra_no_pide_nada() {
        iconos(2);
        const s = createTemporaryObject(cSistema, caso, { sample: sistema });
        verify(s.shown);
        compare(pedidos(["watch", "unwatch"]), []);
        s.cut = ["#p-sys"];
        s.cut = [];
        s.destroy();
        wait(20);
        compare(pedidos(["watch", "unwatch"]), []);
    }
}
