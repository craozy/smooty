import QtQuick
import "../core"
import "../core/core.js" as K
import "../wallpapers"
import "../wallpapers/espacios.js" as E
import "../wallpapers/wallpapers.js" as W

// Lo que se ve de fondo en un monitor (`screenName`): el de su espacio activo si hay un fondo
// por escritorio, si no el de siempre. Al pasar a otro espacio, el nuevo crece desde su botón
// en la barra; lo demás, desde donde se eligió (`Ctl.wallFrom`). Wallpaper lo dibuja con la
// máscara de `reveal`.
// Un fondo animado (video o GIF) entra con el círculo como su primer cuadro y, al terminar, se
// mueve encima, en bucle y sin sonido, salvo que lo pause "Pausar los fondos animados" o el
// movimiento reducido (ver `motivo`).
Item {
    id: root

    property string screenName: ""
    // Punto desde el que crece la próxima transición.
    property point origin: Qt.point(width / 2, 0)
    readonly property alias reveal: circulo
    readonly property int espacio: _estado[0]
    // Nombrarlo lo crea: es quien le guarda a cada espacio lo que cambia el fondo de ahora (la
    // rotación, por ejemplo), aunque no esté la isla de los espacios en la barra.
    readonly property bool _sinc: Wallpapers.porEspacio
    // El fondo animado que se ve ahora ('' si es una imagen), y si se mueve o por qué no.
    readonly property string vivo: _vivo
    readonly property string motivo: Wallpapers.motivo(screenName, _vivo !== "" ? _vivo : _destino)

    // El espacio activo y su fondo, juntos: así al pasar de espacio se sabe desde dónde crece
    // antes de cambiar la imagen. Hasta leer config.json no se sabe cuál es: así no arranca con otro.
    readonly property var _estado: {
        const ws = E.active(Core.outputFor(screenName));
        if (!Config.leido)
            return [ws, ""];
        return [ws, E.wallOf(Config.c, ws, K.wallpaperPath(Config.c, Core.fondosDir, Config.home), K.FONDOS, Core.fondosDir, Config.home)];
    }
    property int _espacio: 0
    // El fondo que va (la ruta de la configuración) y el animado que se está viendo.
    property string _destino: ""
    property string _vivo: ""

    function _poner() {
        const [ws, path] = _estado;
        if (ws !== _espacio) {
            _espacio = ws;
            if (path !== _destino)
                origin = Wallpapers.tagPoint(screenName, ws) || Qt.point(width / 2, Config.c.lugar === "abajo" ? height : 0);
        }
        _destino = path;
        // De uno animado, el círculo trae su primer cuadro.
        circulo.path = path !== "" ? Wallpapers.still(path) : "";
        _mirar();
    }

    // El animado pasa a verse (o se va) cuando el círculo terminó de traer su primer cuadro. Sin
    // primer cuadro (sin ffmpeg, o todavía no está), enseguida.
    function _mirar() {
        if (circulo.revealing)
            return;
        if (circulo.failed || circulo.path === "" || String(circulo.shown) === String(circulo.source))
            _vivo = W.animated(_destino) ? _destino : "";
    }

    on_EstadoChanged: _poner()
    Component.onCompleted: _poner()

    Connections {
        target: Ctl

        function onWallFrom(screen, x, y) {
            if (screen === root.screenName)
                root.origin = Qt.point(x, y);
        }
    }

    // Con los colores nuevos el núcleo ya sacó el primer cuadro de un fondo animado: si no se
    // había podido leer, ahora sí.
    Connections {
        target: Core

        function onSeedsChanged() {
            circulo.reload();
        }
    }

    // La lista de la carpeta trae las miniaturas que se hicieron después. Y un video que no se
    // pudo reproducir se prueba de nuevo (el archivo pudo cambiar).
    Connections {
        target: Core

        function onWallpapersChanged() {
            if (video.item && video.item.fallo)
                video.item.reintentar();
            if (W.animated(root._destino)) {
                root._poner();
                circulo.reload();
            }
        }
    }

    CircleReveal {
        id: circulo
        anchors.fill: parent
        origin: root.origin
        // Si el que va ya se está moviendo (llegó tarde su primer cuadro), sin círculo: quedaría
        // encima del video.
        still: Motion.still || root._vivo !== "" && root._vivo === root._destino
        onRevealingChanged: root._mirar()
        onShownChanged: root._mirar()
        onFailedChanged: root._mirar()
    }

    // El GIF, con AnimatedImage (no hace falta QtMultimedia). Sin guardar los cuadros en memoria
    // y, si este Qt deja elegir el tamaño, decodificado como mucho del tamaño de la pantalla.
    AnimatedImage {
        id: gif

        property bool _medido: false

        // Achica (sin deformarlo) lo que pase de cubrir la pantalla. En los Qt en los que
        // `sourceSize` es de solo lectura, queda como está.
        function _limitar() {
            _medido = true;
            const dpr = Screen.devicePixelRatio, iw = implicitWidth, ih = implicitHeight;
            const k = iw > 0 && ih > 0 ? Math.max(width * dpr / iw, height * dpr / ih) : 1;
            if (k >= 1)
                return;
            try {
                sourceSize = Qt.size(Math.ceil(iw * k), Math.ceil(ih * k));
            } catch (e) {}
        }

        objectName: "gif"
        anchors.fill: parent
        cache: false
        onSourceChanged: {
            _medido = false;
            // Donde se puede elegir el tamaño, el del GIF anterior no vale para este.
            try {
                sourceSize = undefined;
            } catch (e) {}
        }
        onStatusChanged: {
            if (status === Image.Ready && !_medido)
                _limitar();
        }
        visible: W.isGif(root._vivo)
        source: visible ? "file://" + root._vivo.split("/").map(encodeURIComponent).join("/") : ""
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        // Con movimiento reducido, en el primer cuadro; en pausa, donde quedó.
        playing: visible && root.motivo !== "calma"
        paused: root.motivo !== "play"
        onPlayingChanged: {
            if (!playing && frameCount > 0)
                currentFrame = 0;
        }
    }

    // El video, con QtMultimedia si está (Wallpapers.video).
    Loader {
        id: video
        objectName: "video"
        anchors.fill: parent
        active: root._vivo !== "" && !W.isGif(root._vivo) && Wallpapers.multimedia
        sourceComponent: Wallpapers.video
        onLoaded: {
            item.source = Qt.binding(() => root._vivo !== "" ? "file://" + root._vivo.split("/").map(encodeURIComponent).join("/") : "");
            item.mueve = Qt.binding(() => root.motivo === "play");
            item.primero = Qt.binding(() => root.motivo === "calma");
        }

        // Si no se puede reproducir, se dice (y queda quieto).
        Connections {
            target: video.item
            ignoreUnknownSignals: true

            function onFalloChanged() {
                Wallpapers.marcarFalla(root._vivo, video.item.fallo);
            }
        }
    }
}
