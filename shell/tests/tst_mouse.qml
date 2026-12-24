import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../settings/sections"

// Ajustes → Mouse: qué cursor se usa y cómo se le pide al núcleo.
TestCase {
    id: caso
    name: "Mouse"
    when: windowShown
    width: 900
    height: 900
    visible: true

    Item {
        id: ventana
        property Item overlay: capa
        property bool iconos: false
    }

    Mouse {
        id: mouse
        width: 860
        win: ventana
    }

    Item {
        id: capa
        anchors.fill: parent
    }

    function cursor(cambios) {
        Stub.proceso.stdout.read(JSON.stringify(Object.assign({ ev: "cursor", theme: "", size: 24, preview: "", themes: ["Adwaita", "Hackneyed"], busy: false, msg: "" }, cambios)));
    }

    function pedidos(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function hijo(nombre, padre) {
        const it = findChild(padre || mouse, nombre);
        verify(it, nombre);
        return it;
    }

    function tocar(item) {
        verify(item.visible, "no se ve");
        // Que las columnas terminen de acomodar antes de apuntar.
        wait(50);
        mouseClick(item);
    }

    function initTestCase() {
        Gen.start();
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        Stub.proceso.stdout.read(JSON.stringify({ ev: "compositor", name: "mango" }));
    }

    function init() {
        cursor({});
        Config.set("cursor", "sistema");
        Config.set("curTema", "");
        Config.set("curColor", "oscuro");
        Config.set("curSombra", 1);
        Config.set("curTam", 24);
        wait(700);
        Stub.proceso.escrito = [];
    }

    function test_de_fabrica_no_se_toca() {
        compare(hijo("seg-cursor").current, "sistema");
        for (const f of ["fila-tema", "fila-color", "fila-sombra", "fila-tamano", "fila-muestra"])
            verify(!hijo(f).visible, f);
    }

    function test_el_de_smooty_llega_al_nucleo_y_al_compositor() {
        mouse.elegir("smooty");
        verify(hijo("fila-color").visible && hijo("fila-sombra").visible && hijo("fila-tamano").visible);
        tocar(hijo("cur-sombra"));
        hijo("seg-color").picked("acento");
        tryVerify(() => pedidos("cursor").length === 1, 1000);
        compare(pedidos("cursor")[0], { cmd: "cursor", mode: "smooty", theme: "", style: "acento", shadow: false, size: 24 });
        // El tema va a la configuración recién cuando está dibujado.
        cursor({ busy: true });
        compare(hijo("fila-cursor").desc, "Dibujando el cursor…");
        verify(!hijo("fila-muestra").visible);
        wait(700);
        compare(pedidos("write_config").length, 0);
        cursor({ theme: "Smooty-1", preview: "/x/Smooty-1/muestra" });
        verify(hijo("fila-muestra").visible);
        tryVerify(() => pedidos("write_config").length === 1, 1000);
        compare(pedidos("write_config")[0].settings.cursor, { theme: "Smooty-1", size: 24 });
    }

    function test_otro_instalado_empieza_por_el_primero() {
        mouse.elegir("tema");
        compare(Config.c.curTema, "Adwaita");
        verify(hijo("fila-tema").visible && !hijo("fila-color").visible);
        tocar(hijo("cur-tema"));
        tocar(hijo("fila-1", capa));
        compare(Config.c.curTema, "Hackneyed");
    }

    function test_el_error_se_ve() {
        mouse.elegir("smooty");
        cursor({ msg: "no se pudieron bajar los cursores" });
        compare(hijo("fila-cursor").desc, "no se pudieron bajar los cursores");
        compare(hijo("fila-cursor").descColor, Theme.err);
    }

    function test_sin_temas_no_se_puede_elegir_otro() {
        cursor({ themes: [] });
        compare(hijo("seg-cursor").disabled, ["tema"]);
    }
}
