import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../panels"
import "../settings"
import "../settings/settings.js" as S

// El foco del teclado entre la ventana de Ajustes y los paneles, armados como en Bar.
TestCase {
    id: caso
    name: "SettingsFoco"
    when: windowShown
    width: 1600
    height: 900
    visible: true

    property var original

    Item {
        id: barra
        property var screen: ({ name: "DP-1" })

        function islands() {
            return [];
        }
    }

    SettingsHost {
        id: ajustes
        width: 1600
        height: 900
        bar: barra
    }

    PanelHost {
        id: paneles
        width: 1600
        height: 900
        focus: true
        bar: barra
        screenName: "DP-1"
        primary: true
        resolveFile: name => Qt.resolvedUrl("fixtures/Contenido.qml")
    }

    function hijo(nombre) {
        const it = findChild(ajustes, nombre);
        verify(it, nombre);
        return it;
    }

    function clic(item, x, y) {
        const p = item.mapToItem(caso, x, y);
        mouseClick(caso, p.x, p.y);
    }

    // Abre la sección del campo, escribe en él sin Enter y lo devuelve.
    function escribir(texto) {
        Settings.open("barra", "DP-1");
        const campo = hijo("campo");
        clic(campo, 10, 10);
        verify(campo.input.activeFocus);
        campo.input.text = texto;
        compare(Stub.escrituras, []);
        return campo;
    }

    function initTestCase() {
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        original = S.FILES.barra;
        S.FILES.barra = "../tests/fixtures/SeccionCampo.qml";
    }

    function cleanupTestCase() {
        S.FILES.barra = original;
    }

    function init() {
        Motion.still = true;
        Settings.close();
        Panels.close();
        tryVerify(() => paneles.instances.length === 0, 1000);
        Settings.tab = "red";
        Settings.query = "";
        Stub.escrituras = [];
    }

    function cleanup() {
        Settings.close();
        Panels.close();
        Motion.still = false;
    }

    function test_clic_en_el_fondo_entrega_lo_escrito_data() {
        // Lugares sin control: el costado, la cabecera y el cuerpo.
        return [
            { tag: "costado", item: "ventana", x: 100, y: 700 },
            { tag: "cabecera", item: "cabecera", x: 300, y: 30 },
            { tag: "cuerpo", item: "cuerpo", x: 300, y: 400 }
        ];
    }

    function test_clic_en_el_fondo_entrega_lo_escrito(d) {
        const campo = escribir("hola");
        clic(hijo(d.item), d.x, d.y);
        verify(!campo.input.activeFocus);
        compare(Stub.escrituras, ["hola"]);
    }

    function test_cambiar_de_seccion_entrega_lo_escrito() {
        escribir("hola");
        Settings.tab = "red";
        compare(Stub.escrituras, ["hola"]);
    }

    function test_cerrar_entrega_lo_escrito_data() {
        return [
            { tag: "quieto", still: true, cerrar: () => Settings.close() },
            { tag: "animado", still: false, cerrar: () => Settings.close() },
            { tag: "boton de la isla", still: true, cerrar: () => Settings.toggle("DP-1") },
            { tag: "otro monitor", still: true, cerrar: () => Settings.open("", "HDMI-A-1") }
        ];
    }

    function test_cerrar_entrega_lo_escrito(d) {
        Motion.still = d.still;
        const campo = escribir("hola");
        d.cerrar();
        // Ya entregado al cerrar, sin esperar a que termine la animación.
        compare(Stub.escrituras, ["hola"]);
    }

    function test_esc_cierra_el_panel_despues_de_usar_el_buscador() {
        Settings.open("red", "DP-1");
        const buscar = hijo("buscar");
        clic(buscar, 40, 20);
        verify(buscar.activeFocus);
        Settings.close();
        Panels.toggle("pow", "DP-1");
        verify(paneles.opened);
        keyClick(Qt.Key_Escape);
        compare(Panels.current, "");
    }

    function test_esc_cierra_un_panel_abierto_con_ajustes_a_la_vista() {
        Settings.open("red", "DP-1");
        clic(hijo("buscar"), 40, 20);
        Panels.toggle("pow", "DP-1");
        keyClick(Qt.Key_Escape);
        compare(Panels.current, "");
    }

    function test_esc_cierra_el_panel_si_se_cierra_ajustes_despues() {
        Settings.open("red", "DP-1");
        Panels.toggle("pow", "DP-1");
        clic(hijo("ventana"), 100, 700);
        Settings.close();
        keyClick(Qt.Key_Escape);
        compare(Panels.current, "");
    }

    function test_un_panel_de_paso_no_saca_el_foco() {
        const campo = escribir("hola");
        Panels.flash("osd", "DP-1");
        verify(paneles.busy);
        verify(campo.input.activeFocus);
    }
}
