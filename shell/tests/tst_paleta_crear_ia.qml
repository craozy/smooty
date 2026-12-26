import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"

// Apariencia con IA: la paleta por descripción (aplicada al instante, con Deshacer) en Color, y la
// pestaña Crear en Fondo (cuatro opciones; tocar una la pone de fondo).
TestCase {
    id: caso
    name: "ApariencaIA"
    when: windowShown
    width: 900
    height: 3200
    visible: true

    Component {
        id: seccion

        Loader {
            width: 800
        }
    }

    SignalSpy {
        id: espia
        target: Ctl
        signalName: "wallFrom"
    }

    function evento(ev) {
        Stub.proceso.stdout.read(JSON.stringify(ev));
    }

    function mandado(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function todos(item, nombre, lista) {
        const r = lista || [];
        if (item.objectName === nombre && item.visible)
            r.push(item);
        for (let i = 0; i < item.children.length; i++)
            todos(item.children[i], nombre, r);
        return r;
    }

    function uno(item, nombre) {
        const r = todos(item, nombre);
        compare(r.length, 1, nombre);
        return r[0];
    }

    function abrir() {
        const carga = createTemporaryObject(seccion, caso);
        carga.setSource(Qt.resolvedUrl("../settings/sections/Apariencia.qml"));
        verify(carga.item);
        wait(30);
        Stub.proceso.escrito = [];
        return carga.item;
    }

    function funciones(cambios) {
        return Object.assign({}, Config.c.ia.funciones, cambios);
    }

    function initTestCase() {
        verify(Core);
        Stub.proceso.running = true;
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        tryVerify(() => Config.leido);
    }

    function init() {
        for (const k of ["fuente", "tema", "estilo", "modo", "iaPal"])
            Config.set(k, antes[k]);
        Config.set("ia", Object.assign({}, Config.c.ia, { motor: "auto", proveedor: "openai", funciones: funciones({ paleta: 1, crear: 1 }) }));
        Motion.still = true;
        evento({ ev: "ai_status", ollama: "ok", models: ["llama3.2:3b"], cloud: "ok", provider: "openai", images: true });
        evento({ ev: "wallpapers", dir: "/home/prueba/Pictures/Wallpapers", files: [] });
        evento({ ev: "display", pending: "", confirmed: [], outputs: [{ name: "DP-1", make: "", model: "", label: "", mode: { width: 2560, height: 1440, hz: 60 }, modes: [], scale: 1, transform: 0, vrr: "no", vrr_supported: false }] });
        Settings.screen = "DP-1";
        Settings.jump = "";
        IaExtras.paleta = { q: "", busy: false, last: null, engine: "", error: "", undo: false };
        IaExtras.crear = { state: "", q: "", paths: [], error: "" };
        espia.clear();
        Stub.proceso.escrito = [];
    }

    readonly property var antes: ({ fuente: "wallpaper", tema: "jacaranda", estilo: "vibrante", modo: "oscuro", iaPal: [] })

    // ---------- paleta ----------

    function test_paleta_aplicada_al_instante_con_deshacer() {
        const s = abrir();
        const fila = uno(s, "mc-pal");
        compare(fila.label, "Describí tus colores");
        compare(fila.desc, "La IA arma una paleta y la aplica al instante");
        const campo = uno(fila, "campo-paleta");
        compare(campo.placeholder, "atardecer en la playa");
        campo.text = "atardecer en la playa";
        mouseClick(uno(fila, "aplicar-paleta"));
        const pedido = mandado("ai_ask");
        compare(pedido.length, 1);
        compare(pedido[0].task, "paleta");
        compare(pedido[0].json, true);
        compare(pedido[0].messages, [{ role: "user", text: "atardecer en la playa" }]);
        compare(uno(fila, "aplicar-paleta").text, "Pensando…");
        verify(!uno(fila, "aplicar-paleta").enabled);

        evento({ ev: "ai_done", id: pedido[0].id, engine: "local", text: "{\"nombre\":\"Ámbar de atardecer\",\"tono\":45,\"croma\":0.15,\"estilo\":\"vibrante\",\"modo\":null}", error: "" });
        compare(Config.c.fuente, "tema");
        compare(Config.c.tema, "ia");
        compare(Config.c.iaPal, ["Ámbar de atardecer", 45, 0.15]);
        // Los colores se piden con ese tono y croma.
        const paleta = mandado("palette");
        compare(paleta[paleta.length - 1].hue, 45);
        compare(paleta[paleta.length - 1].chroma, 0.15);
        compare(fila.desc, "«atardecer en la playa» → Ámbar de atardecer");
        compare(todos(s, "muestra-paleta").length, 5);
        compare(uno(s, "chip-paleta").engine, "local");
        // El tema aparece entre los fijos.
        const temas = uno(s, "seg-temas");
        compare(temas.current, "ia");
        compare(temas.options[temas.options.length - 1], ["ia", "Ámbar de atardecer"]);

        waitForRendering(s);
        waitForRendering(s);
        mouseClick(uno(s, "deshacer-paleta"));
        compare(Config.c.fuente, "wallpaper");
        compare(Config.c.tema, "jacaranda");
        compare(Config.c.iaPal, []);
        compare(todos(s, "deshacer-paleta").length, 0);

        // Otra vez, y un pedido nuevo que falla no deja las muestras ni el Deshacer de antes.
        mouseClick(uno(fila, "aplicar-paleta"));
        evento({ ev: "ai_done", id: mandado("ai_ask")[1].id, engine: "local", text: "{\"nombre\":\"Ámbar de atardecer\",\"tono\":45,\"croma\":0.15}", error: "" });
        compare(todos(s, "muestra-paleta").length, 5);
        uno(fila, "campo-paleta").text = "algo raro";
        mouseClick(uno(fila, "aplicar-paleta"));
        evento({ ev: "ai_done", id: mandado("ai_ask")[2].id, engine: "local", text: "no sé", error: "" });
        compare(todos(s, "muestra-paleta").length, 0);
        compare(todos(s, "deshacer-paleta").length, 0);
        verify(uno(s, "error-paleta"));
    }

    function test_paleta_que_no_se_entiende() {
        const s = abrir();
        const fila = uno(s, "mc-pal");
        uno(fila, "campo-paleta").text = "algo raro";
        mouseClick(uno(fila, "aplicar-paleta"));
        evento({ ev: "ai_done", id: mandado("ai_ask")[0].id, engine: "local", text: "no sé", error: "" });
        compare(uno(s, "error-paleta").text, "No entendí la paleta que armó la IA. Probá con otra descripción.");
        compare(Config.c.fuente, "wallpaper");
    }

    function test_paleta_apagada() {
        Config.set("ia", Object.assign({}, Config.c.ia, { funciones: funciones({ paleta: 0 }) }));
        Motion.still = true;
        const s = abrir();
        compare(todos(s, "mc-pal").length, 0);
    }

    // ---------- crear ----------

    function test_crear_cuatro_opciones_y_tocar_una() {
        const s = abrir();
        mouseClick(uno(s, "pestana-crear"));
        const crear = uno(s, "mc-gen");
        compare(todos(s, "miniaturas").length, 0);
        const campo = uno(crear, "campo-crear");
        compare(campo.placeholder, "un bosque con neblina violeta");
        // La resolución del monitor.
        compare(uno(crear, "seg-res-crear").current, "1440p");
        compare(uno(crear, "fila-generar").desc, "Se pinta en la nube con OpenAI, en 1440p");
        campo.text = "un faro al atardecer";
        mouseClick(uno(crear, "generar"));
        const pedido = mandado("ai_image");
        compare(pedido.length, 1);
        verify(/un faro al atardecer$/.test(pedido[0].prompt));
        compare([pedido[0].w, pedido[0].h, pedido[0].n], [2560, 1440, 4]);
        compare(uno(crear, "creando").text, "Pintando…");
        verify(!uno(crear, "generar").enabled);

        const fotos = ["/home/prueba/Pictures/Wallpapers/ia-1.png", "/home/prueba/Pictures/Wallpapers/ia-2.png", "/home/prueba/Pictures/Wallpapers/ia-3.png", "/home/prueba/Pictures/Wallpapers/ia-4.png"];
        for (let i = 0; i < 4; i++)
            ignoreWarning(new RegExp("Cannot open: file:///home/prueba/Pictures/Wallpapers/ia-" + (i + 1)));
        evento({ ev: "ai_image", id: pedido[0].id, state: "listo", paths: fotos, error: "" });
        compare(uno(crear, "opciones-titulo").text, "Cuatro opciones para «un faro al atardecer»");
        compare(uno(crear, "generar").text, "Generar otras");
        waitForRendering(crear);
        const op = [0, 1, 2, 3].map(i => uno(crear, "opcion-" + i));
        mouseClick(op[2]);
        compare(espia.count, 1);
        compare(espia.signalArguments[0][0], "DP-1");
        compare(Config.c.fondoPropio, fotos[2]);
        compare(Config.c.semilla, 0);
        wait(30);
    }

    function test_crear_sin_proveedor_de_imagenes() {
        Config.set("ia", Object.assign({}, Config.c.ia, { proveedor: "anthropic" }));
        Motion.still = true;
        evento({ ev: "ai_status", ollama: "ok", models: [], cloud: "ok", provider: "anthropic", images: false });
        const s = abrir();
        mouseClick(uno(s, "pestana-crear"));
        const crear = uno(s, "mc-gen");
        compare(uno(crear, "por-que-no").text, "Anthropic Claude no crea imágenes: elegí OpenAI o Google Gemini en Ajustes → Inteligencia artificial.");
        verify(!uno(crear, "generar").enabled);
        compare(uno(crear, "chip-crear").engine, "none");
    }

    function test_crear_se_cancela_y_dice_cuantas_llegaron() {
        const s = abrir();
        mouseClick(uno(s, "pestana-crear"));
        const crear = uno(s, "mc-gen");
        uno(crear, "campo-crear").text = "un faro";
        mouseClick(uno(crear, "generar"));
        const id = mandado("ai_image")[0].id;
        mouseClick(uno(crear, "cancelar-crear"));
        compare(mandado("ai_cancel"), [{ cmd: "ai_cancel", id: id }]);
        verify(uno(crear, "generar").enabled);
        compare(todos(crear, "creando").length, 0);
        // Lo que llegue del cancelado no se muestra.
        evento({ ev: "ai_image", id: id, state: "error", paths: [], error: "Cancelado." });
        compare(todos(crear, "error-crear").length, 0);
        // Llegan menos de cuatro.
        mouseClick(uno(crear, "generar"));
        ignoreWarning(/Cannot open: file:\/\/\/home\/prueba\/a\.png/);
        ignoreWarning(/Cannot open: file:\/\/\/home\/prueba\/b\.png/);
        evento({ ev: "ai_image", id: mandado("ai_image")[1].id, state: "listo", paths: ["/home/prueba/a.png", "/home/prueba/b.png"], error: "" });
        compare(uno(crear, "opciones-titulo").text, "2 opciones para «un faro»");
        wait(30);
    }

    function test_crear_con_error() {
        const s = abrir();
        mouseClick(uno(s, "pestana-crear"));
        const crear = uno(s, "mc-gen");
        uno(crear, "campo-crear").text = "un faro";
        mouseClick(uno(crear, "generar"));
        evento({ ev: "ai_image", id: mandado("ai_image")[0].id, state: "error", paths: [], error: "Se acabó el tiempo." });
        compare(uno(crear, "error-crear").text, "Se acabó el tiempo.");
        verify(uno(crear, "generar").enabled);
    }

    function test_crear_apagado_no_tiene_pestana() {
        Config.set("ia", Object.assign({}, Config.c.ia, { funciones: funciones({ crear: 0 }) }));
        Motion.still = true;
        const s = abrir();
        compare(todos(s, "pestana-crear").length, 0);
    }

    function test_buscar_crear_lleva_a_la_pestana() {
        const s = abrir();
        Settings.jump = "mc-gen";
        verify(uno(s, "mc-gen"));
        Settings.jump = "";
    }
}
