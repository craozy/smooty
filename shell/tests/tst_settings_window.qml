import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../bar"
import "../settings"
import "../settings/settings.js" as S

// La ventana de Ajustes: lugar y tamaño, arrastre, maximizar, búsqueda, animación y la barra de
// "¿Se ve bien?".
TestCase {
    id: caso
    name: "SettingsVentana"
    when: windowShown
    width: 2560
    height: 1440
    visible: true

    // Una barra de mentira: la isla de Ajustes arriba a la derecha.
    Item {
        id: barra
        property var screen: ({ name: "DP-1" })

        function islands() {
            return [{ sel: "#p-set", zone: 2, island: isla }];
        }
    }

    Item {
        id: isla
        x: 2400
        y: 10
        width: 40
        height: 40
    }

    SettingsHost {
        id: host
        width: 2560
        height: 1440
        bar: barra
    }

    Title {
        id: titulo
        output: "DP-1"
    }

    function win() {
        return findChild(host, "ventana");
    }

    function hijo(nombre) {
        const it = findChild(host, nombre);
        verify(it, nombre);
        return it;
    }

    // Las filas de la navegación, en orden.
    function filas() {
        const out = [];
        const lista = hijo("nav-lista");
        for (let i = 0; i < lista.children.length; i++) {
            const c = lista.children[i];
            if (c.objectName === "nav-fila")
                out.push(c);
        }
        return out;
    }

    // Los títulos de grupo y las filas, en el orden en que se ven.
    function columna() {
        const lista = hijo("nav-lista");
        lista.forceLayout();
        const out = [];
        for (let i = 0; i < lista.children.length; i++) {
            const c = lista.children[i];
            if (c.objectName === "nav-fila" || c.objectName === "nav-titulo")
                out.push(c);
        }
        out.sort((a, b) => a.y - b.y);
        return out.map(c => c.objectName === "nav-titulo" ? "# " + c.modelData.title : c.modelData.tab);
    }

    // Arrastra la cabecera (dx, dy). Se mide contra la pantalla: mouseDrag mediría contra la
    // cabecera, que se mueve con la ventana.
    function arrastrar(dx, dy) {
        const p = hijo("cabecera").mapToItem(caso, 100, 30);
        mousePress(caso, p.x, p.y);
        mouseMove(caso, p.x + dx / 2, p.y + dy / 2);
        mouseMove(caso, p.x + dx, p.y + dy);
        mouseRelease(caso, p.x + dx, p.y + dy);
    }

    function pedidos() {
        return Stub.proceso.escrito.map(l => JSON.parse(l));
    }

    function pantalla(pending, escala) {
        Stub.proceso.stdout.read(JSON.stringify({
            ev: "display",
            outputs: [{ name: "DP-1", mode: { width: 2560, height: 1440, hz: 144 }, scale: escala || 1, transform: 0, vrr: "no" }],
            pending: pending
        }));
    }

    function initTestCase() {
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        compare(Config.em, 16);
    }

    function init() {
        Motion.still = true;
        Settings.close();
        Settings.max = false;
        Settings.moved = false;
        Settings.query = "";
        Settings.jump = "";
        Settings.tab = "barra";
        host.width = 2560;
        host.height = 1440;
        pantalla("");
        Stub.proceso.escrito = [];
    }

    function cleanup() {
        Settings.close();
        Motion.still = false;
    }

    function test_opens_centered_with_size() {
        verify(!host.visibleHere);
        verify(!win().visible);
        Settings.open("", "DP-1");
        verify(host.visibleHere);
        verify(win().visible);
        compare(win().width, 1056);
        compare(win().height, 736);
        // Centrada en lo que deja la barra.
        const g = Config.c.separacion, bar = Config.c.alto;
        compare(win().x, (2560 - 1056) / 2);
        compare(win().y, bar + 2 * g + (1440 - bar - 3 * g - 4.2 * 16 - 736) / 2);
    }

    function test_otro_monitor_no_se_ve() {
        Settings.open("", "HDMI-A-1");
        verify(!host.visibleHere);
        verify(!win().visible);
    }

    function test_drag_header_clamps() {
        Settings.open("", "DP-1");
        const x0 = win().x, y0 = win().y;
        arrastrar(40, 50);
        verify(Settings.moved);
        compare(win().x, x0 + 40);
        compare(win().y, y0 + 50);
        compare(Settings.x, win().x);
        // Siempre queda algo a la vista.
        arrastrar(3000, 3000);
        compare(win().x, 2560 - 120);
        compare(win().y, 1440 - 90);
        // Si el monitor se achica, se vuelve a acomodar.
        host.width = 1920;
        host.height = 1080;
        compare(win().x, 1920 - 120);
        compare(win().y, 1080 - 90);
    }

    function test_max_fills() {
        Settings.open("", "DP-1");
        mouseClick(hijo("maximizar"));
        verify(Settings.max);
        const g = Config.c.separacion, bar = Config.c.alto;
        compare(win().x, g);
        compare(win().y, bar + 2 * g);
        compare(win().width, 2560 - 2 * g);
        compare(win().height, 1440 - bar - 3 * g);
        // Maximizada no se arrastra.
        arrastrar(40, 50);
        verify(!Settings.moved);
        compare(win().x, g);
        mouseClick(hijo("maximizar"));
        compare(win().width, 1056);
        mouseClick(hijo("cerrar"));
        verify(!Settings.shown);
    }

    function test_nav_and_search() {
        Settings.open("", "DP-1");
        compare(filas().length, 17);
        compare(hijo("titulo").text, "Barra superior");
        const campo = hijo("buscar");
        campo.text = "resolucion";
        compare(Settings.query, "resolucion");
        compare(filas().length, 1);
        compare(filas()[0].modelData.label, "Resolución");
        compare(filas()[0].modelData.short, "Pantalla");
        mouseClick(filas()[0]);
        compare(Settings.tab, "pantalla");
        compare(hijo("titulo").text, "Pantalla");
        campo.text = "zzzz";
        compare(filas().length, 0);
        verify(hijo("nav-nada").visible);
        campo.text = "";
        compare(filas().length, 17);
        verify(!hijo("nav-nada").visible);
    }

    // Una función de IA apagada no se ve en Apariencia: su fila lleva a IA → Funciones.
    function test_search_of_a_turned_off_ai_function_goes_to_ia() {
        const funciones = Config.c.ia.funciones;
        Config.set("ia", Object.assign({}, Config.c.ia, { funciones: Object.assign({}, funciones, { paleta: 0 }) }));
        Motion.still = true;
        Settings.open("", "DP-1");
        hijo("buscar").text = "paleta por desc";
        compare(filas().length, 1);
        compare(filas()[0].modelData.short, "Inteligencia");
        compare(filas()[0].modelData.jump, "mc-iafun");
        Config.set("ia", Object.assign({}, Config.c.ia, { funciones: Object.assign({}, funciones, { paleta: 1 }) }));
        Motion.still = true;
        compare(filas()[0].modelData.short, "Apariencia");
        compare(filas()[0].modelData.jump, "mc-pal");
        hijo("buscar").text = "";
    }

    function test_nav_titles_each_group() {
        Settings.open("", "DP-1");
        const esperado = [];
        for (const g of S.GROUPS)
            esperado.push("# " + g[0], ...g[1]);
        compare(columna(), esperado);
        // Buscando no hay títulos.
        hijo("buscar").text = "resolucion";
        compare(columna(), ["pantalla"]);
        hijo("buscar").text = "";
        compare(columna(), esperado);
    }

    function test_search_goes_down_to_the_card() {
        const original = S.FILES.modulos;
        S.FILES.modulos = "../tests/fixtures/SeccionTarjetas.qml";
        Settings.open("", "DP-1");
        hijo("buscar").text = "estilo del reloj";
        compare(filas().length, 1);
        compare(filas()[0].modelData.jump, "mc-clock");
        mouseClick(filas()[0]);
        compare(Settings.tab, "modulos");
        tryCompare(Settings, "jump", "");
        const tarjeta = hijo("mc-clock");
        verify(tarjeta.y > 2000);
        compare(hijo("cuerpo").contentY, tarjeta.y + 0.2 * 16);
        // Sin tarjeta, la sección queda arriba.
        hijo("buscar").text = "módulos y estilos";
        mouseClick(filas()[0]);
        compare(Settings.jump, "");
        compare(hijo("cuerpo").contentY, 0);
        Settings.close();
        S.FILES.modulos = original;
    }

    function test_loads_section_only_while_visible_and_jumps() {
        const cuerpo = hijo("cuerpo"), carga = hijo("seccion");
        compare(carga.item, null);
        Settings.open("apariencia", "DP-1");
        verify(carga.item);
        compare(carga.item.win, win());
        verify(String(carga.source).endsWith("sections/Apariencia.qml"));
        const relleno = Qt.createQmlObject("import QtQuick; Item { width: 10; height: 2000 }", carga.item);
        const parte = Qt.createQmlObject("import QtQuick; Item { objectName: 'parte'; width: 10; height: 1000 }", carga.item);
        Settings.jump = "parte";
        tryCompare(Settings, "jump", "");
        verify(parte.y > 2000);
        compare(cuerpo.contentY, parte.y + 0.2 * 16);
        Settings.tab = "red";
        compare(cuerpo.contentY, 0);
        Settings.close();
        compare(carga.item, null);
    }

    function test_close_waits_animation() {
        Motion.still = false;
        Settings.open("", "DP-1");
        // Sale de la isla de Ajustes, chica y transparente.
        verify(win().scale < 0.5);
        verify(win().opacity < 0.5);
        tryCompare(win(), "scale", 1, 3000);
        compare(win().opacity, 1);
        Settings.close();
        wait(100);
        verify(host.visibleHere);
        verify(win().visible);
        verify(win().scale < 1);
        wait(200);
        verify(!host.visibleHere);
        verify(!win().visible);
    }

    function test_still_has_no_animation() {
        compare(host.openDuration, 0);
        compare(host.closeDuration, 0);
        Settings.open("", "DP-1");
        compare(win().scale, 1);
        compare(win().opacity, 1);
        Settings.close();
        verify(!host.visibleHere);
    }

    function test_open_scrolls_nav_to_selected() {
        // Un monitor bajo: la lista no entra y se desplaza.
        host.height = 500;
        Settings.open("apariencia", "DP-1");
        const nav = hijo("nav");
        const vista = () => {
            const f = filas().find(c => c.current);
            return f.y >= nav.contentY && f.y + f.height <= nav.contentY + nav.height;
        };
        compare(nav.contentY, 0);
        // Ya abierta, pedir otra sección la trae a la vista.
        Settings.open("sistema", "DP-1");
        tryVerify(vista);
        verify(nav.contentY > 0);
        // Y también si era la que ya estaba.
        nav.contentY = 0;
        Settings.open("sistema", "DP-1");
        tryVerify(vista);
    }

    function test_section_groups_are_spaced() {
        Settings.open("red", "DP-1");
        compare(hijo("seccion").item.spacing, 1.4 * Config.em);
    }

    function test_keep_bar_counts() {
        Settings.open("pantalla", "DP-1");
        // Lo que la sección pide al abrirse (la pantalla y el brillo) no es de la barra.
        Stub.proceso.escrito = [];
        const barra = hijo("keep");
        verify(!barra.visible);
        pantalla("DP-1");
        verify(barra.visible);
        compare(barra.n, 15);
        wait(2100);
        compare(barra.n, 13);
        // Otro cambio antes de confirmar vuelve a empezar la cuenta, como la del núcleo.
        pantalla("DP-1", 1.5);
        compare(barra.n, 15);
        mouseClick(hijo("volver"));
        compare(pedidos(), [{ cmd: "revert_display" }]);
        Stub.proceso.escrito = [];
        mouseClick(hijo("conservar"));
        compare(pedidos(), [{ cmd: "confirm_display" }]);
        pantalla("");
        verify(!barra.visible);
    }

    // La vuelta atrás al llegar a 0 la hace el núcleo.
    function test_keep_bar_sends_nothing_at_zero() {
        Settings.open("pantalla", "DP-1");
        // Lo que la sección pide al abrirse (la pantalla y el brillo) no es de la barra.
        Stub.proceso.escrito = [];
        const barra = hijo("keep");
        pantalla("DP-1");
        barra.n = 1;
        tryCompare(barra, "n", 0, 2000);
        wait(1100);
        compare(barra.n, 0);
        compare(pedidos(), []);
    }

    function test_title_says_ajustes() {
        const texto = () => titulo.face.children[0].text;
        compare(texto(), "Escritorio vacío");
        Settings.open("", "DP-1");
        compare(texto(), "Ajustes");
        Settings.open("", "HDMI-A-1");
        compare(texto(), "Escritorio vacío");
    }

    // Quickshell calcula la máscara de clics al agregar `region` y solo la rehace si cambia su
    // x, y, ancho o alto: no mira `scale` ni `transform`. Tiene que estar en su lugar final
    // desde el primer momento, o la ventana queda abierta sin recibir clics.
    function test_z_la_mascara_no_sigue_la_animacion() {
        Motion.still = false;
        Settings.open("", "DP-1");
        verify(host.visibleHere);
        verify(win().scale < 1, "la ventana recién nace del botón");
        const a = host.region.mapToItem(null, 0, 0), b = host.region.mapToItem(null, host.region.width, host.region.height);
        compare([a.x, a.y, b.x, b.y], [win().x, win().y, win().x + win().width, win().y + win().height]);
        Motion.still = true;
    }
}
