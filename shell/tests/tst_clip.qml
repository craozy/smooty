import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../panels"

// El panel del portapapeles, con los eventos del núcleo de mentira.
TestCase {
    id: caso
    name: "Portapapeles"
    when: windowShown
    width: 500
    height: 900
    // TestCase es invisible por defecto y así no recibe el mouse ni el teclado.
    visible: true

    Component {
        id: portapapeles

        Clip {
            width: 400
        }
    }

    // Cuántas veces pidió cerrarse.
    property int cierres: 0

    function initTestCase() {
        verify(Core);
        verify(Stub.proceso);
        Stub.proceso.running = true;
    }

    // Con Qt < 6.7 Icon.qml no carga y QML lo avisa por cada ícono que se crea. Es esperado;
    // cualquier otro aviso hace fallar el test (o ensucia la salida).
    readonly property bool sinIconos: Qt.createComponent("../bar/Icon.qml").status === Component.Error

    function iconos(n) {
        if (sinIconos)
            for (let i = 0; i < n; i++)
                ignoreWarning(new RegExp("Icon\\.qml.*variableAxes"));
    }

    // El panel tiene la lupa; cada fila, el ícono del círculo y el del botón.
    function init() {
        cierres = 0;
        // Sin lo del test anterior.
        Core.clip = null;
    }

    function texto(id, t) {
        return { id: id, kind: "text", text: t, image: "", info: "" };
    }

    function historial(available, pins, items) {
        Stub.proceso.stdout.read(JSON.stringify({ ev: "clip", available: available, pins: pins, items: items }));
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

    function mandado() {
        return Stub.proceso.escrito.map(l => JSON.parse(l));
    }

    // El panel abierto con ese historial, sin pedidos viejos anotados. `n` son los íconos
    // que crean sus filas.
    function abrir(available, pins, items, n) {
        iconos(1 + n);
        const p = createTemporaryObject(portapapeles, caso);
        verify(p);
        p.panel = { close: () => caso.cierres++ };
        historial(available, pins, items);
        waitForRendering(p);
        Stub.proceso.escrito = [];
        return p;
    }

    function lleno() {
        return abrir(true, [texto("a.txt", "fijado")], [texto("12", "doce"), texto("11", "once")], 6);
    }

    function test_mira_mientras_existe() {
        Stub.proceso.escrito = [];
        iconos(1);
        const p = portapapeles.createObject(caso);
        compare(mandado(), [{ cmd: "watch", source: "clip" }]);
        Stub.proceso.escrito = [];
        p.destroy();
        tryVerify(() => Stub.proceso.escrito.length === 1);
        compare(mandado(), [{ cmd: "unwatch", source: "clip" }]);
    }

    function test_sin_evento_no_dice_nada() {
        iconos(1);
        const p = createTemporaryObject(portapapeles, caso);
        waitForRendering(p);
        compare(todos(p, "fila").length, 0);
        compare(todos(p, "vacio").length, 0);
        compare(todos(p, "sin-historial").length, 0);
        compare(uno(p, "buscar").placeholder, "Buscar en el historial");
        tryVerify(() => uno(p, "buscar").activeFocus);
    }

    function test_sin_cliphist() {
        const p = abrir(false, [], [], 0);
        compare(uno(p, "sin-historial").text, "Para tener historial hace falta cliphist.");
        compare(todos(p, "vacio").length, 0);
    }

    function test_sin_cliphist_muestra_los_fijados() {
        const p = abrir(false, [texto("a.txt", "fijado")], [], 2);
        compare(todos(p, "fila").length, 1);
        uno(p, "sin-historial");
    }

    function test_filas() {
        const p = lleno();
        const filas = todos(p, "fila");
        compare(filas.length, 3);
        compare(uno(filas[0], "texto").text, "fijado");
        compare(uno(filas[0], "tipo").text, "Texto");
        compare(uno(filas[0], "fijar").kind, "p");
        compare(uno(filas[1], "fijar").kind, "");
        verify(filas[0].selected);
        verify(!filas[1].selected);
        compare(todos(p, "vacio").length, 0);
        compare(todos(p, "sin-historial").length, 0);
    }

    function test_imagen_y_color() {
        ignoreWarning(/QML Image: Cannot open: file:\/\/\/no(%20| )existe\/2\.png/);
        const p = abrir(true, [], [
            { id: "2", kind: "image", text: "", image: "/no existe/2.png", info: "png 1920x1080" },
            texto("1", "#336699")
        ], 3);
        const filas = todos(p, "fila");
        compare(uno(filas[0], "texto").text, "Imagen, 1920 × 1080");
        compare(uno(filas[0], "circulo").source, "file:///no%20existe/2.png");
        verify(Qt.colorEqual(uno(filas[1], "circulo").color, "#336699"));
        wait(100);
    }

    function test_teclas_copian_y_cierran() {
        const p = lleno();
        keyClick(Qt.Key_Down);
        verify(todos(p, "fila")[1].selected);
        keyClick(Qt.Key_Return);
        compare(mandado(), [{ cmd: "clip_copy", id: "12", pinned: false }]);
        compare(cierres, 1);
    }

    function test_flechas_dan_la_vuelta() {
        const p = lleno();
        keyClick(Qt.Key_Up);
        verify(todos(p, "fila")[2].selected);
        keyClick(Qt.Key_Down);
        verify(todos(p, "fila")[0].selected);
    }

    function test_clic_copia_y_cierra() {
        const p = lleno();
        const fila = todos(p, "fila")[2];
        mouseClick(fila, 60, fila.height / 2);
        compare(mandado(), [{ cmd: "clip_copy", id: "11", pinned: false }]);
        compare(cierres, 1);
    }

    function test_supr_borra() {
        const p = lleno();
        keyClick(Qt.Key_Delete);
        compare(mandado(), [{ cmd: "clip_delete", id: "a.txt", pinned: true }]);
        compare(cierres, 0);
        // Si se borró la última y estaba elegida, queda elegida la nueva última.
        keyClick(Qt.Key_Up);
        iconos(2);
        historial(true, [], [texto("12", "doce")]);
        compare(p.sel, 0);
        verify(todos(p, "fila")[0].selected);
    }

    // Con el panel abierto puede entrar otra copia: la elegida sigue siendo la misma entrada.
    function test_la_elegida_sigue_a_su_entrada() {
        const p = lleno();
        keyClick(Qt.Key_Down);
        iconos(8);
        historial(true, [texto("a.txt", "fijado")], [texto("13", "trece"), texto("12", "doce"), texto("11", "once")]);
        compare(p.sel, 2);
        tryVerify(() => todos(p, "fila")[2].selected);
        keyClick(Qt.Key_Return);
        compare(mandado(), [{ cmd: "clip_copy", id: "12", pinned: false }]);
    }

    // Al abrir queda el historial de la vez anterior hasta que llega el nuevo: sin haber
    // elegido nada, Enter copia lo último.
    function test_sin_elegir_queda_la_primera() {
        historial(true, [], [texto("11", "once")]);
        iconos(3);
        const p = createTemporaryObject(portapapeles, caso);
        p.panel = { close: () => caso.cierres++ };
        waitForRendering(p);
        Stub.proceso.escrito = [];
        iconos(4);
        historial(true, [], [texto("12", "doce"), texto("11", "once")]);
        compare(p.sel, 0);
        keyClick(Qt.Key_Return);
        compare(mandado(), [{ cmd: "clip_copy", id: "12", pinned: false }]);
    }

    function test_boton_fija_sin_cerrar() {
        const p = lleno();
        const filas = todos(p, "fila");
        mouseClick(uno(filas[0], "fijar"));
        mouseClick(uno(filas[1], "fijar"));
        compare(mandado(), [
            { cmd: "clip_pin", id: "a.txt", pinned: true },
            { cmd: "clip_pin", id: "12", pinned: false }
        ]);
        compare(cierres, 0);
    }

    function test_buscar() {
        const p = lleno();
        keyClick(Qt.Key_Down);
        // La lista se rehace solo cuando cambia lo que coincide: con "o" siguen las tres,
        // desde "on" queda solo "once".
        iconos(2);
        for (const k of "once")
            keyClick(k);
        compare(todos(p, "fila").length, 1);
        compare(p.sel, 0);
        for (const k of "zzz")
            keyClick(k);
        compare(todos(p, "fila").length, 0);
        compare(uno(p, "vacio").text, "Nada copiado coincide.");
        // Sin filas, ni Enter ni Supr mandan nada.
        keyClick(Qt.Key_Return);
        keyClick(Qt.Key_Delete);
        compare(mandado(), []);
        compare(cierres, 0);
    }
}
