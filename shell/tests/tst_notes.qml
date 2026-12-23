import QtQuick
import QtTest
import "../core"
import "../panels"

// El panel de notificaciones, el aviso en pantalla y la tarjeta que comparten.
TestCase {
    id: caso
    name: "Notificaciones"
    when: windowShown
    width: 500
    height: 900
    // TestCase es invisible por defecto y así no recibe el mouse ni el teclado.
    visible: true

    Component {
        id: notas

        Notes {
            width: 400
        }
    }

    Component {
        id: aviso

        Toast {
            width: 400
        }
    }

    // Los avisos dentro de su panel de verdad, para probar la cuenta que lo cierra.
    Component {
        id: paneles

        PanelHost {
            width: 500
            height: 900
            screenName: "DP-1"
            primary: true
        }
    }

    // Cuántas veces pidió cerrarse el aviso.
    property int cierres: 0

    function initTestCase() {
        verify(Notifs);
    }

    function init() {
        Panels.close();
        Notifs.setDnd(false);
        Notifs.clear();
        cierres = 0;
    }

    // Un aviso vivo de mentira: anota lo que le piden.
    function vivo(extra) {
        const n = { hechos: [], resident: false, actions: [] };
        n.dismiss = () => n.hechos.push("dismiss");
        n.expire = () => n.hechos.push("expire");
        n.sendInlineReply = t => n.hechos.push("reply " + t);
        return Object.assign(n, extra);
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

    function crear(componente) {
        const p = createTemporaryObject(componente, caso);
        verify(p);
        waitForRendering(p);
        return p;
    }

    function arrastrar(carta, dx) {
        const y = carta.height / 2;
        mousePress(carta, 60, y);
        mouseMove(carta, 60 + dx / 2, y, -1, Qt.LeftButton);
        mouseMove(carta, 60 + dx, y, -1, Qt.LeftButton);
    }

    function test_vacio() {
        const p = crear(notas);
        compare(uno(p, "vacio").text, "Estás al día. No hay avisos pendientes.");
        compare(todos(p, "limpiar").length, 0);
        compare(todos(p, "aviso").length, 0);
        compare(todos(p, "pista").length, 0);
    }

    function test_lista_y_limpiar() {
        Notifs.push({ id: 1, summary: "Uno" }, null);
        Notifs.push({ id: 2, summary: "Dos", body: "<b>hola</b>\nchau" }, null);
        const p = crear(notas);
        const cartas = todos(p, "aviso");
        compare(cartas.length, 2);
        compare(cartas[0].note.title, "Dos");
        compare(uno(cartas[0], "cuerpo").text, "<b>hola</b> chau");
        compare(uno(cartas[0], "cuerpo").textFormat, Text.PlainText);
        compare(uno(cartas[0], "hace").text, "ahora");
        compare(todos(p, "responder").length, 0);
        compare(uno(p, "pista").text, "Deslizá un aviso hacia un costado para descartarlo.");
        compare(todos(p, "vacio").length, 0);
        mouseClick(uno(p, "limpiar"));
        compare(Notifs.count, 0);
        tryCompare(uno(p, "vacio"), "visible", true);
    }

    function test_arrastrar_lejos_descarta() {
        const a = vivo();
        Notifs.push({ id: 3 }, a);
        const carta = uno(crear(notas), "aviso");
        arrastrar(carta, 120);
        fuzzyCompare(uno(carta, "carta").x, 120, .5);
        fuzzyCompare(uno(carta, "carta").opacity, 1 - 120 / 260, .01);
        mouseRelease(carta, 180, carta.height / 2);
        compare(Notifs.count, 0);
        compare(a.hechos, ["dismiss"]);
    }

    function test_arrastrar_poco_vuelve() {
        const a = vivo();
        Notifs.push({ id: 4 }, a);
        const carta = uno(crear(notas), "aviso");
        const fondo = uno(carta, "carta");
        arrastrar(carta, 50);
        fuzzyCompare(fondo.x, 50, .5);
        mouseRelease(carta, 110, carta.height / 2);
        tryCompare(fondo, "x", 0);
        compare(Notifs.count, 1);
        compare(a.hechos, []);
    }

    function test_clic_invoca() {
        const corridas = [];
        const a = vivo({ actions: [{ identifier: "default", invoke: () => corridas.push("default") }] });
        Notifs.push({ id: 5 }, a);
        const carta = uno(crear(notas), "aviso");
        mouseClick(carta, 60, carta.height / 2);
        compare(corridas, ["default"]);
        compare(Notifs.count, 0);
    }

    function test_responder() {
        const a = vivo();
        Notifs.push({ id: 6, hasInlineReply: true }, a);
        const p = crear(notas);
        mouseClick(uno(p, "responder"));
        const campo = uno(p, "respuesta");
        compare(campo.placeholder, "Escribí y Enter");
        tryVerify(() => Window.activeFocusItem !== null && campo.activeFocus);
        // Vacío no manda nada.
        keyClick(Qt.Key_Return);
        compare(Notifs.count, 1);
        for (const k of "hola")
            keyClick(k);
        // Si llega otro aviso, lo escrito no se pierde.
        Notifs.push({ id: 7 }, null);
        compare(todos(p, "aviso").length, 2);
        compare(campo.text, "hola");
        keyClick(Qt.Key_Return);
        compare(a.hechos, ["reply hola"]);
        compare(Notifs.count, 1);
    }

    function test_aviso_muestra_el_ultimo_y_se_cierra_al_descartar() {
        Notifs.push({ id: 8, summary: "Viejo" }, null);
        const a = vivo();
        Notifs.push({ id: 9, summary: "Nuevo" }, a);
        const t = crear(aviso);
        t.panel = { close: () => caso.cierres++ };
        const carta = uno(t, "aviso");
        compare(carta.note.title, "Nuevo");
        fuzzyCompare(t.implicitHeight, carta.height - .8 * Config.em, .5);
        arrastrar(carta, -120);
        mouseRelease(carta, -60, carta.height / 2);
        compare(a.hechos, ["dismiss"]);
        compare(cierres, 1);
        // Mientras se cierra no pasa a mostrar el anterior.
        compare(uno(t, "aviso").note.title, "Nuevo");
    }

    function test_aviso_se_cierra_si_no_queda_ninguno() {
        const key = Notifs.push({ id: 10 }, null);
        const t = crear(aviso);
        t.panel = { close: () => caso.cierres++ };
        compare(cierres, 0);
        Notifs.forget(key);
        compare(cierres, 1);
    }

    function test_arrastrar_en_vertical_no_es_un_clic() {
        const corridas = [];
        const a = vivo({ actions: [{ identifier: "default", invoke: () => corridas.push("invoke") }] });
        Notifs.push({ id: 11 }, a);
        const t = crear(aviso);
        const carta = uno(t, "aviso");
        // Soltando afuera y soltando adentro.
        for (const dy of [carta.height + 60, 12]) {
            mousePress(carta, 60, 20);
            mouseMove(carta, 61, 20 + dy / 2, -1, Qt.LeftButton);
            mouseMove(carta, 62, 20 + dy, -1, Qt.LeftButton);
            compare(uno(carta, "carta").x, 0);
            mouseRelease(carta, 62, 20 + dy);
        }
        compare(corridas, []);
        compare(Notifs.count, 1);
    }

    // Con No molestar o con un panel abierto, lo que llega no reemplaza al aviso en pantalla.
    function test_aviso_solo_cambia_cuando_corresponde() {
        Notifs.setDnd(true);
        const key = Notifs.push({ id: 12, summary: "Urgente", urgent: true }, null);
        const t = crear(aviso);
        t.panel = { close: () => caso.cierres++ };
        Notifs.push({ id: 13, summary: "Callado" }, null);
        compare(uno(t, "aviso").note.title, "Urgente");
        Notifs.update(key, { title: "Más urgente" });
        compare(uno(t, "aviso").note.title, "Más urgente");
        Notifs.setDnd(false);
        Panels.toggle("dash", "DP-1");
        Notifs.push({ id: 14, summary: "Con panel" }, null);
        compare(uno(t, "aviso").note.title, "Más urgente");
        Panels.close();
        Notifs.push({ id: 15, summary: "Nuevo" }, null);
        compare(uno(t, "aviso").note.title, "Nuevo");
        compare(cierres, 0);
        // Si la app retira el que se ve, se cierra aunque queden otros.
        Notifs.forget(Notifs.list[0].key);
        compare(cierres, 1);
        compare(uno(t, "aviso").note.title, "Nuevo");
    }

    function test_respondiendo_no_se_reemplaza() {
        Notifs.push({ id: 16, summary: "Pregunta", hasInlineReply: true }, vivo());
        const t = crear(aviso);
        mouseClick(uno(t, "responder"));
        const campo = uno(t, "respuesta");
        tryVerify(() => campo.activeFocus);
        verify(t.hold);
        Notifs.push({ id: 17, summary: "Otro" }, null);
        compare(uno(t, "aviso").note.title, "Pregunta");
        keyClick("a");
        campo.focus = false;
        verify(t.hold);
        campo.text = "";
        verify(!t.hold);
        Notifs.push({ id: 18, summary: "Último" }, null);
        compare(uno(t, "aviso").note.title, "Último");
    }

    function test_respondiendo_no_se_cierra_solo() {
        Config.set("tn", "3");
        const host = createTemporaryObject(paneles, caso);
        Notifs.push({ id: 19, hasInlineReply: true }, vivo());
        compare(host.instances.length, 1);
        const panel = host.instances[0];
        tryVerify(() => todos(panel, "responder").length === 1);
        // Que termine de crecer antes de hacer clic.
        wait(1000);
        mouseClick(uno(panel, "responder"));
        const campo = uno(panel, "respuesta");
        tryVerify(() => campo.activeFocus);
        mouseMove(caso, 2, 890);
        wait(3500);
        verify(panel.on);
        // Sin foco y vacío, vuelven a correr los 3 s.
        campo.focus = false;
        wait(2000);
        verify(panel.on);
        tryCompare(panel, "on", false, 3000);
        Config.set("tn", "5");
    }
}
