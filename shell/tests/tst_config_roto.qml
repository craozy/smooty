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
        // Ya migrado (con el asistente y las actualizaciones en la barra): leerlo no lo vuelve a
        // guardar.
        Stub.archivo.disco = '{"alto": 44, "iaMig": 1, "t3Mig": 1}';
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

    function test_4_si_el_respaldo_ya_tiene_ese_texto_guarda_igual() {
        // FileView.setText no escribe ni avisa `saved` si el texto es el que ya tiene.
        Stub.respaldo.disco = "null";
        // Como la lectura del respaldo al arrancar.
        Stub.respaldo.reload();
        Config.set("rebote", 40);
        tryCompare(Stub.archivo, "guardados", 3);
        compare(Stub.respaldo.guardados, 1);
        compare(JSON.parse(Stub.archivo.disco).rebote, 40);
        // Ya no está roto: el próximo cambio guarda directo.
        Config.set("rebote", 50);
        tryCompare(Stub.archivo, "guardados", 4);
        compare(Stub.respaldo.guardados, 1);
    }

    function test_5_el_respaldo_no_avisa_si_falta() {
        compare(Stub.respaldo.printErrors, false);
        compare(Stub.archivos[ruta], Stub.archivo);
        compare(Stub.archivos[ruta + ".roto"], Stub.respaldo);
    }

    function test_6_si_el_respaldo_falla_no_pisa_config_json_y_despues_se_recupera() {
        Stub.archivo.disco = '{"alto": 52,';
        ignoreWarning(/^config\.json está roto/);
        Stub.archivo.fileChanged();
        const guardados = Stub.archivo.guardados;
        // No hay .roto y no se puede escribir.
        Stub.respaldo.existe = false;
        Stub.respaldo.falla = true;
        ignoreWarning(/^No se pudo respaldar config\.json/);
        Config.set("rebote", 60);
        wait(400);
        compare(Stub.archivo.disco, '{"alto": 52,');
        // El intento fallido no cuenta como respaldo: el siguiente cambio vuelve a intentar y tampoco guarda.
        ignoreWarning(/^No se pudo respaldar config\.json/);
        Config.set("rebote", 70);
        wait(400);
        compare(Stub.archivo.disco, '{"alto": 52,');
        compare(Stub.archivo.guardados, guardados);
        // Cuando se puede respaldar, se respalda y recién ahí se guarda.
        Stub.respaldo.falla = false;
        Config.set("rebote", 80);
        tryCompare(Stub.archivo, "guardados", guardados + 1);
        compare(Stub.respaldo.disco, '{"alto": 52,');
        compare(JSON.parse(Stub.archivo.disco).rebote, 80);
    }

    function test_7_si_el_respaldo_no_llega_al_disco_no_guarda() {
        Stub.archivo.disco = '{"alto": 53,';
        ignoreWarning(/^config\.json está roto/);
        Stub.archivo.fileChanged();
        const guardados = Stub.archivo.guardados;
        // FileView avisa `saved` aunque falle el commit: se comprueba leyendo.
        Stub.respaldo.pierde = true;
        ignoreWarning(/^El respaldo de config\.json no quedó en el disco/);
        Config.set("rebote", 90);
        wait(400);
        compare(Stub.archivo.disco, '{"alto": 53,');
        compare(Stub.archivo.guardados, guardados);
        Stub.respaldo.pierde = false;
        Config.set("rebote", 85);
        tryCompare(Stub.archivo, "guardados", guardados + 1);
        compare(Stub.respaldo.disco, '{"alto": 53,');
        compare(JSON.parse(Stub.archivo.disco).rebote, 85);
    }
}
