import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../bar"

// La isla del idioma del teclado.
TestCase {
    id: caso
    name: "Idioma"
    when: windowShown
    width: 200
    height: 100
    // TestCase es invisible por defecto y así no recibe el mouse.
    visible: true

    Lang {
        id: isla
        x: 20
        y: 20
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function pedidos() {
        return Stub.proceso.escrito.map(l => JSON.parse(l));
    }

    function textos(item) {
        let out = typeof item.text === "string" ? [item.text] : [];
        for (let i = 0; i < item.children.length; i++)
            out = out.concat(textos(item.children[i]));
        return out;
    }

    function initTestCase() {
        verify(Core);
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        verify(Config.leido);
    }

    function test_se_ve_con_teclado_y_cambia_al_clic() {
        verify(!isla.shown);

        evento({ ev: "keyboard", layouts: ["Spanish", "English (US)"], current: 0, short: "ES" });
        verify(isla.shown);
        compare(textos(isla.face), ["ES"]);
        verify(isla.implicitWidth > 2 * isla.pad);

        Stub.proceso.escrito = [];
        mouseClick(isla);
        compare(pedidos(), [{ cmd: "switch_layout" }]);
    }
}
