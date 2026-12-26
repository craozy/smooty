import QtQuick
import QtTest
import Quickshell.Io
import "../core"

// Una barra guardada de antes del asistente y de las actualizaciones: los dos módulos se suman una
// vez (las actualizaciones, antes del estado o de su isla compartida) y las marcas se guardan
// enseguida, así no vuelven si después se sacan.
TestCase {
    id: caso
    name: "ConfigMigra"

    function test_la_marca_se_guarda_al_migrar() {
        verify(!Config.leido);
        Stub.archivo.disco = '{"mods": {"izq": ["run"], "cen": ["clock"], "der": ["mus", "ctl", "set"]}, "grupos": [["ctl", "set"]]}';
        Stub.archivo.loaded();
        verify(Config.leido);
        compare(Config.c.mods.der, ["ia", "mus", "upd", "ctl", "set"]);
        compare(Config.c.grupos, [["ctl", "set"]]);
        tryCompare(Stub.archivo, "guardados", 1);
        const guardado = JSON.parse(Stub.archivo.disco);
        compare(guardado.iaMig, 1);
        compare(guardado.t3Mig, 1);
        compare(guardado.mods.der, ["ia", "mus", "upd", "ctl", "set"]);
        // Leído de nuevo, ya no hay nada que guardar.
        Stub.archivo.loaded();
        wait(400);
        compare(Stub.archivo.guardados, 1);
    }
}
