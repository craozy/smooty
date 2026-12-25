import QtQuick
import QtMultimedia

// Un fondo de video: en bucle, sin sonido, recortado para llenar. Es lo único que usa
// QtMultimedia, y se carga recién cuando hace falta (ver Wallpapers.video): sin qt6-multimedia la
// shell anda igual y los videos se ven quietos.
Item {
    id: root

    property url source
    // Se mueve; si no, queda en pausa en el cuadro en el que está.
    property bool mueve: false
    // Quieto en el primer cuadro (movimiento reducido).
    property bool primero: false

    function _aplicar() {
        if (mueve && !primero) {
            video.play();
            return;
        }
        video.pause();
        if (primero)
            video.seek(0);
    }

    onMueveChanged: _aplicar()
    onPrimeroChanged: _aplicar()
    onSourceChanged: _aplicar()
    Component.onCompleted: _aplicar()

    Video {
        id: video
        objectName: "reproductor"
        anchors.fill: parent
        source: root.source
        muted: true
        loops: MediaPlayer.Infinite
        fillMode: VideoOutput.PreserveAspectCrop
        // Algunos Qt no dan la vuelta solos: si se paró al final, empieza de nuevo.
        onPlaybackStateChanged: {
            if (playbackState === MediaPlayer.StoppedState && root.mueve && !root.primero)
                play();
        }
    }
}
