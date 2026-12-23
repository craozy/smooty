import QtQuick
import QtTest
import Quickshell.Io
import "../core"

// El estado que comparten las herramientas de la etapa 3: pedidos al núcleo, bloqueo y carpetas.
TestCase {
    name: "Herramientas"

    function pedidos() {
        return Stub.proceso.escrito.map(l => JSON.parse(l));
    }

    function initTestCase() {
        verify(Core);
        verify(Dirs);
        // Sin config.json: se toma lo de fábrica y ya se puede hablar con el núcleo.
        Stub.archivo.loadFailed(FileViewError.FileNotFound);
        verify(Config.leido);
    }

    function test_clip_and_rec_requests() {
        Stub.proceso.escrito = [];
        Core.clipCopy("7", false);
        compare(Stub.proceso.escrito[0], '{"cmd":"clip_copy","id":"7","pinned":false}\n');
        Core.clipDelete("8", true);
        Core.clipPin("9", false);
        Core.record(true, "DP-1", "/v/a.mp4");
        compare(pedidos().slice(1), [
            { cmd: "clip_delete", id: "8", pinned: true },
            { cmd: "clip_pin", id: "9", pinned: false },
            { cmd: "rec", on: true, output: "DP-1", path: "/v/a.mp4" }
        ]);
    }

    function test_clip_and_rec_events() {
        compare(Core.clip, null);
        compare(Core.rec.on, false);
        Stub.proceso.stdout.read('{"ev":"rec","on":true,"path":"/v/a.mp4","tool":"wf-recorder"}');
        verify(Core.rec.on);
        compare(Core.rec, { on: true, path: "/v/a.mp4", tool: "wf-recorder" });
        Stub.proceso.stdout.read('{"ev":"clip","available":false,"items":[]}');
        compare(Core.clip, { available: false, items: [] });
    }

    function test_shot_area_selects_and_cancel_stops() {
        Panels.toggle("ctl", "DP-1");
        Shot.area();
        compare(Panels.current, "");
        verify(Shot.selecting);
        Shot.cancel();
        verify(!Shot.selecting);
    }

    function test_z_lock_closes_everything() {
        Panels.toggle("ctl", "DP-1");
        Shot.selecting = true;
        Ctl.lock();
        verify(Ctl.locked);
        compare(Panels.current, "");
        verify(!Shot.selecting);
        // Bloqueado no se empieza a capturar.
        Shot.area();
        verify(!Shot.selecting);
        // Ni se abre un panel.
        Panels.toggle("ctl", "DP-1");
        compare(Panels.current, "");
        // Una segunda vez no cambia nada.
        Panels.shown = { name: "ctl", screen: "DP-1" };
        Ctl.lock();
        compare(Panels.current, "ctl");
        Panels.close();
    }

    function test_dirs_from_user_dirs() {
        compare(Dirs.pictures, "/home/prueba/Pictures");
        compare(Dirs.videos, "/home/prueba/Videos");
        compare(Dirs.shots, "/home/prueba/Pictures/Screenshots");
        compare(Dirs.recordings, "/home/prueba/Videos/Recordings");
        const archivo = Stub.archivos["/home/prueba/.config/user-dirs.dirs"];
        verify(archivo);
        verify(archivo.watchChanges);
        verify(!archivo.printErrors);
        archivo.disco = 'XDG_PICTURES_DIR="$HOME/Fotos"\n';
        archivo.loaded();
        compare(Dirs.shots, "/home/prueba/Fotos/Screenshots");
        compare(Dirs.recordings, "/home/prueba/Videos/Recordings");
        const d = new Date(2026, 11, 23, 14, 5, 9);
        compare(Dirs.shotFile(d), "/home/prueba/Fotos/Screenshots/Screenshot 2026-12-23 14-05-09.png");
        compare(Dirs.recFile(d), "/home/prueba/Videos/Recordings/Recording 2026-12-23 14-05-09.mp4");
        // Si el archivo desaparece, vuelven las carpetas de fábrica.
        archivo.loadFailed(FileViewError.FileNotFound);
        compare(Dirs.shots, "/home/prueba/Pictures/Screenshots");
    }
}
