pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io
import "dirs.js" as D

// Dónde van las capturas y las grabaciones: Screenshots y Recordings, dentro de las carpetas
// de imágenes y de videos de ~/.config/user-dirs.dirs (o ~/Pictures y ~/Videos).
Singleton {
    id: root

    readonly property string pictures: D.userDir(_texto, "PICTURES", Config.home) || Config.home + "/" + D.FALLBACK.PICTURES
    readonly property string videos: D.userDir(_texto, "VIDEOS", Config.home) || Config.home + "/" + D.FALLBACK.VIDEOS
    readonly property string shots: pictures + "/Screenshots"
    readonly property string recordings: videos + "/Recordings"

    property string _texto: ""

    function shotFile(d) {
        return D.file(shots, "Screenshot", d, "png");
    }

    function recFile(d) {
        return D.file(recordings, "Recording", d, "mp4");
    }

    FileView {
        path: Config.home + "/.config/user-dirs.dirs"
        watchChanges: true
        // Que no esté es normal: se usan las carpetas de fábrica.
        printErrors: false
        onFileChanged: reload()
        onLoaded: root._texto = text()
        onLoadFailed: root._texto = ""
    }
}
