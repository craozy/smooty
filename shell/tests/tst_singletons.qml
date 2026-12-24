import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"

// Config, Core y Theme contra los stubs de Quickshell (ver stubs/README.md).
TestCase {
    name: "Singletons"

    function pedidos() {
        return Stub.proceso.escrito.map(l => JSON.parse(l));
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function initTestCase() {
        // Los singletons se crean al usarlos.
        verify(Core);
        verify(Theme);
    }

    function test_1_primer_arranque_escribe_los_valores_por_defecto() {
        compare(Quickshell.ejecutado, [["mkdir", "-p", "/home/prueba/.config/smooty"]]);
        compare(Stub.archivo.path, "/home/prueba/.config/smooty/config.json");
        verify(!Config.leido);
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        verify(Config.leido);
        tryCompare(Stub.archivo, "guardados", 1);
        compare(JSON.parse(Stub.archivo.disco).barra, "islas");
    }

    function test_2_set_junta_los_cambios_y_sincroniza() {
        Config.set("escala", 130);
        Config.set("rebote", 20);
        Config.set("calma", "si");
        compare(Stub.archivo.guardados, 1);
        compare(Config.em, 16 * 130 / 100);
        compare(Motion.rebote, 20);
        compare(Motion.still, true);
        // Una relectura antes de guardar no pisa el cambio.
        Stub.archivo.reload();
        compare(Config.c.rebote, 20);
        tryCompare(Stub.archivo, "guardados", 2);
        compare(JSON.parse(Stub.archivo.disco).rebote, 20);
    }

    function test_3_cambios_en_el_disco() {
        Stub.archivo.disco = '{"velocidad": 150, "calma": "si"}';
        Stub.archivo.reload();
        compare(Motion.velocidad, 150);
        compare(Config.c.escala, 100);
        // Si el archivo desaparece después, se conserva lo que hay.
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        compare(Config.c.velocidad, 150);
    }

    function test_4_al_arrancar_pide_espacios_y_paleta() {
        compare(Stub.proceso.command, ["sh", "-c", '"$0" serve; exit $?', "smooty-core"]);
        Stub.proceso.escrito = [];
        Stub.proceso.started();
        compare(pedidos().map(p => p.cmd), ["workspace_count", "palette", "themes", "greeter_sync", "wallpaper_dir"]);
        verify(Core.fondosDir.startsWith("/"));
        verify(Core.fondosDir.endsWith("/shell/assets/fondos/"));
        compare(pedidos()[1].path, Core.fondosDir + "cordillera.jpg");
    }

    function test_5_cambios_de_config_vuelven_a_pedir() {
        Stub.proceso.escrito = [];
        Config.set("alto", 44);
        compare(pedidos(), []);
        Config.set("modo", "claro");
        compare(pedidos().map(p => p.cmd), ["palette"]);
        compare(pedidos()[0].dark, false);
        Config.set("espacios", 7);
        compare(pedidos()[1], { cmd: "workspace_count", n: 7 });
        Core.focusWorkspace(3);
        compare(pedidos()[2], { cmd: "focus_workspace", id: "3" });
        // `~/` en la imagen propia es la carpeta personal.
        Config.set("fondoPropio", "~/fotos/mar.jpg");
        compare(pedidos()[3].path, "/home/prueba/fotos/mar.jpg");
        Config.set("fondoPropio", "");
    }

    function test_6_eventos() {
        compare(String(Theme.surface), "#15121a");
        evento({ ev: "compositor", name: "niri" });
        evento({ ev: "workspaces", outputs: [{ output: "DP-1", focused: true, workspaces: [] }] });
        evento({ ev: "window", app_id: "foot", title: "Terminal" });
        const colors = {};
        for (const k of Object.keys(Core.colors))
            colors[k] = "#102030";
        evento({ ev: "palette", seeds: [[302, 0.14]], colors: colors });
        ignoreWarning("smooty-core: se cayó el socket");
        evento({ ev: "error", msg: "se cayó el socket" });
        compare(Core.compositor, "niri");
        compare(Core.outputFor("DP-1").focused, true);
        compare(Core.outputFor("eDP-1"), null);
        compare(Core.windowTitle, "Terminal");
        compare(Core.seeds, [[302, 0.14]]);
        compare(String(Theme.surface), "#102030");
        compare(String(Theme.onter), "#102030");
        fuzzyCompare(Theme.glass.a, Config.c.opacidad / 100, 0.01);
    }

    function test_7_reinicia_el_nucleo() {
        Stub.proceso.running = false;
        // Sin núcleo no se escribe.
        Stub.proceso.escrito = [];
        Core.focusWorkspace("1");
        compare(pedidos(), []);
        tryCompare(Stub.proceso, "running", true, 2000);
        compare(Core.compositor, "niri");
    }

    function test_8_espera_mas_cada_vez_que_no_arranca() {
        // El intento anterior no llegó a arrancar: ahora espera 2 s.
        Stub.proceso.running = false;
        wait(1500);
        verify(!Stub.proceso.running);
        tryCompare(Stub.proceso, "running", true, 1500);
        // Cuando el núcleo habla, vuelve a esperar 1 s (si no, serían 4).
        Stub.proceso.started();
        evento({ ev: "compositor", name: "niri" });
        Stub.proceso.running = false;
        tryCompare(Stub.proceso, "running", true, 1900);
    }

    // `sh` arranca siempre, aunque no esté smooty-core: eso no cuenta como que arrancó. Sale
    // con 127, se avisa y se espera cada vez más.
    function test_9_sin_nucleo_avisa_y_espera_mas() {
        Stub.proceso.started();
        // 126: está pero no se puede ejecutar.
        ignoreWarning("no se puede ejecutar smooty-core (¿SMOOTY_CORE sin permiso de ejecución?)");
        Stub.proceso.exited(126, 0);
        ignoreWarning("no se encontró smooty-core (PATH o SMOOTY_CORE)");
        Stub.proceso.running = false;
        Stub.proceso.exited(127, 0);
        // El intento anterior ya esperó 1 s: ahora son 2.
        wait(1500);
        verify(!Stub.proceso.running);
        tryCompare(Stub.proceso, "running", true, 1500);
        // Otra salida no avisa nada.
        Stub.proceso.running = false;
        Stub.proceso.exited(1, 0);
        tryCompare(Stub.proceso, "running", true, 4500);
    }
}
