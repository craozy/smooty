import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"

// Gen: lo que la shell le pide escribir al núcleo. Los tests van en orden.
TestCase {
    name: "Gen"

    function pedidos(cmd) {
        return Stub.proceso.escrito.map(l => JSON.parse(l)).filter(p => p.cmd === cmd);
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function permiso(state) {
        evento({ ev: "compositor_config", state: state, path: "/x", backup: "", msg: "" });
    }

    function app(id, categoria) {
        return { id: id, name: id, icon: "", command: [id, "%u"], categories: [categoria], noDisplay: false };
    }

    function initTestCase() {
        DesktopEntries.applications = { values: [app("foot", "TerminalEmulator"), app("firefox", "WebBrowser")] };
        Gen.start();
    }

    function test_1_la_primera_lectura_de_la_config_manda_todo() {
        evento({ ev: "compositor", name: "sway" });
        wait(700);
        // Sin config.json leído no se manda nada.
        compare(pedidos("write_config").length, 0);
        compare(pedidos("themes").length, 0);
        Stub.proceso.escrito = [];
        Stub.archivo.disco = '{"ruido": 1}';
        Stub.archivo.loaded();
        compare(pedidos("ruido"), [{ cmd: "ruido", on: true }]);
        wait(300);
        compare(pedidos("write_config").length, 0);
        tryVerify(() => pedidos("write_config").length === 1, 1000);
        const w = pedidos("write_config")[0];
        compare(w.force, false);
        compare(w.settings.apps, { terminal: "foot", browser: "firefox", files: "" });
        compare(w.settings.blur, false);
        compare(w.settings.borders.active, Core.colors.pri);
        tryVerify(() => pedidos("themes").length === 1, 1000);
        compare(pedidos("themes")[0].apps, ["kitty", "gtk", "zen"]);
        compare(pedidos("themes")[0].custom, []);
    }

    function test_2_las_apps_siguen_a_lo_instalado() {
        compare(Gen.terminal.command, "foot");
        compare(Gen.browser.command, "firefox");
        compare(Gen.files, null);
        compare(Gen.editor, null);
        Stub.proceso.escrito = [];
        DesktopEntries.applications = { values: [app("foot", "TerminalEmulator"), app("kitty", "TerminalEmulator"), app("nvim", "TextEditor")] };
        compare(Gen.terminal.id, "kitty");
        compare(Gen.editor.id, "nvim");
        compare(Gen.browser, null);
        tryVerify(() => pedidos("write_config").length === 1, 1000);
        compare(pedidos("write_config")[0].settings.apps, { terminal: "kitty", browser: "", files: "" });
    }

    function test_3_pide_permiso_una_vez() {
        const antes = Notifs.count;
        permiso("preguntar");
        compare(Notifs.count, antes + 1);
        compare(Notifs.list[0].title, "Smooty quiere manejar la configuración de Sway");
        compare(Notifs.list[0].body, "Abrí Ajustes → Atajos para decidir.");
        compare(Notifs.list[0].symbol, "settings_alert");
        permiso("preguntar");
        compare(Notifs.count, antes + 1);
        compare(Config.c.generar, "");
    }

    function test_4_aceptar_reemplaza() {
        Stub.proceso.escrito = [];
        Gen.accept();
        compare(Config.c.generar, "si");
        compare(pedidos("write_config").length, 1);
        compare(pedidos("write_config")[0].force, true);
    }

    function test_5_con_no_no_se_escribe() {
        Stub.proceso.escrito = [];
        Gen.decline();
        compare(Config.c.generar, "no");
        Config.set("atajos", { run: "Super + D" });
        Stub.proceso.started();
        wait(700);
        compare(pedidos("write_config").length, 0);
        // Al aceptar desde «no» va un solo pedido, el forzado.
        Stub.proceso.escrito = [];
        Gen.accept();
        wait(700);
        compare(pedidos("write_config").length, 1);
        compare(pedidos("write_config")[0].force, true);
        compare(pedidos("write_config")[0].settings.binds, { run: "Super + D" });
    }

    function test_6_escrito_deja_el_permiso_dado() {
        Config.set("generar", "");
        permiso("escrito");
        compare(Config.c.generar, "si");
    }

    function test_7_al_volver_a_arrancar_el_nucleo_se_escribe() {
        wait(700);
        Stub.proceso.escrito = [];
        Stub.proceso.started();
        tryVerify(() => pedidos("write_config").length === 1, 1000);
        compare(pedidos("write_config")[0].force, false);
    }

    function test_8_temas_y_ruido() {
        wait(700);
        Stub.proceso.escrito = [];
        Config.set("temas", Object.assign({}, Config.c.temas, { qt: 1 }));
        tryVerify(() => pedidos("themes").length === 1, 1000);
        compare(pedidos("themes")[0].apps, ["kitty", "gtk", "qt", "zen"]);
        Config.set("plantillas", [{ entrada: "/a", salida: "/b" }]);
        tryVerify(() => pedidos("themes").length === 2, 1000);
        compare(pedidos("themes")[1].custom, [{ input: "/a", output: "/b" }]);
        Config.set("ruido", 0);
        compare(pedidos("ruido"), [{ cmd: "ruido", on: false }]);
    }
}
