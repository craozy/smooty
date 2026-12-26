import QtQuick
import QtTest
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "../core"
import "../core/core.js" as K
import "../background"
import "../wallpapers"

// Fondos animados (videos cortos y GIF): se mueven en bucle, sin sonido; se pausan según
// "Pausar los fondos animados" y las ventanas del espacio; con movimiento reducido quedan en el
// primer cuadro; sin QtMultimedia, quietos con un aviso. Sus miniaturas llevan el ícono de
// reproducir, y entran en la rotación y en los fondos por escritorio.
TestCase {
    id: caso
    name: "FondosAnimados"
    when: windowShown
    width: 1000
    height: 2600
    visible: true

    readonly property string dir: "/home/prueba/Pictures/Wallpapers/"
    readonly property string video: dir + "mar #1.mp4"
    readonly property string sinMiniatura: dir + "lluvia.webm"
    readonly property string cian: String(Qt.resolvedUrl("fixtures/cian.png")).replace("file://", "")
    readonly property string gif: String(Qt.resolvedUrl("fixtures/animado.gif")).replace("file://", "")
    // Nombrarlo crea Core (y Config, con su archivo de mentira) antes de empezar.
    readonly property string incluidos: Core.fondosDir
    property Component original

    // Un reproductor de mentira, con lo mismo que WallpaperVideo.qml.
    Component {
        id: falso

        Item {
            property url source
            property bool mueve
            property bool primero
            property bool fallo
            property int reintentos: 0

            function reintentar() {
                reintentos++;
                fallo = false;
            }
        }
    }

    Component {
        id: fondo

        Fondo {
            width: 1000
            height: 600
        }
    }

    Component {
        id: seccion

        Loader {
            width: 800
        }
    }

    Component {
        id: rotacion

        Rotacion {}
    }

    Component {
        id: selector

        Selector {
            width: 920
        }
    }

    Component {
        id: foto

        Picture {
            width: 300
            height: 200
        }
    }

    function initTestCase() {
        Stub.archivo.disco = "{}";
        Stub.archivo.loaded();
        original = Wallpapers.video;
    }

    function init() {
        Quickshell.screens = [{ name: "DP-1", width: 1920, height: 1080 }, { name: "HDMI-A-1", width: 2560, height: 1440 }];
        Ctl.locked = false;
        Config.setAll({ fondo: 0, fondoPropio: "", semilla: 0, porEspacio: "no", fondosEspacio: {}, pausaAnimados: "completa", calma: "no", fuente: "wallpaper", rotar: "no", orden: "orden", carpeta: "", espacios: 5, lugar: "arriba" });
        Motion.still = false;
        evento({ ev: "compositor", name: "niri" });
        evento({ ev: "wallpapers", dir: dir, files: [video, sinMiniatura, cian], thumbs: { [video]: cian } });
        salidas(1, false);
        ToplevelManager.toplevels = { values: [] };
        Wallpapers.video = falso;
        Panels.close();
        Settings.screen = "DP-1";
        Settings.jump = "";
    }

    function cleanup() {
        Panels.close();
        Wallpapers.video = original;
        Ctl.locked = false;
        evento({ ev: "caps", os: "Linux", matugen: false, rnnoise: false, nvim: false, starship: false, zen: "", others: [], chooser: "", fonts: [], ffmpeg: true });
        Motion.still = false;
    }

    function evento(ev) {
        Stub.proceso.stdout.read(JSON.stringify(ev));
    }

    // El espacio activo de DP-1 y si tiene ventanas.
    function salidas(activo, ventanas) {
        const ws = [1, 2, 3, 4, 5].map(i => ({ id: "w" + i, index: i, name: String(i), active: i === activo, occupied: i === activo && ventanas }));
        evento({ ev: "workspaces", outputs: [{ output: "DP-1", focused: true, workspaces: ws }, { output: "HDMI-A-1", focused: false, workspaces: ws.map(w => Object.assign({}, w, { occupied: false })) }] });
    }

    function ventana(pantalla, extra) {
        return Object.assign({ fullscreen: true, minimized: false, screens: [{ name: pantalla }] }, extra || {});
    }

    function poner(path) {
        Config.setAll({ fondoPropio: path, semilla: 0 });
        Motion.still = false;
    }

    function hijo(padre, nombre) {
        const it = findChild(padre, nombre);
        verify(it, nombre);
        return it;
    }

    // Como queda en una propiedad `url`.
    function url(path) {
        return String(Qt.resolvedUrl("file://" + path.split("/").map(encodeURIComponent).join("/")));
    }

    function monitor(nombre) {
        const f = createTemporaryObject(fondo, caso, { screenName: nombre || "DP-1" });
        verify(f);
        return f;
    }

    function abrir(nombre) {
        const carga = createTemporaryObject(seccion, caso);
        carga.setSource(Qt.resolvedUrl("../settings/sections/" + (nombre || "Apariencia") + ".qml"));
        verify(carga.item);
        wait(30);
        return carga.item;
    }

    // El reproductor del fondo, ya cargado.
    function reproductor(f) {
        const l = hijo(f, "video");
        tryVerify(() => l.item !== null, 2000);
        return l.item;
    }

    function test_a_video_plays_in_a_loop_over_its_first_frame() {
        poner(video);
        const f = monitor();
        tryCompare(f, "vivo", video, 3000);
        // Abajo, el primer cuadro (la miniatura del núcleo); encima, el video moviéndose.
        compare(f.reveal.path, cian);
        const v = reproductor(f);
        compare(String(v.source), url(video));
        verify(v.mueve);
        verify(!v.primero);
        compare(f.motivo, "play");
        verify(!hijo(f, "gif").visible);
        // A una imagen: el video se va cuando terminó el círculo.
        poner(cian.replace("cian", "magenta"));
        tryCompare(f, "vivo", "", 3000);
        verify(!hijo(f, "video").active);
        compare(f.motivo, "fijo");
    }

    function test_pauses_with_a_fullscreen_window_of_that_monitor() {
        poner(video);
        const f = monitor();
        const v = reproductor(f);
        // Una ventana cualquiera no la pausa; una en pantalla completa en este monitor, sí.
        salidas(1, true);
        compare(f.motivo, "play");
        ToplevelManager.toplevels = { values: [ventana("DP-1")] };
        compare(f.motivo, "fs");
        verify(!v.mueve);
        verify(!v.primero);
        // En otro monitor, minimizada o en un espacio sin ventanas (oculta), no.
        ToplevelManager.toplevels = { values: [ventana("HDMI-A-1"), ventana("DP-1", { minimized: true }), ventana("DP-1", { fullscreen: false })] };
        compare(f.motivo, "play");
        verify(v.mueve);
        ToplevelManager.toplevels = { values: [ventana("DP-1")] };
        salidas(2, false);
        compare(f.motivo, "play");
        // El monitor de al lado sigue moviéndose.
        salidas(1, true);
        const otro = monitor("HDMI-A-1");
        compare(otro.motivo, "play");
    }

    function test_pause_with_any_window_or_never() {
        Config.set("pausaAnimados", "ventana");
        poner(video);
        const f = monitor();
        const v = reproductor(f);
        compare(f.motivo, "play");
        salidas(1, true);
        compare(f.motivo, "win");
        verify(!v.mueve);
        Config.set("pausaAnimados", "nunca");
        Motion.still = false;
        ToplevelManager.toplevels = { values: [ventana("DP-1")] };
        compare(f.motivo, "play");
        verify(v.mueve);
    }

    function test_a_video_that_cannot_play_says_so() {
        poner(video);
        const f = monitor();
        const v = reproductor(f);
        v.fallo = true;
        compare(f.motivo, "fallo");
        verify(!v.mueve);
        const s = abrir();
        compare(hijo(s, "estado-animado").text, "<b>No se mueve</b>: no se pudo reproducir el video.");
        v.fallo = false;
        compare(f.motivo, "play");
        verify(v.mueve);
    }

    function test_a_failed_video_is_tried_again_when_the_folder_changes() {
        poner(video);
        const f = monitor();
        const v = reproductor(f);
        v.fallo = true;
        compare(f.motivo, "fallo");
        // Se reemplazó el archivo (o falló por un rato): la carpeta cambia y se prueba de nuevo.
        evento({ ev: "wallpapers", dir: dir, files: [video, sinMiniatura, cian], thumbs: { [video]: cian } });
        compare(v.reintentos, 1);
        compare(Wallpapers.fallas, {});
        compare(f.motivo, "play");
        verify(v.mueve);
        // Si vuelve a fallar, se dice de nuevo.
        v.fallo = true;
        compare(f.motivo, "fallo");
    }

    function test_videos_pause_while_the_session_is_locked() {
        poner(video);
        const f = monitor();
        const v = reproductor(f);
        Ctl.locked = true;
        compare(f.motivo, "bloqueo");
        verify(!v.mueve);
        Ctl.locked = false;
        verify(v.mueve);
        poner(gif);
        tryCompare(f, "vivo", gif, 3000);
        Ctl.locked = true;
        verify(hijo(f, "gif").paused);
    }

    function test_a_late_first_frame_comes_in_without_the_circle() {
        const otra = cian.replace("cian", "magenta");
        poner(otra);
        const f = monitor();
        tryCompare(f.reveal, "shownReady", true, 3000);
        ignoreWarning(new RegExp("Cannot open: file:///home/prueba/\\.cache/smooty/thumbs/[0-9a-f]{16}\\.png"));
        poner(sinMiniatura);
        tryCompare(f, "vivo", sinMiniatura, 3000);
        tryVerify(() => f.reveal.failed, 3000);
        // Llega la miniatura con el video ya moviéndose: se pone abajo, sin el círculo encima.
        let creciendo = false;
        f.reveal.radiusChanged.connect(() => creciendo = creciendo || f.reveal.radius > 0 && f.reveal.radius < f.reveal.maxRadius);
        evento({ ev: "wallpapers", dir: dir, files: [video, sinMiniatura, cian], thumbs: { [video]: cian, [sinMiniatura]: otra.replace("magenta", "cuadrantes") } });
        tryVerify(() => String(f.reveal.shown) === url(otra.replace("magenta", "cuadrantes")), 3000);
        verify(!creciendo);
        compare(f.vivo, sinMiniatura);
    }

    function test_without_ffmpeg_nor_qtmultimedia_it_says_videos_cannot_be_shown() {
        Wallpapers.video = Qt.createComponent("fixtures/NoExiste.qml");
        evento({ ev: "caps", os: "Linux", matugen: false, rnnoise: false, nvim: false, starship: false, zen: "", others: [], chooser: "", fonts: [], ffmpeg: false });
        poner(video);
        const f = monitor();
        compare(f.motivo, "sinnada");
        const s = abrir();
        compare(hijo(s, "estado-animado").text, "<b>No se ve</b>: para mostrar videos hacen falta qt6-multimedia o ffmpeg.");
    }

    function test_reduced_motion_keeps_the_first_frame() {
        poner(video);
        const f = monitor();
        const v = reproductor(f);
        Motion.still = true;
        compare(f.motivo, "calma");
        verify(!v.mueve);
        verify(v.primero);
        Motion.still = false;
        verify(v.mueve);
        verify(!v.primero);
    }

    // El modo juego lo pausa donde está (aunque apaga las animaciones, no vuelve al primer
    // cuadro) y Apariencia dice por qué.
    function test_game_mode_pauses_it() {
        poner(video);
        const f = monitor();
        const v = reproductor(f);
        ModoJuego.set(true);
        Motion.still = true;
        compare(f.motivo, "juego");
        verify(!v.mueve);
        verify(!v.primero);
        const s = abrir();
        compare(hijo(s, "estado-animado").text, "<b>En pausa</b>: el Modo juego está encendido.");
        ModoJuego.set(false);
        Motion.still = false;
        verify(v.mueve);
    }

    function test_a_gif_moves_with_animated_image() {
        poner(gif);
        const f = monitor();
        tryCompare(f, "vivo", gif, 3000);
        // Sin miniatura del núcleo, se ve su primer cuadro.
        compare(f.reveal.path, gif);
        const g = hijo(f, "gif");
        verify(g.visible);
        compare(String(g.source), url(gif));
        verify(g.playing);
        verify(!g.paused);
        // Los cuadros no se guardan en memoria (un GIF grande pesaría mucho), y uno más grande
        // que la pantalla se achica donde Qt deja (en Qt 6.4 `sourceSize` es de solo lectura: no
        // pasa nada).
        verify(!g.cache);
        const chico = createTemporaryObject(fondo, caso, { screenName: "DP-1", width: 2, height: 2 });
        const g2 = hijo(chico, "gif");
        tryCompare(g2, "status", Image.Ready, 3000);
        verify(g2._medido);
        verify(g2.sourceSize.width <= 4);
        verify(!hijo(f, "video").active);
        salidas(1, true);
        ToplevelManager.toplevels = { values: [ventana("DP-1")] };
        verify(g.paused);
        Motion.still = true;
        verify(!g.playing);
        compare(g.currentFrame, 0);
    }

    function test_without_qtmultimedia_videos_stay_still() {
        Wallpapers.video = Qt.createComponent("fixtures/NoExiste.qml");
        verify(!Wallpapers.multimedia);
        poner(video);
        const f = monitor();
        tryCompare(f.reveal, "shownReady", true, 3000);
        compare(f.reveal.path, cian);
        verify(!hijo(f, "video").active);
        compare(f.motivo, "sinvideo");
        // Los GIF siguen moviéndose.
        poner(gif);
        tryCompare(f, "vivo", gif, 3000);
        compare(f.motivo, "play");
        // Ajustes lo avisa.
        poner(video);
        const s = abrir();
        const aviso = hijo(s, "sin-multimedia");
        verify(aviso.visible);
        compare(aviso.text, "Para que los videos se muevan hace falta qt6-multimedia; mientras, se ven quietos.");
        compare(hijo(s, "estado-animado").text, "<b>Quieto en el primer cuadro</b>: falta qt6-multimedia para reproducir videos.");
    }

    function test_a_video_without_a_first_frame_plays_straight_away() {
        // Sin ffmpeg no hay miniatura: con QtMultimedia el video se ve igual, sin el círculo.
        ignoreWarning(new RegExp("Cannot open: file:///home/prueba/\\.cache/smooty/thumbs/[0-9a-f]{16}\\.png"));
        poner(sinMiniatura);
        const f = monitor();
        tryCompare(f, "vivo", sinMiniatura, 3000);
        tryVerify(() => f.reveal.failed, 3000);
        compare(String(reproductor(f).source), url(sinMiniatura));
    }

    function test_the_group_in_apariencia() {
        const s = abrir();
        const grupo = hijo(s, "mc-anim");
        verify(grupo.visible);
        verify(!hijo(s, "sin-multimedia").visible);
        const estado = hijo(s, "estado-animado");
        compare(estado.text, "El fondo de ahora es una imagen fija.");
        compare(hijo(s, "nota-bateria").text, "Los fondos animados usan más batería.");
        compare(hijo(s, "nota-animados").text, "Mis fondos acepta videos cortos y GIF: los que tienen el ícono de reproducir se mueven. Con Movimiento reducido quedan en el primer cuadro.");
        // Las tres opciones; de fábrica, con pantalla completa.
        compare(hijo(grupo, "fila-pausa").label, "Pausar los fondos animados");
        const seg = hijo(grupo, "seg-pausa");
        compare(seg.options, [["completa", "Con ventanas en pantalla completa"], ["ventana", "Siempre que haya una ventana"], ["nunca", "Nunca"]]);
        compare(seg.current, "completa");
        mouseClick(hijo(grupo, "opcion-ventana"));
        compare(Config.c.pausaAnimados, "ventana");
        Motion.still = false;
        compare(seg.current, "ventana");
        // La línea de estado sigue al fondo y a las ventanas del espacio.
        poner(video);
        compare(estado.text, "<b>Se está moviendo.</b>");
        salidas(1, true);
        compare(estado.text, "<b>En pausa</b>: hay ventanas abiertas en este espacio.");
        mouseClick(hijo(grupo, "opcion-completa"));
        Motion.still = false;
        ToplevelManager.toplevels = { values: [ventana("DP-1")] };
        compare(estado.text, "<b>En pausa</b>: hay una ventana en pantalla completa.");
        Motion.still = true;
        compare(estado.text, "<b>Quieto en el primer cuadro</b>: Movimiento reducido está encendido.");
        // Con un fondo por escritorio habla del de este espacio.
        Config.setAll({ porEspacio: "si", fondosEspacio: { 1: "cordillera" } });
        Motion.still = false;
        compare(estado.text, "El fondo de este espacio es una imagen fija.");
    }

    function test_restablecer_goes_back_to_fullscreen() {
        Config.set("pausaAnimados", "nunca");
        Motion.still = false;
        mouseClick(hijo(abrir("Sistema"), "restablecer"));
        compare(Config.c.pausaAnimados, "completa");
    }

    function test_search_jumps_to_the_group() {
        const s = abrir();
        mouseClick(hijo(s, "pestana-web"));
        compare(s.pestana, "web");
        Settings.jump = "mc-anim";
        compare(s.pestana, "mis");
        Settings.jump = "";
    }

    function test_thumbnails_have_the_play_badge() {
        const s = abrir();
        const n = K.FONDOS.length;
        // El video, con su primer cuadro; el que no tiene, con un ícono; la imagen, sin insignia.
        const conMiniatura = hijo(s, "miniatura-" + n);
        verify(hijo(conMiniatura, "play").visible);
        compare(String(hijo(conMiniatura, "imagen").source), url(cian));
        const sin = hijo(s, "miniatura-" + (n + 1));
        verify(hijo(sin, "play").visible);
        compare(String(hijo(sin, "imagen").source), "");
        verify(hijo(sin, "sin-miniatura").visible);
        const imagen = hijo(s, "miniatura-" + (n + 2));
        verify(!hijo(imagen, "play").visible);
        verify(!hijo(imagen, "sin-miniatura").visible);
        verify(!hijo(hijo(s, "miniatura-0"), "play").visible);
        // Tocarlo lo pone.
        mouseClick(conMiniatura);
        compare(Config.c.fondoPropio, video);
        // En el selector también.
        const p = createTemporaryObject(foto, caso, { path: video });
        verify(hijo(p, "play").visible);
        compare(String(hijo(p, "imagen").source), url(cian));
        const q = createTemporaryObject(foto, caso, { path: cian });
        verify(!hijo(q, "play").visible);
    }

    function test_a_video_without_a_first_frame_can_be_picked_in_the_selector() {
        Panels.toggle("fondos", "DP-1");
        const s = createTemporaryObject(selector, caso);
        verify(s);
        s.panel = { close: () => Panels.close() };
        s.choose(sinMiniatura);
        // Sin ffmpeg el núcleo no le saca colores: no está rota, va con los del tema.
        evento({ ev: "image_seeds", path: sinMiniatura, seeds: [] });
        verify(!s.broken);
        s.use();
        compare(Config.c.fondoPropio, sinMiniatura);
    }

    function test_wallpapers_made_by_the_ai_say_so() {
        const ia = String(Qt.resolvedUrl("fixtures/ia-20261225-101500-1.png")).replace("file://", "");
        evento({ ev: "wallpapers", dir: dir, files: [ia, video, cian], thumbs: { [video]: cian } });
        const s = abrir();
        const n = K.FONDOS.length;
        compare(hijo(s, "miniatura-" + n).Accessible.name, "Ia 20261225 101500 1, creado con IA");
        compare(hijo(s, "miniatura-" + (n + 1)).Accessible.name, "Mar #1, animado");
        compare(hijo(s, "miniatura-" + (n + 2)).Accessible.name, "Cian");
        const p = createTemporaryObject(foto, caso, { path: ia });
        compare(p.Accessible.name, "Ia 20261225 101500 1, creado con IA");
        // En el selector, de dónde salió.
        Panels.toggle("fondos", "DP-1");
        const sel = createTemporaryObject(selector, caso);
        sel.panel = { close: () => Panels.close() };
        sel.choose(ia);
        compare(hijo(sel, "procedencia").text, "Creado con IA");
    }

    function test_previews_show_the_first_frame() {
        poner(video);
        compare(Wallpapers.still(video), cian);
        compare(Wallpapers.still(cian), cian);
        compare(Wallpapers.still(gif), gif);
        // Sin la lista del núcleo, donde la deja: `~/.cache/smooty/thumbs/`.
        verify(/^\/home\/prueba\/\.cache\/smooty\/thumbs\/[0-9a-f]{16}\.png$/.test(Wallpapers.still("/otra/ola.mkv")));
        const m = abrir("Modulos");
        compare(String(m.tapiz), url(cian));
    }

    function test_rotation_includes_them() {
        Config.setAll({ rotar: "si", rotado: Date.now(), fondo: 3 });
        Motion.still = true;
        const f = monitor();
        const r = createTemporaryObject(rotacion, caso);
        verify(r);
        // En orden, después de los incluidos va el primero de la carpeta: el video.
        Ctl.nextWall();
        compare(K.wallpaperPath(Config.c, Core.fondosDir, Config.home), video);
        tryCompare(f, "vivo", video, 3000);
    }

    function test_each_workspace_can_have_one() {
        Config.setAll({ porEspacio: "si", fondosEspacio: { 1: "cordillera", 2: video } });
        Motion.still = true;
        const f = monitor();
        compare(f.vivo, "");
        salidas(2, false);
        tryCompare(f, "vivo", video, 3000);
        // De sus colores se ocupa el núcleo: el pedido lleva el video.
        compare(K.wallpaperPath(Config.c, Core.fondosDir, Config.home), video);
        salidas(1, false);
        tryCompare(f, "vivo", "", 3000);
        compare(f.reveal.path, incluidos + "cordillera.jpg");
    }
}
