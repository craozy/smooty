import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Mpris
import "../core"
import "../widgets"
import "music.js" as M

// El panel de música, como `music()` del prototipo.
Item {
    id: root

    readonly property var th: Theme.of(root)

    // Lo asigna PanelItem.
    property var panel: null

    readonly property real em: Config.em
    readonly property var player: M.pickPlayer(Mpris.players.values)
    readonly property bool playing: player !== null && player.isPlaying
    readonly property real length: player !== null && player.lengthSupported ? player.length : 0
    readonly property bool seekable: player !== null && player.canSeek && player.positionSupported && length > 0
    // Mpris dice qué se puede pedir: lo que no, queda deshabilitado.
    readonly property bool canControl: player !== null && player.canControl
    readonly property real pos: length > 0 ? Math.max(0, Math.min(1, player.position / length)) : 0
    readonly property string loop: player === null ? "None"
        : player.loopState === MprisLoopState.Track ? "Track"
        : player.loopState === MprisLoopState.Playlist ? "Playlist" : "None"

    // Milisegundos de animación, la `t` de `beat()`.
    property real t: 0
    // Los niveles de `cava`; null si no está o no manda nada.
    property var cavaLevels: null
    // `cava` está instalado y su configuración ya está escrita.
    property bool cavaReady: false
    // Es estado de ejecución: va en $XDG_RUNTIME_DIR/smooty. Sin esa carpeta no se usa `cava`.
    readonly property string cavaPath: {
        const run = Quickshell.env("XDG_RUNTIME_DIR");
        return run ? run + "/smooty/cava.conf" : "";
    }
    readonly property bool wantCava: cavaReady && visible && playing && !Motion.still

    implicitHeight: player !== null ? cuerpo.implicitHeight : vacio.implicitHeight

    onWantCavaChanged: {
        if (!wantCava)
            cavaLevels = null;
    }

    // Si `cava` está, deja escrita su configuración; si no, quedan los niveles de `lvl()`.
    Process {
        command: ["sh", "-c", "command -v cava >/dev/null && mkdir -p \"${2%/*}\" && printf %s \"$1\" > \"$2\"", "sh", M.cavaConfig(32), root.cavaPath]
        running: root.cavaPath !== ""
        onExited: code => root.cavaReady = code === 0
    }

    Process {
        objectName: "cava"
        command: ["cava", "-p", root.cavaPath]
        running: root.wantCava
        stdout: SplitParser {
            onRead: data => {
                if (root.wantCava)
                    root.cavaLevels = M.parseCava(data, 32);
            }
        }
        // Si se corta, se vuelve a `lvl()`.
        onExited: root.cavaLevels = null
    }

    // Mpris no avisa el avance: hay que pedirlo.
    Timer {
        interval: 1000
        repeat: true
        running: root.visible && root.playing
        onTriggered: root.player.positionChanged()
    }

    Spring {
        id: amp
        target: root.playing ? 1 : 0
    }

    // Solo anima mientras se ve y suena (o la onda se está aplanando).
    FrameAnimation {
        running: root.visible && (root.playing || amp.moving) && !Motion.still
        onTriggered: root.t += frameTime * 1000
    }

    Empty {
        id: vacio
        objectName: "vacio"
        visible: root.player === null
        width: parent.width
        text: I18n.t("No hay nada sonando.")
    }

    Column {
        id: cuerpo

        visible: root.player !== null
        width: parent.width
        spacing: .9 * root.em

        Row {
            width: parent.width
            spacing: root.em

            Cover {
                id: tapa
                width: 7.5 * root.em
                url: Config.c.tapas === 1 && root.player !== null ? root.player.trackArtUrl : ""
                seed: root.player !== null ? root.player.trackTitle : ""
            }

            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - tapa.width - parent.spacing
                spacing: .3 * root.em

                Label {
                    width: parent.width
                    text: root.player !== null ? root.player.trackTitle : ""
                    size: 1.4
                    weight: 700
                    lineHeightMode: Text.FixedHeight
                    lineHeight: Math.round(1.15 * 1.4 * root.em)
                    wrapMode: Text.Wrap
                    maximumLineCount: 3
                    elide: Text.ElideRight
                }

                Label {
                    width: parent.width
                    text: root.player !== null ? root.player.trackArtist : ""
                    dim: true
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                }
            }
        }

        Viz {
            width: parent.width
            values: M.vizLevels(root.cavaLevels, root.t, root.playing, 32)
        }

        Column {
            width: parent.width

            Wave {
                id: onda
                objectName: "onda"
                width: parent.width
                pos: root.pos
                amp: amp.value
                t: root.t
                seekable: root.seekable
                onReleased: p => {
                    if (root.seekable)
                        root.player.position = p * root.length;
                }
            }

            Item {
                width: parent.width
                height: ahora.implicitHeight

                Label {
                    id: ahora
                    text: M.mmss(onda.dragging ? onda.shown * root.length : root.player !== null ? root.player.position : 0)
                    size: .86
                    dim: true
                    tabular: true
                }

                Label {
                    anchors.right: parent.right
                    visible: root.length > 0
                    text: M.mmss(root.length)
                    size: .86
                    dim: true
                    tabular: true
                }
            }
        }

        // `.ctl`: columnas 2.9 | 3.6 | 1fr | 3.6 | 2.9 con .35 de separación.
        Item {
            id: ctl

            readonly property real hueco: .35 * root.em
            readonly property real chico: 2.9 * root.em
            readonly property real grande: 3.6 * root.em
            readonly property real medio: width - 2 * (chico + grande) - 4 * hueco

            width: parent.width
            height: grande

            Btn {
                objectName: "aleatorio"
                anchors.verticalCenter: parent.verticalCenter
                width: ctl.chico
                height: ctl.chico
                icon: "shuffle"
                visible: root.player !== null && root.player.shuffleSupported
                enabled: root.canControl
                opacity: enabled ? 1 : .4
                on: visible && root.player.shuffle
                onClicked: root.player.shuffle = !root.player.shuffle
            }

            Btn {
                objectName: "anterior"
                x: ctl.chico + ctl.hueco
                width: ctl.grande
                height: ctl.grande
                kind: "t"
                icon: "skip_previous"
                enabled: root.canControl && root.player.canGoPrevious
                opacity: enabled ? 1 : .4
                onClicked: root.player.previous()
            }

            // `.play` no es un Btn: su radio va con la curva `sp` y cambia mientras suena.
            Item {
                id: play

                objectName: "play"
                enabled: root.canControl && root.player.canTogglePlaying
                opacity: enabled ? 1 : .4
                x: ctl.chico + ctl.grande + 2 * ctl.hueco
                width: ctl.medio
                height: ctl.grande
                scale: escala.value

                Rectangle {
                    anchors.fill: parent
                    radius: radio.value
                    color: root.th.pri
                }

                // El ícono se carga aparte: Icon.qml pide Qt ≥ 6.7 y así lo demás se prueba igual.
                Loader {
                    anchors.centerIn: parent
                    source: "../bar/Icon.qml"
                    onLoaded: {
                        item.text = Qt.binding(() => root.playing ? "pause" : "play_arrow");
                        item.color = Qt.binding(() => root.th.onpri);
                        item.size = Qt.binding(() => 1.35 * root.em);
                    }
                }

                MouseArea {
                    id: apretar
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.player.togglePlaying()
                }

                Ease {
                    id: radio
                    kind: "sp"
                    goal: (root.playing ? Config.c.redondez / 100 : 1.8) * root.em
                }

                Ease {
                    id: escala
                    goal: apretar.pressed ? .95 : 1
                }
            }

            Btn {
                objectName: "siguiente"
                x: ctl.width - ctl.chico - ctl.hueco - ctl.grande
                width: ctl.grande
                height: ctl.grande
                kind: "t"
                icon: "skip_next"
                enabled: root.canControl && root.player.canGoNext
                opacity: enabled ? 1 : .4
                onClicked: root.player.next()
            }

            Btn {
                objectName: "repetir"
                x: ctl.width - ctl.chico
                anchors.verticalCenter: parent.verticalCenter
                width: ctl.chico
                height: ctl.chico
                icon: M.loopIcon(root.loop)
                visible: root.player !== null && root.player.loopSupported
                enabled: root.canControl
                opacity: enabled ? 1 : .4
                on: root.loop !== "None"
                onClicked: {
                    const next = M.nextLoop(root.loop);
                    root.player.loopState = next === "Track" ? MprisLoopState.Track
                        : next === "Playlist" ? MprisLoopState.Playlist : MprisLoopState.None;
                }
            }
        }
    }
}
