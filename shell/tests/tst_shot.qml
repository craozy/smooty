import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../overlays"

// La captura: la selección con el mouse y lo que Shot corre y avisa.
Item {
    width: 800
    height: 600

    ShotArea {
        id: area
        anchors.fill: parent
    }

    SignalSpy {
        id: elegido
        target: area
        signalName: "chosen"
    }

    SignalSpy {
        id: cancelado
        target: area
        signalName: "cancelled"
    }

    SignalSpy {
        id: destello
        target: Shot
        signalName: "flashed"
    }

    TestCase {
        name: "Captura"
        when: windowShown

        function proceso() {
            return Stub.procesos.find(p => p.objectName === "captura");
        }

        function termina(codigo) {
            proceso().running = false;
            proceso().exited(codigo, 0);
        }

        function initTestCase() {
            verify(Shot);
            Stub.archivo.loadFailed(FileViewError.FileNotFound);
            verify(Config.leido);
            Quickshell.screens = [{ name: "DP-1", x: 1920, y: 0, width: 2560, height: 1440 }];
        }

        function init() {
            area.active = false;
            area.active = true;
            elegido.clear();
            cancelado.clear();
            destello.clear();
            Panels.close();
            Ctl.locked = false;
            Shot.cancel();
            Shot.busy = false;
            if (proceso()) {
                proceso().running = false;
                proceso().stderr.text = "";
            }
            Notifs.list = [];
        }

        function test_drag_chooses() {
            const ayuda = findChild(area, "ayuda");
            const medida = findChild(area, "medida");
            verify(ayuda.visible);
            mousePress(area, 100, 100);
            mouseMove(area, 400, 300);
            verify(!ayuda.visible);
            verify(medida.visible);
            compare(medida.text, "300 × 200");
            mouseRelease(area, 400, 300);
            compare(elegido.count, 1);
            compare(Array.from(elegido.signalArguments[0]), [100, 100, 300, 200]);
        }

        function test_drag_stays_inside_the_screen() {
            mousePress(area, 700, 500);
            mouseMove(area, 900, 700);
            mouseRelease(area, 900, 700);
            compare(Array.from(elegido.signalArguments[0]), [700, 500, 100, 100]);
        }

        // Afuera se oscurece hasta la esquina más lejana, y adentro no.
        function test_dim_reaches_far_corner() {
            mousePress(area, 795, 595);
            mouseMove(area, 780, 580);
            const img = grabImage(area);
            // La ventana del test es blanca: lo oscurecido queda gris.
            verify(img.red(1, 1) < 200);
            compare(img.red(788, 588), 255);
            mouseRelease(area, 780, 580);
        }

        function test_small_drag_does_not_choose() {
            mousePress(area, 100, 100);
            mouseMove(area, 105, 105);
            mouseRelease(area, 105, 105);
            compare(elegido.count, 0);
            verify(findChild(area, "ayuda").visible);
            verify(area.active);
        }

        function test_escape_cancels() {
            keyClick(Qt.Key_Escape);
            compare(cancelado.count, 1);
        }

        function test_inactive_shows_nothing() {
            area.active = false;
            verify(!area.visible);
        }

        function test_capture_runs_after_delay() {
            Shot.area();
            Shot.capture("DP-1", 100, 50, 300, 200);
            verify(!Shot.selecting);
            verify(Shot.busy);
            wait(60);
            verify(!proceso().running);
            tryVerify(() => proceso().running, 1000);
            compare(proceso().command[6], "-g");
            compare(proceso().command[7], "2020,50 300x200");
            verify(proceso().command[5].startsWith("/home/prueba/Pictures/Screenshots/Screenshot "));
            termina(0);
        }

        function test_small_or_busy_capture_is_ignored() {
            Shot.capture("DP-1", 0, 0, 7, 100);
            verify(!Shot.busy);
            Shot.busy = true;
            Shot.area();
            verify(!Shot.selecting);
        }

        function test_screen_waits_for_the_panel() {
            Panels.toggle("ctl", "DP-1");
            Shot.screen();
            compare(Panels.current, "");
            wait(300);
            verify(!proceso().running);
            tryVerify(() => proceso().running, 1000);
            compare(proceso().command[6], "-o");
            compare(proceso().command[7], "DP-1");
            termina(0);
            compare(Notifs.list[0].body, "2560 × 1440, también en Pictures/Screenshots");
            compare(Notifs.list[0].symbol, "screenshot_monitor");
        }

        function test_success_notice_and_flash() {
            Shot.capture("DP-1", 100, 50, 300, 200);
            tryVerify(() => proceso().running, 1000);
            termina(0);
            compare(destello.count, 1);
            compare(destello.signalArguments[0][0], "DP-1");
            compare(Notifs.list[0].title, "Captura copiada");
            compare(Notifs.list[0].body, "300 × 200, también en Pictures/Screenshots");
            compare(Notifs.list[0].symbol, "screenshot_region");
            // Como los demás avisos propios.
            compare(Notifs.list[0].app, "Smooty");
            verify(Notifs.list[0].key.startsWith("smooty:"), Notifs.list[0].key);
            // Ocupada hasta que termina el destello.
            verify(Shot.busy);
            wait(150);
            verify(Shot.busy);
            tryVerify(() => !Shot.busy, 1000);
        }

        function test_no_flash_frees_at_once() {
            Motion.still = true;
            Shot.capture("DP-1", 100, 50, 300, 200);
            tryVerify(() => proceso().running, 1000);
            termina(0);
            verify(!Shot.busy);
            Motion.still = false;
        }

        // grim guardó el archivo pero wl-copy falló.
        function test_saved_but_not_copied() {
            Shot.capture("DP-1", 100, 50, 300, 200);
            tryVerify(() => proceso().running, 1000);
            const archivo = proceso().command[5];
            termina(3);
            compare(Notifs.list[0].title, "Captura guardada");
            compare(Notifs.list[0].body, archivo.slice("/home/prueba/".length));
            compare(Notifs.list[0].symbol, "screenshot_region");
            compare(destello.count, 1);
            tryVerify(() => !Shot.busy, 1000);
        }

        function test_failure_notice() {
            Shot.capture("DP-1", 100, 50, 300, 200);
            tryVerify(() => proceso().running, 1000);
            proceso().stderr.text = "grim: no output\n";
            termina(1);
            compare(Notifs.list[0].title, "No se pudo hacer la captura");
            compare(Notifs.list[0].body, "grim: no output");
            compare(Notifs.list[0].symbol, "broken_image");
            compare(destello.count, 0);
            verify(!Shot.busy);
        }

        function test_locked_ignores() {
            Ctl.locked = true;
            Shot.area();
            verify(!Shot.selecting);
            Shot.screen();
            verify(!Shot.busy);
        }

        function test_lock_during_delay_does_not_capture() {
            Shot.capture("DP-1", 100, 50, 300, 200);
            Ctl.lock();
            wait(300);
            verify(!proceso().running);
            verify(!Shot.busy);
        }
    }
}
