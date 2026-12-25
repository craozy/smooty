import QtQuick
import QtTest
import Quickshell.Io
import "../core"

// Una barra guardada de antes del asistente: el módulo ✦ se suma una vez y la marca se guarda
// enseguida, así no vuelve si después se saca.
TestCase {
    id: caso
    name: "ConfigMigra"

    function test_la_marca_se_guarda_al_migrar() {
        verify(!Config.leido);
        Stub.archivo.disco = '{"mods": {"izq": ["run"], "cen": ["clock"], "der": ["set"]}}';
        Stub.archivo.loaded();
        verify(Config.leido);
        compare(Config.c.mods.der, ["ia", "set"]);
        tryCompare(Stub.archivo, "guardados", 1);
        const guardado = JSON.parse(Stub.archivo.disco);
        compare(guardado.iaMig, 1);
        compare(guardado.mods.der, ["ia", "set"]);
        // Leído de nuevo, ya no hay nada que guardar.
        Stub.archivo.loaded();
        wait(400);
        compare(Stub.archivo.guardados, 1);
    }
}
