import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../settings/sections"

// Ajustes → Terminal: el estilo del prompt, la letra y el tamaño.
TestCase {
    id: caso
    name: "Terminal"
    when: windowShown
    width: 800
    height: 1400
    visible: true

    readonly property var caps: ({ ev: "caps", matugen: false, nvim: false, starship: true, zen: "", chooser: "", os: "", others: [], fonts: ["Hack", "JetBrains Mono"] })

    Item {
        id: ventana
        property Item overlay: capa
        property bool iconos: false
    }

    Terminal {
        id: terminal
        width: 760
        win: ventana
    }

    Item {
        id: capa
        anchors.fill: parent
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function pedidos(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function hijo(nombre, padre) {
        const it = findChild(padre || terminal, nombre);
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
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
    }

    function init() {
        evento(caps);
        evento({ ev: "themes", apps: [] });
        Config.set("temas", { kitty: 1, gtk: 0, qt: 0, bordes: 1, nvim: 0, zen: 0, prompt: 0 });
        Config.set("promptEstilo", "pildoras");
        Config.set("terLetra", "");
        Config.set("terTam", 0);
        Config.set("sinLinea", []);
        Stub.proceso.escrito = [];
    }

    function test_elegir_un_prompt() {
        verify(hijo("prompt-ninguno").chosen);
        tocar(hijo("prompt-bloques"));
        compare(Config.c.promptEstilo, "bloques");
        compare(Config.c.temas.prompt, 1);
        verify(hijo("prompt-bloques").chosen);
        verify(!hijo("prompt-ninguno").chosen);
        // El resto de los temas queda igual.
        compare(Config.c.temas.kitty, 1);
        tocar(hijo("prompt-ninguno"));
        compare(Config.c.temas.prompt, 0);
        verify(hijo("prompt-ninguno").chosen);
    }

    function test_la_linea_de_la_shell() {
        tocar(hijo("prompt-simple"));
        evento({ ev: "themes", apps: [{ id: "prompt", on: true, linked: false, file: Config.home + "/.bashrc", msg: "" }] });
        const fila = hijo("linea-prompt");
        compare(fila.label, "¿Agregar la línea en ~/.bashrc?");
        tocar(hijo("si", fila));
        compare(pedidos("theme_link"), [{ cmd: "theme_link", id: "prompt" }]);
        evento({ ev: "themes", apps: [{ id: "prompt", on: true, linked: true, file: Config.home + "/.bashrc", msg: "" }] });
        verify(!fila.visible);
    }

    function test_el_error_del_prompt() {
        tocar(hijo("prompt-simple"));
        evento({ ev: "themes", apps: [{ id: "prompt", on: true, linked: false, file: "", msg: "tu shell es otra" }] });
        compare(hijo("prompt-estado").desc, "tu shell es otra");
        compare(hijo("prompt-estado").descColor, Theme.err);
    }

    function test_sin_starship_no_se_elige() {
        evento(Object.assign({}, caps, { starship: false }));
        verify(!hijo("prompt-simple").visible);
        verify(hijo("prompt-estado").desc.indexOf("starship") >= 0);
    }

    function test_achicar_y_agrandar() {
        compare(hijo("tam").text, "–");
        verify(!hijo("tam-auto").visible);
        tocar(hijo("tam-menos"));
        compare(Config.c.terTam, 10);
        compare(hijo("tam").text, "10");
        tocar(hijo("tam-menos"));
        tocar(hijo("tam-mas"));
        compare(Config.c.terTam, 10);
        compare(hijo("muestra").font.pixelSize, Math.round(10 * 96 / 72));
        tocar(hijo("tam-auto"));
        compare(Config.c.terTam, 0);
    }

    function test_elegir_la_letra() {
        const lista = hijo("letra");
        compare(lista.currentText, "Automática");
        tocar(lista);
        tocar(hijo("fila-1", capa));
        compare(Config.c.terLetra, "Hack");
        compare(hijo("muestra").font.family, "Hack");
    }

    function test_sin_el_tema_de_kitty_no_hay_letra() {
        tocar(hijo("interruptor", hijo("tema-kitty")));
        compare(Config.c.temas.kitty, 0);
        verify(!hijo("fila-letra").visible);
        verify(!hijo("fila-tam").visible);
    }
}
