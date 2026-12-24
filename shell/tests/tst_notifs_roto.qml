import QtQuick
import QtTest
import Quickshell.Io
import "../core"

// Aparte: avisos.json se lee una sola vez por arranque. Si está roto, no se pisa.
TestCase {
    name: "AvisosRoto"

    readonly property string ruta: "/home/prueba/.config/smooty/avisos.json"

    function test_avisos_roto_no_se_guarda_encima() {
        verify(Notifs);
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        ignoreWarning(/avisos\.json/);
        Stub.archivos[ruta].disco = '[{"key":"1:1","title":"Viejo","time":1}';
        Stub.archivos[ruta].loaded();
        // Se arranca sin historial, pero el archivo queda como estaba.
        compare(Notifs.count, 0);
        Notifs.push({ id: 1, summary: "Nuevo" }, null);
        compare(Notifs.count, 1);
        wait(700);
        compare(Stub.archivos[ruta].guardados, 0);
        compare(Stub.archivos[ruta].disco, '[{"key":"1:1","title":"Viejo","time":1}');
    }
}
