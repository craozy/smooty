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
        // Un cambio antes de leer todavía no se guarda: pisaría el archivo.
        Config.set("rebote", 20);
        wait(400);
        compare(Stub.archivo.guardados, 0);
        Stub.archivo.disco = '{"fondo": 2}';
        Stub.archivo.loaded();
        verify(Config.leido);
        compare(alAvisar, 2);
        // Al leer se suma al archivo y recién ahí se guarda.
        compare(Config.c.rebote, 20);
        tryCompare(Stub.archivo, "guardados", 1);
        const guardado = JSON.parse(Stub.archivo.disco);
        compare(guardado.fondo, 2);
        compare(guardado.rebote, 20);
    }
}
