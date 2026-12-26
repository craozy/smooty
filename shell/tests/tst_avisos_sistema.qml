import QtQuick
import QtTest
import Quickshell
import "../core"
import "../settings/sections"
import "../core/config.js" as C

// Ajustes → Notificaciones y Sistema.
TestCase {
    id: caso
    name: "AjustesAvisosSistema"
    when: windowShown
    width: 700
    height: 1200
    visible: true

    Component {
        id: avisos

        Avisos {
            width: 600
        }
    }

    Component {
        id: sistema

        Sistema {
            width: 600
        }
    }

    SignalSpy {
        id: origen
        target: Ctl
        signalName: "wallFrom"
    }

    function init() {
        Panels.close();
        Notifs.clear();
        Config.set("mudas", []);
        Config.set("pdndAntes", -1);
        Config.set("dnd", 0);
        Config.set("city", "");
        Config.set("alto", 40);
        Quickshell.ejecutado = [];
        Quickshell.screens = [];
        origen.clear();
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

    function aviso(app) {
        Notifs.push({ id: 1, appName: app, summary: "Hola" }, null);
    }

    function filas(p) {
        return todos(p, "fila-app").map(f => f.label);
    }

    function test_una_fila_por_app_y_silenciar() {
        const p = crear(avisos);
        compare(filas(p), []);
        compare(uno(p, "sin-apps").text, "Todavía no llegó ningún aviso.");
        aviso("Correo");
        aviso("Chat");
        aviso("Chat");
        tryVerify(() => todos(p, "fila-app").length === 2);
        compare(filas(p), ["Chat", "Correo"]);
        // La columna acomoda las filas recién en el próximo cuadro.
        tryVerify(() => todos(p, "fila-app")[1].y > 0);
        compare(todos(p, "sin-apps").length, 0);

        const chat = uno(todos(p, "fila-app")[0], "interruptor-app");
        compare(chat.checked, true);
        mouseClick(chat);
        compare(Config.c.mudas, ["Chat"]);
        // La fila no se rearma al cambiar el interruptor.
        compare(uno(todos(p, "fila-app")[0], "interruptor-app"), chat);
        compare(chat.checked, false);
        mouseClick(chat);
        compare(Config.c.mudas, []);
    }

    function test_silenciada_sin_avisos_sigue_en_la_lista() {
        Config.set("mudas", ["Juegos"]);
        const p = crear(avisos);
        compare(filas(p), ["Juegos"]);
    }

    function test_la_silenciada_no_salta() {
        let saltos = 0;
        const contar = () => saltos++;
        Panels.flashed.connect(contar);
        Config.set("mudas", ["Chat"]);
        aviso("Chat");
        compare(saltos, 0);
        aviso("Correo");
        compare(saltos, 1);
        Panels.flashed.disconnect(contar);
        compare(Notifs.count, 2);
    }

    function test_no_molestar_y_duracion() {
        const p = crear(avisos);
        mouseClick(uno(p, "dnd"));
        compare(Config.c.dnd, 1);
        const tres = uno(p, "duracion");
        tres.picked("10");
        compare(Config.c.tn, "10");
        mouseClick(uno(p, "hist"));
        compare(Config.c.hist, 0);
        mouseClick(uno(p, "crit"));
        compare(Config.c.crit, 0);
        Config.set("hist", 1);
        Config.set("crit", 1);
        Config.set("tn", "5");
    }

    // En medio de una concentración del Pomodoro (lo de antes anotado en `pdndAntes`), lo que se
    // elige acá es lo que queda al terminar.
    function test_no_molestar_durante_una_concentracion() {
        Config.setAll({ pdndAntes: 1, dnd: 1 });
        const p = crear(avisos);
        mouseClick(uno(p, "dnd"));
        compare(Config.c.dnd, 0);
        compare(Config.c.pdndAntes, 0);
        mouseClick(uno(p, "dnd"));
        compare(Config.c.dnd, 1);
        compare(Config.c.pdndAntes, 1);
    }

    function test_icono_de_la_app() {
        const ruta = Qt.resolvedUrl("../assets/fondos/salar.jpg").toString().replace("file://", "");
        Notifs.push({ id: 1, appName: "Chat", appIcon: ruta, summary: "Hola" }, null);
        Notifs.push({ id: 2, appName: "Chat", summary: "Otra" }, null);
        // Con Qt < 6.7 las filas no llevan ícono; acá se fuerza, y el círculo avisa que no carga.
        const sinIconos = Qt.createComponent("../bar/Icon.qml").status === Component.Error;
        const p = crear(avisos);
        if (sinIconos) {
            ignoreWarning(new RegExp("Icon\\.qml.*variableAxes"));
            p.iconos = true;
        }
        const icono = findChild(uno(p, "fila-app"), "icono-app");
        verify(icono);
        tryCompare(icono, "hasImage", true);
        compare(icono.visible, true);
    }

    function test_equipo() {
        const p = crear(sistema);
        compare(uno(p, "equipo").label, "Linux");
        compare(uno(p, "smooty").desc, "Versión 0.4");
    }

    function test_copiar() {
        const p = crear(sistema);
        const boton = uno(p, "copiar");
        compare(boton.text, "Copiar");
        mouseClick(boton);
        compare(Quickshell.ejecutado, [["wl-copy", JSON.stringify(Config.c, null, 1)]]);
        compare(boton.text, "Copiado");
        tryCompare(boton, "text", "Copiar", 3000);
    }

    function test_restablecer() {
        Quickshell.screens = [{ name: "DP-1", width: 2560 }];
        Config.set("alto", 50);
        Config.set("city", "Salta");
        Config.set("fondoPropio", "/tmp/a.jpg");
        Config.set("espacios", 8);
        Config.set("mods", { izq: ["pow"], cen: [], der: [] });
        // Los estilos de Ajustes → Módulos también son de la barra.
        const estilos = { reloj: "insignia", musica: "mini", estado: "anillo", sistema: "onda", bateria: "no",
            lanzador: "puntos", titulo: "pildora", clima: "detalle", avisos: "contador", apagar: "acento",
            bandeja: "plegada", idioma: "icono", ajustes: "giro", campana: "no" };
        for (const k in estilos)
            Config.set(k, estilos[k]);
        const p = crear(sistema);
        mouseClick(uno(p, "restablecer"));
        compare(Config.c.alto, 40);
        compare(Config.c.city, "Salta");
        compare(Config.c.fondoPropio, "");
        compare(Config.c.espacios, 5);
        compare(Config.c.mods.izq, ["run", "tags", "title"]);
        for (const k in estilos)
            compare(Config.c[k], C.DEF[k], k);
        compare(origen.count, 1);
        const [pantalla, x, y] = origen.signalArguments[0];
        compare([pantalla, x, y], ["DP-1", 1280, 0]);
    }

    // Los módulos de la tanda 3 (actualizaciones, velocidad de internet, temporizador y
    // auriculares) también vuelven a los de fábrica. Lo que no es un ajuste (No molestar, lo que
    // había antes de concentrarse y la migración) queda.
    function test_restablecer_los_modulos_de_la_tanda_3() {
        const cambiados = { actualiz: "punto", ocultarAct: "no", trafico: "grafico", unidad: "mbit", tempo: "pildora",
            auris: "ocultar", revisar: "24", incAur: "no", foco: 50, corto: 10, largo: 30, ciclos: 6, pdnd: "no" };
        for (const k in cambiados)
            Config.set(k, cambiados[k]);
        Config.set("pdndAntes", 1);
        Config.set("dnd", 1);
        for (const k in cambiados)
            verify(Config.c[k] !== C.DEF[k], k);
        const p = crear(sistema);
        mouseClick(uno(p, "restablecer"));
        for (const k in cambiados)
            compare(Config.c[k], C.DEF[k], k);
        compare(Config.c.pdndAntes, 1);
        compare(Config.c.dnd, 1);
        compare(Config.c.t3Mig, 1);
    }

    function test_ciudad_con_enter() {
        const p = crear(sistema);
        const campo = uno(p, "ciudad");
        const entrada = findChild(campo, "entrada");
        entrada.forceActiveFocus();
        keyClick(Qt.Key_S);
        keyClick(Qt.Key_A);
        // Otro ajuste que cambia mientras se escribe no pisa lo escrito.
        Config.set("alto", 45);
        compare(campo.text, "sa");
        compare(Config.c.city, "");
        keyClick(Qt.Key_Return);
        compare(Config.c.city, "sa");
    }

    function test_tapas() {
        const p = crear(sistema);
        mouseClick(uno(p, "tapas"));
        compare(Config.c.tapas, 0);
        mouseClick(uno(p, "tapas"));
        compare(Config.c.tapas, 1);
    }
}
