import QtQuick
import QtTest
import Quickshell.Io
import "../core"
import "../bar"

// La barra escondida por el modo juego (lo que Bar toma de Escondite): con un juego en pantalla
// completa se va por el borde, se vuelve transparente y deja pasar el mouse; al apagar el modo
// juego vuelve todo.
TestCase {
    id: caso
    name: "BarraEscondida"

    Item {
        id: fila
    }

    Escondite {
        id: esc
        screenName: "DP-1"
        alto: 40
        sep: 8
    }

    function evento(o) {
        Stub.proceso.stdout.read(JSON.stringify(o));
    }

    function initTestCase() {
        verify(Core);
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        verify(Config.leido);
        Stub.proceso.running = true;
        evento({ ev: "workspaces", outputs: [{ output: "DP-1", focused: true, workspaces: [{ id: "1", index: 1, name: "1", active: true, occupied: true }] }] });
        evento({ ev: "windows", list: [{ id: "1", app: "steam_app_1", title: "", workspace: "1", output: "DP-1", focused: true, fullscreen: true, used: 1 }] });
    }

    function cleanupTestCase() {
        ModoJuego.set(false);
    }

    function test_hides_and_comes_back() {
        Config.set("jBarra", "si");
        Motion.still = true;
        verify(!esc.oculta);
        compare(esc.opacidad, 1);
        compare(esc.corrida, 0);
        compare(esc.mascara(fila), fila);
        ModoJuego.set(true);
        Motion.still = true;
        verify(esc.oculta);
        tryCompare(esc, "opacidad", 0);
        tryCompare(esc, "corrida", -(40 + 3 * 8));
        compare(esc.mascara(fila), null);
        // Abajo, se va por el borde de abajo.
        esc.abajo = true;
        tryCompare(esc, "corrida", 40 + 3 * 8);
        esc.abajo = false;
        ModoJuego.set(false);
        Motion.still = true;
        verify(!esc.oculta);
        tryCompare(esc, "opacidad", 1);
        tryCompare(esc, "corrida", 0);
        compare(esc.mascara(fila), fila);
    }
}
