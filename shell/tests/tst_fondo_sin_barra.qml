import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import "../core"
import "../core/core.js" as K
import "../background"

// Un fondo por escritorio sin la isla de los espacios en la barra: nada más nombra a Wallpapers
// (que guarda en el espacio lo que cambia el fondo de ahora), y aun así la rotación cambia el
// fondo que se ve. Va en su propio archivo: los singletons duran todo el archivo.
TestCase {
    id: caso
    name: "FondoSinBarra"
    when: windowShown
    width: 1000
    height: 700
    visible: true

    readonly property string cian: String(Qt.resolvedUrl("fixtures/cian.png")).replace("file://", "")
    readonly property string magenta: String(Qt.resolvedUrl("fixtures/magenta.png")).replace("file://", "")
    // Nombrarlo crea Core (y Config, con su archivo de mentira) antes de empezar.
    readonly property string dir: Core.fondosDir

    Component {
        id: fondo

        Fondo {
            width: 1000
            height: 600
        }
    }

    Component {
        id: rotacion

        Rotacion {}
    }

    function evento(ev) {
        Stub.proceso.stdout.read(JSON.stringify(ev));
    }

    function ws(active) {
        return [1, 2, 3].map(i => ({ id: "w" + i, index: i, name: String(i), active: i === active, occupied: false }));
    }

    function initTestCase() {
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
    }

    function test_rotation_changes_the_visible_wallpaper() {
        Quickshell.screens = [{ name: "DP-1", width: 1920, height: 1080 }];
        Config.setAll({ porEspacio: "si", fondosEspacio: { 1: "cordillera", 2: "salar" }, fondo: 0, fondoPropio: "", semilla: 0, espacios: 3, rotar: "si", rotado: Date.now(), orden: "orden", carpeta: "", calma: "no", fuente: "wallpaper" });
        Motion.still = true;
        evento({ ev: "compositor", name: "niri" });
        evento({ ev: "wallpapers", dir: "/home/prueba/Pictures/Wallpapers", files: [cian, magenta] });
        const f = createTemporaryObject(fondo, caso, { screenName: "DP-1" });
        verify(f);
        evento({ ev: "workspaces", outputs: [{ output: "DP-1", focused: true, workspaces: ws(1) }] });
        compare(f.reveal.path, caso.dir + "cordillera.jpg");
        const r = createTemporaryObject(rotacion, caso);
        verify(r);
        Ctl.nextWall();
        compare(K.wallpaperPath(Config.c, Core.fondosDir, Config.home), caso.dir + "salar.jpg");
        compare(Config.c.fondosEspacio, { 1: "salar", 2: "salar" });
        compare(f.reveal.path, caso.dir + "salar.jpg");
        Motion.still = false;
    }
}
