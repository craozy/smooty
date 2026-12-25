import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../panels"

// Las acciones con IA del portapapeles: el ✦ en cada texto, Traducir · Resumir · Corregir · Más
// formal, el pedido como `clip` (privado: el núcleo lo deja en el local) y el resultado copiado.
TestCase {
    id: caso
    name: "PortapapelesIA"
    when: windowShown
    width: 500
    height: 900
    visible: true

    Component {
        id: portapapeles

        Clip {
            width: 420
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

    function texto(id, t) {
        return { id: id, kind: "text", text: t, image: "", info: "" };
    }

    function initTestCase() {
        verify(IaExtras);
        Stub.proceso.running = true;
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        tryVerify(() => Config.leido);
    }

    function init() {
        Config.set("ia", Object.assign({}, Config.c.ia, { funciones: Object.assign({}, Config.c.ia.funciones, { clip: 1 }) }));
        Motion.still = true;
        IaExtras.clip = { id: "", pinned: false, k: "", busy: false, out: "", engine: "", error: "" };
        Quickshell.ejecutado = [];
        if (copia())
            copia().running = false;
    }

    function copia() {
        return Stub.procesos.find(p => p.objectName === "ia-copiar");
    }

    // Lo copiado: lo que recibió wl-copy por su entrada al arrancar (nunca en sus argumentos,
    // que se verían en /proc/<pid>/cmdline mientras sirve el portapapeles).
    function copiado() {
        const p = copia();
        if (!p || !p.running)
            return [];
        compare(p.command, ["wl-copy", "--type", "text/plain"]);
        p.escrito = [];
        p.started();
        verify(!p.stdinEnabled);
        p.running = false;
        return p.escrito;
    }

    // El núcleo contesta el texto entero de la entrada `id`.
    function entero(id) {
        evento({ ev: "clip_text", id: id, pinned: false, text: "hola, te paso el link del repo mañana q hoy no llego", error: "" });
    }

    // El panel con un texto, un color y una imagen: la lupa, dos círculos y tres "fijar".
    function abrir() {
        iconos(6);
        const p = createTemporaryObject(portapapeles, caso);
        evento({ ev: "clip", available: true, pins: [], items: [texto("3", "hola, te paso el link del repo mañana q hoy no llego"), texto("2", "#336699"),
                { id: "1", kind: "image", text: "", image: "", info: "png 10x20" }] });
        waitForRendering(p);
        Stub.proceso.escrito = [];
        return p;
    }

    function test_solo_los_textos_tienen_acciones() {
        const p = abrir();
        const filas = todos(p, "fila");
        compare(filas.length, 3);
        compare(todos(filas[0], "acciones-ia").length, 1);
        compare(todos(filas[1], "acciones-ia").length, 0);
        compare(todos(filas[2], "acciones-ia").length, 0);
        compare(todos(p, "acciones").length, 0);
    }

    function test_apagado_no_se_ven() {
        Config.set("ia", Object.assign({}, Config.c.ia, { funciones: Object.assign({}, Config.c.ia.funciones, { clip: 0 }) }));
        Motion.still = true;
        const p = abrir();
        compare(todos(p, "acciones-ia").length, 0);
    }

    function test_traducir_va_como_clip_y_queda_copiado() {
        const p = abrir();
        mouseClick(uno(p, "acciones-ia"));
        const acciones = uno(p, "acciones");
        compare(todos(acciones, "accion-tr").length, 1);
        compare(["tr", "re", "co", "fo"].map(k => uno(acciones, "accion-" + k).text), ["Traducir", "Resumir", "Corregir", "Más formal"]);
        mouseClick(uno(acciones, "accion-tr"));
        // Se cierra y primero pide el texto entero: la lista trae una vista de 100 letras.
        compare(todos(p, "acciones").length, 0);
        compare(mandado("clip_text"), [{ cmd: "clip_text", id: "3", pinned: false }]);
        compare(mandado("ai_ask").length, 0);
        compare(uno(p, "pensando-ia").text, "Pensando…");
        const entero = "hola, te paso el link del repo mañana q hoy no llego\n" + "y además ".repeat(30) + "\nchau";
        evento({ ev: "clip_text", id: "3", pinned: false, text: entero, error: "" });
        // Pide como `clip`, con solo el texto entero.
        const pedido = mandado("ai_ask");
        compare(pedido.length, 1);
        compare(pedido[0].task, "clip");
        compare(pedido[0].messages, [{ role: "user", text: entero }]);
        verify(/^Si el texto está en castellano, traducilo al inglés/.test(pedido[0].system));
        compare(uno(p, "pensando-ia").text, "Pensando…");
        // Llega de a pedazos y al final, con el motor local.
        evento({ ev: "ai_delta", id: pedido[0].id, text: "Hi, I'll" });
        evento({ ev: "ai_done", id: pedido[0].id, engine: "local", text: "\"Hi, I'll send you the repo link tomorrow.\"", error: "" });
        compare(uno(p, "texto-ia").text, "Hi, I'll send you the repo link tomorrow.");
        compare(uno(p, "estado-ia").text, "Copiado · Traducido");
        compare(uno(p, "chip-ia").engine, "local");
        compare(copiado(), ["Hi, I'll send you the repo link tomorrow."]);
        compare(Quickshell.ejecutado, []);
    }

    function test_sin_motor_local_lo_dice_y_no_copia() {
        const p = abrir();
        mouseClick(uno(p, "acciones-ia"));
        mouseClick(uno(p, "accion-co"));
        entero("3");
        const pedido = mandado("ai_ask")[0];
        evento({ ev: "ai_done", id: pedido.id, engine: "ninguno", text: "", error: "" });
        compare(uno(p, "estado-ia").text, "Falta el motor local: instalá Ollama. Esto nunca va a la nube.");
        // Con el motivo del núcleo, ese.
        mouseClick(uno(p, "acciones-ia"));
        mouseClick(uno(p, "accion-co"));
        entero("3");
        evento({ ev: "ai_done", id: mandado("ai_ask")[1].id, engine: "ninguno", text: "", error: "Ollama no está respondiendo." });
        compare(uno(p, "estado-ia").text, "Ollama no está respondiendo.");
        compare(uno(p, "chip-ia").engine, "none");
        compare(todos(p, "texto-ia").length, 0);
        compare(copiado(), []);
        compare(Quickshell.ejecutado, []);
    }

    function test_si_no_es_texto_lo_dice_y_no_pregunta() {
        const p = abrir();
        mouseClick(uno(p, "acciones-ia"));
        waitForRendering(p);
        mouseClick(uno(p, "accion-fo"));
        evento({ ev: "clip_text", id: "3", pinned: false, text: "", error: "la entrada es una imagen, no un texto" });
        compare(mandado("ai_ask").length, 0);
        compare(uno(p, "estado-ia").text, "la entrada es una imagen, no un texto");
    }

    // Si el núcleo se reinicia mientras se espera el texto entero, termina con error.
    function test_reinicio_del_nucleo_corta_el_pedido_del_texto() {
        const p = abrir();
        mouseClick(uno(p, "acciones-ia"));
        mouseClick(uno(p, "accion-tr"));
        compare(mandado("clip_text").length, 1);
        Stub.proceso.started();
        compare(uno(p, "estado-ia").text, "Se reinició el núcleo de Smooty. Probá de nuevo.");
        compare(mandado("ai_ask").length, 0);
    }

    // Sin wl-copy (no arranca o falla), el resultado se ve pero se avisa que no quedó copiado.
    function test_si_no_se_puede_copiar_lo_dice() {
        const p = abrir();
        mouseClick(uno(p, "acciones-ia"));
        mouseClick(uno(p, "accion-re"));
        entero("3");
        evento({ ev: "ai_done", id: mandado("ai_ask")[0].id, engine: "local", text: "Manda el link mañana.", error: "" });
        verify(copia().running);
        copia().noArranca();
        compare(uno(p, "texto-ia").text, "Manda el link mañana.");
        compare(uno(p, "estado-ia").text, "No se pudo copiar con wl-copy.");
        // Arrancó y falló: lo mismo.
        mouseClick(uno(p, "acciones-ia"));
        mouseClick(uno(p, "accion-re"));
        entero("3");
        evento({ ev: "ai_done", id: mandado("ai_ask")[1].id, engine: "local", text: "Otra vez.", error: "" });
        compare(uno(p, "estado-ia").text, "Copiado · Resumido");
        copia().started();
        copia().running = false;
        copia().exited(1, 0);
        compare(uno(p, "estado-ia").text, "No se pudo copiar con wl-copy.");
    }

    function test_la_respuesta_llega_con_el_panel_cerrado() {
        const p = abrir();
        mouseClick(uno(p, "acciones-ia"));
        mouseClick(uno(p, "accion-re"));
        entero("3");
        const pedido = mandado("ai_ask")[0];
        p.destroy();
        wait(0);
        evento({ ev: "ai_done", id: pedido.id, engine: "local", text: "Manda el link mañana.", error: "" });
        compare(copiado(), ["Manda el link mañana."]);
        compare(Quickshell.ejecutado, []);
        compare(IaExtras.clip.out, "Manda el link mañana.");
    }
}
