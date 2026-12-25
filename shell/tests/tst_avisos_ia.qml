import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../panels"

// El resumen de avisos con IA: con tres o más, una tarjeta arriba en el panel; el pedido va como
// `avisos` (privado: el núcleo lo deja en el local) y no se repite si los avisos son los mismos.
TestCase {
    id: caso
    name: "ResumenAvisos"
    when: windowShown
    width: 500
    height: 1200
    visible: true

    Component {
        id: notas

        Notes {
            width: 420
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

    readonly property bool sinIconos: Qt.createComponent("../bar/Icon.qml").status === Component.Error

    // Cada tarjeta crea dos íconos.
    function iconos(n) {
        if (sinIconos)
            for (let i = 0; i < 2 * n; i++)
                ignoreWarning(new RegExp("Icon\\.qml.*variableAxes"));
    }

    function aviso(n, app, titulo, cuerpo) {
        Notifs.push({ id: n, appName: app, summary: titulo, body: cuerpo }, null);
    }

    function initTestCase() {
        verify(IaExtras);
        Stub.proceso.running = true;
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        tryVerify(() => Config.leido);
    }

    function init() {
        Notifs.clear();
        Config.set("ia", Object.assign({}, Config.c.ia, { privAvisos: 1, funciones: Object.assign({}, Config.c.ia.funciones, { avisos: 1 }) }));
        Config.set("dnd", 1);
        Motion.still = true;
        IaExtras.resumen = { key: "", busy: false, text: "", engine: "", error: "" };
        Stub.proceso.escrito = [];
    }

    function test_con_dos_no_hay_resumen() {
        aviso(1, "Firefox", "Descarga lista", "cachyos.iso");
        aviso(2, "Correo", "Correo nuevo", "De Ana");
        iconos(2);
        const p = createTemporaryObject(notas, caso);
        waitForRendering(p);
        compare(todos(p, "resumen").length, 0);
        compare(mandado("ai_ask").length, 0);
    }

    function test_con_tres_resume_como_avisos() {
        aviso(1, "Firefox", "Descarga lista", "cachyos.iso");
        aviso(2, "Correo", "Correo nuevo", "De Ana");
        aviso(3, "Telegram", "Chat del equipo", "¿Subís el PR?");
        iconos(3);
        const p = createTemporaryObject(notas, caso);
        const tarjeta = uno(p, "resumen");
        compare(uno(tarjeta, "titulo-resumen").text, "Resumen");
        verify(uno(tarjeta, "resumiendo"));
        const pedido = mandado("ai_ask");
        compare(pedido.length, 1);
        compare(pedido[0].task, "avisos");
        compare(pedido[0].messages.length, 1);
        compare(pedido[0].messages[0].text, "1. Telegram: Chat del equipo — ¿Subís el PR?\n2. Correo: Correo nuevo — De Ana\n3. Firefox: Descarga lista — cachyos.iso");
        verify(/^Resumí estos avisos/.test(pedido[0].system));
        evento({ ev: "ai_done", id: pedido[0].id, engine: "local", text: "Te escribieron en el chat del equipo, llegó un correo de Ana y terminó una descarga.", error: "" });
        compare(uno(tarjeta, "texto-resumen").text, "Te escribieron en el chat del equipo, llegó un correo de Ana y terminó una descarga.");
        compare(uno(tarjeta, "chip-resumen").engine, "local");
        compare(todos(tarjeta, "resumiendo").length, 0);

        // Al volver a abrir con los mismos avisos no se pide de nuevo.
        p.destroy();
        wait(0);
        Stub.proceso.escrito = [];
        iconos(3);
        const q = createTemporaryObject(notas, caso);
        compare(uno(q, "texto-resumen").text, "Te escribieron en el chat del equipo, llegó un correo de Ana y terminó una descarga.");
        compare(mandado("ai_ask").length, 0);

        // Volver a resumir pide otra vez; un aviso nuevo también.
        mouseClick(uno(q, "resumir"));
        compare(mandado("ai_ask").length, 1);
        iconos(1);
        aviso(4, "Steam", "Actualizaciones", "3 juegos");
        // Espera a que dejen de llegar avisos.
        compare(mandado("ai_ask").length, 1);
        tryVerify(() => mandado("ai_ask").length === 2, 3000);
        compare(mandado("ai_cancel").length, 1);
        compare(mandado("ai_ask")[1].messages[0].text.split("\n").length, 4);
    }

    function test_un_aviso_actualizado_vuelve_a_resumir() {
        aviso(1, "a", "uno", "");
        aviso(2, "b", "dos", "");
        aviso(3, "c", "tres", "");
        iconos(3);
        const p = createTemporaryObject(notas, caso);
        evento({ ev: "ai_done", id: mandado("ai_ask")[0].id, engine: "local", text: "Tres avisos.", error: "" });
        Notifs.update(Notifs.list[0].key, { body: "ahora" });
        Notifs.update(Notifs.list[0].key, { body: "ahora con" });
        Notifs.update(Notifs.list[0].key, { body: "ahora con texto" });
        // Una sola vez, después de un momento sin cambios.
        compare(mandado("ai_ask").length, 1);
        wait(1000);
        compare(mandado("ai_ask").length, 1);
        tryVerify(() => mandado("ai_ask").length === 2, 3000);
        wait(1700);
        compare(mandado("ai_ask").length, 2);
        verify(mandado("ai_ask")[1].messages[0].text.indexOf("ahora con texto") >= 0);
    }

    function test_sin_motor_local_lo_explica() {
        aviso(1, "a", "uno", "");
        aviso(2, "b", "dos", "");
        aviso(3, "c", "tres", "");
        iconos(3);
        const p = createTemporaryObject(notas, caso);
        const pedido = mandado("ai_ask")[0];
        evento({ ev: "ai_done", id: pedido.id, engine: "ninguno", text: "", error: "" });
        compare(uno(p, "error-resumen").text, "Instalá Ollama para resumir los avisos sin mandarlos a la nube.");
        compare(uno(p, "chip-resumen").engine, "none");
        // Con el motivo del núcleo, ese.
        mouseClick(uno(p, "resumir"));
        evento({ ev: "ai_done", id: mandado("ai_ask")[1].id, engine: "ninguno", text: "", error: "Ollama no está respondiendo." });
        compare(uno(p, "error-resumen").text, "Ollama no está respondiendo.");
    }

    function test_apagado_no_hay_resumen() {
        Config.set("ia", Object.assign({}, Config.c.ia, { funciones: Object.assign({}, Config.c.ia.funciones, { avisos: 0 }) }));
        Motion.still = true;
        aviso(1, "a", "uno", "");
        aviso(2, "b", "dos", "");
        aviso(3, "c", "tres", "");
        iconos(3);
        const p = createTemporaryObject(notas, caso);
        waitForRendering(p);
        compare(todos(p, "resumen").length, 0);
        compare(mandado("ai_ask").length, 0);
    }
}
