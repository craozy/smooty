import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../../core/tests/fixtures/display/juego.js" as J

// El estado de la ventana de Ajustes y los pedidos nuevos de Core.
TestCase {
    name: "SettingsEstado"

    SignalSpy {
        id: logind
        target: Core
        signalName: "logind"
    }

    function pedidos() {
        return Stub.proceso.escrito.map(l => JSON.parse(l));
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function initTestCase() {
        verify(Core);
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        verify(Config.leido);
    }

    function init() {
        Settings.close();
        Panels.close();
        Stub.proceso.escrito = [];
        Quickshell.screens = [];
    }

    // El primero en correr: todavía nadie eligió una sección.
    function test_abre_en_apariencia() {
        Settings.open("", "DP-1");
        compare(Settings.tab, "apariencia");
    }

    function test_open_fondo_va_a_apariencia_y_cierra_el_panel() {
        Panels.toggle("ctl", "DP-1");
        compare(Panels.current, "ctl");
        Settings.open("fondo", "DP-1");
        compare(Settings.tab, "apariencia");
        compare(Settings.jump, "fondo");
        compare(Settings.screen, "DP-1");
        verify(Settings.shown);
        compare(Panels.current, "");
    }

    function test_open_una_seccion_o_nada() {
        Settings.open("atajos", "DP-1");
        compare(Settings.tab, "atajos");
        compare(Settings.jump, "");
        // Sin sección, queda la que estaba.
        Settings.close();
        Settings.open("", "DP-1");
        compare(Settings.tab, "atajos");
        verify(Settings.shown);
    }

    function test_open_recien_abierta_no_esta_movida() {
        Settings.open("", "DP-1");
        Settings.moved = true;
        // Ya abierta, se queda donde la movieron.
        Settings.open("red", "DP-1");
        verify(Settings.moved);
        Settings.close();
        Settings.open("", "DP-1");
        verify(!Settings.moved);
    }

    function test_open_sin_monitor() {
        evento({
            ev: "workspaces",
            outputs: [
                { output: "DP-1", focused: false, workspaces: [] },
                { output: "HDMI-A-1", focused: true, workspaces: [] }
            ]
        });
        Settings.open("", "");
        compare(Settings.screen, "HDMI-A-1");
        // Sin monitor con el foco, el principal.
        Settings.close();
        evento({ ev: "workspaces", outputs: [] });
        Quickshell.screens = [{ name: "eDP-1" }];
        Settings.open("", "");
        compare(Settings.screen, "eDP-1");
    }

    function test_toggle_cierra_o_mueve() {
        Settings.toggle("DP-1");
        verify(Settings.shown);
        compare(Settings.screen, "DP-1");
        Settings.toggle("DP-1");
        verify(!Settings.shown);
        Settings.toggle("DP-1");
        Settings.toggle("HDMI-A-1");
        verify(Settings.shown);
        compare(Settings.screen, "HDMI-A-1");
        // Sin monitor, cierra donde esté.
        Settings.toggle("");
        verify(!Settings.shown);
    }

    function test_close_suelta_la_captura_y_conserva_max() {
        Settings.open("atajos", "DP-1");
        Settings.max = true;
        Settings.capturing = true;
        Settings.close();
        verify(!Settings.shown);
        verify(!Settings.capturing);
        verify(Settings.max);
        Settings.max = false;
    }

    function test_zen_install_no_guarda_la_contrasena() {
        Core.zenInstall("clave");
        compare(pedidos(), [{ cmd: "zen_install", password: "clave" }]);
        Core.greeterAuto(true, "ana", "Niri", "clave");
        compare(pedidos()[1], { cmd: "greeter_auto", on: true, user: "ana", session: "Niri", password: "clave" });
        for (const k in Core) {
            const v = Core[k];
            // `data` son los objetos de adentro: el Process de prueba guarda lo escrito en el caño.
            if (k === "data" || typeof v === "function")
                continue;
            let texto;
            try {
                texto = JSON.stringify(v);
            } catch (e) {
                texto = String(v);
            }
            verify(!texto || texto.indexOf("clave") < 0, k);
        }
    }

    // Con los eventos que emite el núcleo de verdad (los verifica core/tests/display.rs):
    // "Pantalla completa" queda guardada como "juego", aunque el compositor la dé apagada.
    function test_confirmar_la_pantalla_la_guarda() {
        const modo = J.REQUEST.mode;
        Core.setDisplay("DP-1", modo);
        evento(J.EVENTS[1]);
        compare(Core.display.pending, "DP-1");
        Core.confirmDisplay();
        // Se guarda recién cuando el núcleo responde que lo conservó.
        compare(Config.c.pantallas, {});
        // Una respuesta sin `confirmed` (por ejemplo, la vuelta atrás) no guarda.
        evento(Object.assign({}, J.EVENTS[2], { confirmed: [] }));
        compare(Config.c.pantallas, {});
        evento(J.EVENTS[2]);
        compare(Config.c.pantallas["DP-1"], { w: 2560, h: 1440, hz: 143.998, escala: 125, rot: 90, vrr: "juego" });
        compare(pedidos(), [
            { cmd: "set_display", output: "DP-1", mode: modo },
            { cmd: "confirm_display" }
        ]);
        // Sin nada pendiente, solo se avisa al núcleo.
        evento({ ev: "display", outputs: [], pending: "" });
        Config.set("pantallas", {});
        Core.confirmDisplay();
        compare(Config.c.pantallas, {});
    }

    function test_cada_funcion_manda_su_pedido() {
        Core.writeConfig({ binds: {} }, true);
        Core.captureBinds(true);
        Core.switchLayout();
        Core.queryDisplay();
        Core.revertDisplay();
        Core.screenPower(false);
        Core.setThemes(["kitty"], [{ input: "/t", output: "/o" }], { prompt: "simple", font: "", size: 9 });
        Core.themeLink("gtk");
        Core.nvimInstall(false);
        Core.sleepReady();
        Core.setRuido(true);
        Core.wallpaperDir("~/Fondos");
        Core.greeterSync({ same: true });
        compare(pedidos(), [
            { cmd: "write_config", settings: { binds: {} }, force: true },
            { cmd: "capture_binds", on: true },
            { cmd: "switch_layout" },
            { cmd: "display_query" },
            { cmd: "revert_display" },
            { cmd: "screen_power", on: false },
            { cmd: "themes", apps: ["kitty"], custom: [{ input: "/t", output: "/o" }], terminal: { prompt: "simple", font: "", size: 9 } },
            { cmd: "theme_link", id: "gtk" },
            { cmd: "nvim_install", force: false },
            { cmd: "sleep_ready" },
            { cmd: "ruido", on: true },
            { cmd: "wallpaper_dir", path: "~/Fondos" },
            { cmd: "greeter_sync", look: { same: true } }
        ]);
    }

    function test_eventos_nuevos_llegan_a_sus_propiedades() {
        evento({ ev: "caps", os: "Arch", matugen: true, rnnoise: false, nvim: true, zen: "", others: [], chooser: "zenity" });
        compare(Core.caps.chooser, "zenity");
        evento({ ev: "binds", actions: [{ id: "run", label: "Launcher", group: "Smooty", keys: "Super", mods_only: false }] });
        compare(Core.binds.length, 1);
        evento({ ev: "compositor_config", state: "preguntar", path: "/h/c", backup: "", msg: "" });
        compare(Core.compositorConfig.state, "preguntar");
        evento({ ev: "themes", apps: [{ id: "kitty", on: true, linked: true, file: "", msg: "" }] });
        compare(Core.themes[0].id, "kitty");
        evento({ ev: "keyboard", layouts: ["latam"], current: 0, short: "LA" });
        compare(Core.keyboard.short, "LA");
        evento({ ev: "zen", state: "listo", msg: "" });
        compare(Core.zen.state, "listo");
        evento({ ev: "nvim", state: "preguntar", backup: "", msg: "" });
        compare(Core.nvim.state, "preguntar");
        evento({ ev: "ruido", available: true, on: false });
        compare(Core.ruido.available, true);
        evento({ ev: "wallpapers", dir: "/h/F", files: ["a.jpg"] });
        compare(Core.wallpapers.files, ["a.jpg"]);
        evento({ ev: "greeter", installed: true, writable: false, auto_user: "", msg: "", sessions: ["Niri"] });
        compare(Core.greeter.sessions, ["Niri"]);
    }

    function test_logind_es_una_senal() {
        logind.clear();
        evento({ ev: "logind", event: "lock" });
        compare(logind.count, 1);
        compare(logind.signalArguments[0][0], "lock");
    }

    function test_arranque_avisa_y_manda_lo_nuevo() {
        let veces = 0;
        const contar = () => veces++;
        Core.started.connect(contar);
        Stub.proceso.started();
        Core.started.disconnect(contar);
        compare(veces, 1);
        const cmds = pedidos().map(p => p.cmd);
        verify(cmds.indexOf("themes") >= 0);
        verify(cmds.indexOf("greeter_sync") >= 0);
        verify(cmds.indexOf("wallpaper_dir") >= 0);
    }
}
