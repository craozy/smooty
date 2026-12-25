import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../overlays"
import "../panels"

// Preguntar sobre la pantalla: después de capturar un área, la tarjeta con "Preguntar a la IA"
// abre el asistente con la captura adjunta, y la conversación va como `captura` (privada: el
// núcleo la deja en el local).
TestCase {
    id: caso
    name: "CapturaIA"
    when: windowShown
    width: 900
    height: 900
    visible: true

    Component {
        id: cTarjeta

        ShotCard {}
    }

    Component {
        id: cAsistente

        Asistente {
            width: 480
        }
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

    function grim() {
        return Stub.procesos.find(p => p.objectName === "captura");
    }

    // Captura un área de 300 × 200 y la termina bien.
    function capturar() {
        Shot.capture("DP-1", 100, 50, 300, 200);
        tryVerify(() => grim() && grim().running, 1000);
        grim().running = false;
        grim().exited(0, 0);
    }

    function initTestCase() {
        verify(Core);
        verify(Shot);
        Stub.proceso.running = true;
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        tryVerify(() => Config.leido);
        Quickshell.screens = [{ name: "DP-1", x: 0, y: 0, width: 1920, height: 1080 }];
    }

    function init() {
        Config.set("ia", Object.assign({}, Config.c.ia, { funciones: Object.assign({}, Config.c.ia.funciones, { captura: 1, asistente: 1 }) }));
        Motion.still = true;
        Shot.dismiss();
        Shot.busy = false;
        Panels.close();
        Ia.reset();
        Notifs.list = [];
        Stub.proceso.escrito = [];
    }

    function test_area_muestra_la_tarjeta() {
        capturar();
        verify(Shot.card);
        compare(Shot.card.screen, "DP-1");
        compare([Shot.card.x, Shot.card.y, Shot.card.w, Shot.card.h], [100, 50, 300, 200]);
        verify(Shot.card.file.startsWith("/home/prueba/Pictures/Screenshots/Screenshot "));
        const t = createTemporaryObject(cTarjeta, caso);
        compare(uno(t, "titulo").text, "Captura copiada");
        compare(uno(t, "medida").text, "300 × 200");
        compare(uno(t, "preguntar").text, "Preguntar a la IA");
        mouseClick(uno(t, "cerrar"));
        compare(Shot.card, null);
    }

    function test_pantalla_entera_no() {
        Shot.screen();
        tryVerify(() => grim() && grim().running, 2000);
        grim().running = false;
        grim().exited(0, 0);
        compare(Shot.card, null);
    }

    function test_apagado_no() {
        Config.set("ia", Object.assign({}, Config.c.ia, { funciones: Object.assign({}, Config.c.ia.funciones, { captura: 0 }) }));
        Motion.still = true;
        capturar();
        compare(Shot.card, null);
    }

    function test_preguntar_abre_el_asistente_con_la_captura() {
        capturar();
        const archivo = Shot.card.file;
        const t = createTemporaryObject(cTarjeta, caso);
        mouseClick(uno(t, "preguntar"));
        compare(Shot.card, null);
        compare(Panels.current, "ai");
        compare(Ia.msgs.count, 2);
        compare(Ia.msgs.get(0).t, "¿Qué se ve en esta captura?");
        compare(Ia.msgs.get(0).img, archivo);
        const pedido = mandado("ai_ask");
        compare(pedido.length, 1);
        compare(pedido[0].task, "captura");
        compare(pedido[0].messages, [{ role: "user", text: "¿Qué se ve en esta captura?", image: archivo }]);
        // La imagen se ve en el chat.
        ignoreWarning(/QML Image: Cannot open: file:\/\/\/home\/prueba\/Pictures/);
        const a = createTemporaryObject(cAsistente, caso);
        a.panel = { name: "ai", transient: false, close: () => {} };
        // Acá el archivo no existe: la imagen se intenta cargar y falla.
        tryVerify(() => uno(a, "captura").status === Image.Error);
        evento({ ev: "ai_done", id: pedido[0].id, engine: "local", text: "Una terminal con un error de compilación.", error: "" });
        // Lo que sigue de la charla sigue siendo `captura`, con la imagen en la historia.
        Stub.proceso.escrito = [];
        Ia.send("¿Cómo lo arreglo?");
        const otro = mandado("ai_ask");
        compare(otro[0].task, "captura");
        compare(otro[0].messages[0].image, archivo);
        compare(otro[0].messages.length, 3);
    }

    function test_sin_captura_la_charla_es_chat() {
        Ia.send("¿Qué es Wayland?");
        compare(mandado("ai_ask")[0].task, "chat");
        compare(mandado("ai_ask")[0].messages, [{ role: "user", text: "¿Qué es Wayland?" }]);
    }
}
