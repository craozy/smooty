import QtQuick
import "."

// Un reproductor de mentira, con lo que usa la shell. Anota en `hechos` lo que le piden.
QtObject {
    property string trackTitle
    property string trackArtist
    property string trackArtUrl
    property bool isPlaying
    property bool canControl: true
    property bool canGoNext: true
    property bool canGoPrevious: true
    property bool canTogglePlaying: true
    property bool canSeek: true
    property bool positionSupported: true
    property bool lengthSupported: true
    property real length
    property real position
    property bool shuffleSupported
    property bool shuffle
    property bool loopSupported
    property int loopState: MprisLoopState.None
    property var hechos: []

    function next() { hechos = hechos.concat(["next"]); }
    function previous() { hechos = hechos.concat(["previous"]); }
    function togglePlaying() { hechos = hechos.concat(["toggle"]); }
}
