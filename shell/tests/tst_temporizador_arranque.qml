import QtQuick
import QtTest
import Quickshell.Io
import "../core"

// Aparte: la shell se cerró (o se cayó) en medio de una concentración con «No molestar durante la
// concentración». Lo que había antes quedó anotado en `pdndAntes`: al volver a arrancar, No
// molestar vuelve a como estaba y la marca se borra.
TestCase {
    name: "TemporizadorArranque"

    function test_no_molestar_vuelve_al_arrancar() {
        // Como en shell.qml: el temporizador existe antes de leer config.json.
        compare(Temporizador.active, "");
        verify(!Config.leido);
        Stub.archivo.disco = '{"iaMig": 1, "t3Mig": 1, "dnd": 1, "pdndAntes": 0}';
        Stub.archivo.loaded();
        tryVerify(() => Config.c.dnd === 0 && Config.c.pdndAntes === -1);
        // Se guarda enseguida.
        tryVerify(() => JSON.parse(Stub.archivo.disco).pdndAntes === -1);
        compare(JSON.parse(Stub.archivo.disco).dnd, 0);
    }
}
