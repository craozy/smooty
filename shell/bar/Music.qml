import QtQuick
import Quickshell.Services.Mpris
import "../core"
import "bar.js" as B
import "../panels/music.js" as M

// El reproductor que suena (o el primero): ecualizador y título de la canción. Sin reproductor no se muestra.
Island {
    id: isla

    readonly property var player: M.pickPlayer(Mpris.players.values)
    readonly property bool playing: player !== null && player.isPlaying
    readonly property bool withSong: Config.c.cancion === "si"
    // Milisegundos de animación, la `t` de `lvl()`.
    property real t: 0

    shown: player !== null
    full: natural([eq.width, withSong ? cancion.width : null])
    parts: withSong ? { "#song": cancion.width + gap } : ({})

    Row {
        id: eq
        anchors.verticalCenter: parent.verticalCenter
        height: 1.1 * isla.em
        spacing: 2

        Repeater {
            model: 5

            Rectangle {
                required property int index

                width: 3
                height: eq.height
                radius: 2
                color: Theme.pri
                transform: Scale {
                    origin.y: eq.height / 2
                    yScale: B.lvl(index, 5, isla.t, isla.playing)
                }
            }
        }
    }

    Text {
        id: cancion
        anchors.verticalCenter: parent.verticalCenter
        width: Math.min(11 * isla.em, implicitWidth)
        visible: isla.withSong && !isla.hides("#song")
        text: isla.player ? isla.player.trackTitle : ""
        elide: Text.ElideRight
        color: Theme.on
        font: isla.font()
    }

    // Solo anima mientras suena y se ve.
    FrameAnimation {
        running: isla.playing && isla.visible && !Motion.still
        onTriggered: isla.t += frameTime * 1000
    }
}
