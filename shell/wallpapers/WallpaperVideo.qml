import QtQuick
import QtMultimedia

// Un fondo de video: en bucle, sin sonido, recortado para llenar. Es lo único que usa
// QtMultimedia; Wallpapers.video lo carga al arrancar, de a poco, y sin qt6-multimedia da error:
// la shell anda igual y los videos se ven quietos.
// Sin salida de audio: así no se decodifica el sonido ni se abre una salida en PipeWire (no
// aparece en Sonido ni deja de suspender la salida).
Item {
    id: root

    property url source
    // Se mueve; si no, queda en pausa en el cuadro en el que está.
    property bool mueve: false
    // Quieto en el primer cuadro (movimiento reducido).
    property bool primero: false
    // No se pudo reproducir (archivo dañado, sin códec…). Se lleva a mano: Qt no avisa cuando el
    // error vuelve a NoError.
    property bool fallo: false

    // Lo vuelve a abrir (después de un error).
    function reintentar() {
        fallo = false;
        player.stop();
        player.source = "";
        player.source = Qt.binding(() => root.source);
        _aplicar();
    }

    function _aplicar() {
        if (mueve && !primero) {
            player.play();
            return;
        }
        player.pause();
        if (primero)
            player.setPosition(0);
    }

    onMueveChanged: _aplicar()
    onPrimeroChanged: _aplicar()
    onSourceChanged: {
        fallo = false;
        _aplicar();
    }
    Component.onCompleted: _aplicar()

    MediaPlayer {
        id: player
        objectName: "reproductor"
        source: root.source
        loops: MediaPlayer.Infinite
        videoOutput: salida
        onErrorOccurred: root.fallo = true
        // Algunos Qt no dan la vuelta solos: si llegó al final sin error, empieza de nuevo.
        onMediaStatusChanged: {
            if (mediaStatus === MediaPlayer.EndOfMedia && error === MediaPlayer.NoError && root.mueve && !root.primero)
                play();
        }
    }

    VideoOutput {
        id: salida
        anchors.fill: parent
        fillMode: VideoOutput.PreserveAspectCrop
    }
}
