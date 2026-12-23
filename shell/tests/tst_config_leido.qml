import QtQuick
import QtTest
import Quickshell.Io
import "../core"

// Aparte: `leido` cambia una sola vez por arranque.
TestCase {
    name: "ConfigLeido"

    // Lo que había en `Config.c` en el momento de avisar.
    property var alAvisar: null

    Connections {
        target: Config
        function onLeidoChanged() {
            alAvisar = Config.c.fondo;
        }
    }

    function test_leido_recien_con_el_archivo_aplicado() {
        verify(!Config.leido);
        Stub.archivo.disco = '{"fondo": 2}';
        Stub.archivo.loaded();
        verify(Config.leido);
        compare(alAvisar, 2);
    }
}
