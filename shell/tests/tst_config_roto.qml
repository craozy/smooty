import QtQuick
import QtTest
import Quickshell.Io
import "../core"

// Aparte: config.json se rompe después de leerlo bien.
TestCase {
    name: "ConfigRoto"

    readonly property string ruta: "/home/prueba/.config/smooty/config.json"

    function test_1_un_archivo_roto_no_resetea_nada() {
        verify(!Config.leido);
        Stub.archivo.disco = '{"alto": 44}';
        Stub.archivo.loaded();
        compare(Config.c.alto, 44);
        Stub.archivo.disco = '{"alto": 50,';
        ignoreWarning(/^config\.json está roto/);
        Stub.archivo.fileChanged();
        compare(Config.c.alto, 44);
        // Sin cambios no se escribe nada: el archivo roto queda como está.
        wait(400);
        compare(Stub.escrituras, []);
    }

    function test_2_al_cambiar_algo_respalda_y_despues_guarda() {
        Config.set("rebote", 20);
        tryCompare(Stub.archivo, "guardados", 1);
        compare(Stub.escrituras, [ruta + ".roto", ruta]);
        compare(Stub.respaldo.disco, '{"alto": 50,');
        const guardado = JSON.parse(Stub.archivo.disco);
        compare(guardado.alto, 44);
        compare(guardado.rebote, 20);
        // Ya no está roto: el próximo cambio no vuelve a respaldar.
        Config.set("rebote", 30);
        tryCompare(Stub.archivo, "guardados", 2);
        compare(Stub.respaldo.guardados, 1);
    }

    function test_3_un_archivo_que_no_es_objeto_tambien_esta_roto() {
        Stub.archivo.disco = "null";
        ignoreWarning(/^config\.json está roto/);
        Stub.archivo.fileChanged();
        compare(Config.c.rebote, 30);
        compare(Config.c.alto, 44);
    }
}
