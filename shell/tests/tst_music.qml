import QtQuick
import QtTest
import Quickshell.Services.Mpris
import "../core"
import "../panels"

// El panel de música: reproductor, onda, botones y `cava`.
TestCase {
    id: caso
    name: "Musica"
    when: windowShown
    width: 500
    height: 600
    visible: true

    Component {
        id: reproductor

        MprisPlayer {
            trackTitle: "Zamba de mi esperanza"
            trackArtist: "Alguien"
            length: 200
            position: 50
        }
    }

    Component {
        id: musica

        MusicPanel {
            width: 400
        }
    }

    readonly property bool sinIconos: Qt.createComponent("../bar/Icon.qml").status === Component.Error

    // Con Qt < 6.7 Icon.qml no carga y QML lo avisa una vez por cada botón con ícono del
    // panel (son 5). Es esperado; cualquier otro aviso hace fallar el test.
    function esperarIconos() {
        if (sinIconos)
            for (let i = 0; i < 5; i++)
                ignoreWarning(new RegExp("Icon\\.qml.*variableAxes"));
    }

    function init() {
        Mpris.players = { values: [] };
        Motion.still = false;
    }

    // Un panel con un reproductor que tiene `extra`.
    function conReproductor(extra) {
        const r = createTemporaryObject(reproductor, caso, extra || {});
        Mpris.players = { values: [r] };
        esperarIconos();
        const p = createTemporaryObject(musica, caso);
        waitForRendering(p);
        return { r: r, p: p };
    }

    function hijo(item, nombre) {
        if (item.objectName === nombre)
            return item;
        for (const lista of [item.children || [], item.resources || []]) {
            for (let i = 0; i < lista.length; i++) {
                const r = hijo(lista[i], nombre);
                if (r)
                    return r;
            }
        }
        return null;
    }

    function test_sin_reproductor_aparece_vacio() {
        esperarIconos();
        const p = createTemporaryObject(musica, caso);
        const vacio = hijo(p, "vacio");
        verify(vacio.visible);
        compare(vacio.text, "No hay nada sonando.");
        verify(!hijo(p, "onda").visible);
    }

    function test_cava_solo_si_se_ve_y_suena() {
        const { r, p } = conReproductor();
        const cava = hijo(p, "cava");
        p.cavaReady = true;
        verify(!cava.running);
        r.isPlaying = true;
        verify(cava.running);
        p.visible = false;
        verify(!cava.running);
        p.visible = true;
        verify(cava.running);
        Motion.still = true;
        verify(!cava.running);
        Motion.still = false;
        // Sin `cava` instalado no se lo llama.
        p.cavaReady = false;
        verify(!cava.running);
    }

    function test_el_avance_se_aplica_al_soltar() {
        const { r, p } = conReproductor();
        const onda = hijo(p, "onda");
        verify(onda.seekable);
        const y = onda.height / 2;
        mousePress(onda, .25 * onda.width, y);
        mouseMove(onda, .5 * onda.width, y, -1, Qt.LeftButton);
        mouseMove(onda, .75 * onda.width, y, -1, Qt.LeftButton);
        compare(r.position, 50);
        mouseRelease(onda, .75 * onda.width, y);
        fuzzyCompare(r.position, 150, 1);
    }

    function test_sin_posicion_no_se_puede_mover() {
        const { r, p } = conReproductor({ positionSupported: false });
        const onda = hijo(p, "onda");
        verify(!onda.seekable);
        mouseClick(onda, .75 * onda.width, onda.height / 2);
        compare(r.position, 50);
    }

    function test_botones_segun_lo_que_permite_el_reproductor() {
        const { r, p } = conReproductor({ shuffleSupported: true, loopSupported: true });
        const botones = ["anterior", "play", "siguiente", "aleatorio", "repetir"].map(n => hijo(p, n));
        for (const b of botones)
            verify(b.enabled, b.objectName);
        mouseClick(hijo(p, "siguiente"));
        mouseClick(hijo(p, "play"));
        mouseClick(hijo(p, "anterior"));
        compare(r.hechos, ["next", "toggle", "previous"]);

        r.canGoNext = false;
        r.canGoPrevious = false;
        r.canTogglePlaying = false;
        verify(!hijo(p, "siguiente").enabled);
        verify(!hijo(p, "anterior").enabled);
        verify(!hijo(p, "play").enabled);
        verify(hijo(p, "aleatorio").enabled);
        mouseClick(hijo(p, "siguiente"));
        mouseClick(hijo(p, "play"));
        compare(r.hechos, ["next", "toggle", "previous"]);

        r.canGoNext = true;
        r.canGoPrevious = true;
        r.canTogglePlaying = true;
        r.canControl = false;
        for (const b of botones)
            verify(!b.enabled, b.objectName);
        mouseClick(hijo(p, "aleatorio"));
        verify(!r.shuffle);
    }
}
