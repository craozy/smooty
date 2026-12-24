import QtQuick
import QtTest
import "../background"

TestCase {
    id: test
    name: "CircleReveal"
    when: windowShown
    width: 400
    height: 300
    visible: true

    readonly property string dir: decodeURIComponent(String(Qt.resolvedUrl("../assets/fondos/")).replace("file://", ""))

    Component {
        id: fabrica
        CircleReveal {
            width: 400
            height: 300
        }
    }

    function fondo(nombre) {
        return dir + nombre + ".jpg";
    }

    function crear(props) {
        const r = createTemporaryObject(fabrica, test, props || {});
        r.path = fondo("cordillera");
        tryCompare(r, "shownReady", true);
        return r;
    }

    function muestra(r, nombre) {
        return String(r.shown).endsWith("/" + nombre + ".jpg");
    }

    function test_la_primera_imagen_aparece_sin_transicion() {
        const r = crear();
        verify(muestra(r, "cordillera"));
        compare(r.radius, 0);
        compare(r.revealing, false);
    }

    function test_al_cambiar_crece_un_circulo_y_la_nueva_queda() {
        const r = crear();
        compare(r.maxRadius, 600);
        r.path = fondo("salar");
        tryCompare(r, "revealing", true);
        // Mientras crece, abajo sigue la anterior.
        verify(muestra(r, "cordillera"));
        verify(r.radius < r.maxRadius);
        tryCompare(r, "revealing", false, 3000);
        verify(muestra(r, "salar"));
        compare(r.radius, 0);
    }

    function test_el_circulo_se_centra_en_el_origen() {
        const r = crear({ origin: Qt.point(100, 50) });
        r.path = fondo("salar");
        tryVerify(() => r.radius > 0);
        const c = r.mask.children[0];
        compare(c.x + c.width / 2, 100);
        compare(c.y + c.height / 2, 50);
        compare(c.width, 2 * r.radius);
        compare(c.height, c.width);
        compare(c.radius, r.radius);
    }

    function test_el_origen_inicial_es_arriba_al_centro() {
        compare(crear().origin, Qt.point(200, 0));
    }

    function test_con_movimiento_reducido_es_inmediato() {
        const r = crear({ still: true });
        r.path = fondo("salar");
        tryVerify(() => muestra(r, "salar"));
        compare(r.revealing, false);
    }

    function test_activar_movimiento_reducido_termina_la_transicion() {
        const r = crear();
        r.path = fondo("salar");
        tryCompare(r, "revealing", true);
        r.still = true;
        tryVerify(() => muestra(r, "salar"));
        compare(r.revealing, false);
    }

    function test_cambiar_en_medio_arranca_de_nuevo() {
        const r = crear();
        r.path = fondo("salar");
        tryVerify(() => r.radius > 100);
        r.path = fondo("noche");
        verify(r.radius < 100);
        verify(muestra(r, "cordillera"));
        tryVerify(() => muestra(r, "noche"), 3000);
        tryCompare(r, "revealing", false);
    }

    function test_una_imagen_ilegible_deja_la_anterior() {
        const r = crear();
        ignoreWarning(new RegExp("no-existe"));
        r.path = fondo("no-existe");
        wait(200);
        verify(muestra(r, "cordillera"));
        compare(r.revealing, false);
        r.path = fondo("salar");
        tryVerify(() => muestra(r, "salar"), 3000);
    }

    function test_rutas_con_caracteres_especiales() {
        const r = createTemporaryObject(fabrica, test);
        ignoreWarning(new RegExp("Cannot open|Error"));
        r.path = "/tmp/Mis fotos/100% #1?.png";
        compare(String(r.source).indexOf("#"), -1);
        compare(String(r.source).indexOf("?"), -1);
        compare(decodeURIComponent(String(r.source).replace("file://", "")), r.path);
        wait(100);
    }
}
