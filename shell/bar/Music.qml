import QtQuick
import QtQuick.Shapes
import Quickshell
import Quickshell.Services.Mpris
import Quickshell.Widgets
import "../core"
import "../core/config.js" as C
import "../widgets"
import "../widgets/widgets.js" as W
import "bar.js" as B
import "islands.js" as I
import "../panels/music.js" as M

// El reproductor que suena (o el primero). El estilo (`look`): ecualizador y título (Clásico),
// la portada en un anillo con el avance (Mini), o Clásico con un tinte del tono de la portada
// detrás (Ambiente). Sin reproductor no se muestra. Con `sample` muestra esos datos
// y no lee el reproductor.
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    property string look: Config.c.musica
    // { title, progress: 0 a 1, playing, colors: [color] }.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.musica, look)
    readonly property bool mini: style === "mini"
    readonly property var player: sample === null ? M.pickPlayer(Mpris.players.values) : null
    readonly property bool playing: sample !== null ? sample.playing : player !== null && player.isPlaying
    readonly property string title: sample !== null ? sample.title : player !== null ? player.trackTitle : ""
    readonly property real length: player !== null && player.lengthSupported ? player.length : 0
    readonly property real progress: sample !== null ? sample.progress : length > 0 ? Math.max(0, Math.min(1, player.position / length)) : 0
    readonly property string art: player !== null && Config.c.tapas === 1 ? player.trackArtUrl : ""
    readonly property bool withSong: Config.c.cancion === "si" && !mini
    // El tono del tinte de Ambiente, como `--mh` del prototipo: el del color más vivo de la
    // muestra o de la portada; sin portada que leer, el de la tapa armada con el título. Sin
    // imagen, el cuantizador se queda con los colores de la anterior: no cuentan.
    readonly property real hue: {
        const q = sample !== null ? sample.colors || [] : String(colores.source) !== "" ? colores.colors : [];
        const h = I.vividHue(Array.from(q, c => Qt.lighter(c, 1)));
        return h !== null ? h : W.coverSpec(title).h;
    }
    // El tono que se ve: gira hacia `hue` por el lado corto, en .9 s como el prototipo.
    property real tono: 0
    property bool _listo: false
    // Los dos colores del tinte.
    readonly property var colors: [W.oklch(.66, .17, tono + 40), W.oklch(.52, .16, tono)]
    // Milisegundos de animación, la `t` de `lvl()`.
    property real t: 0

    onHueChanged: tono = I.nearestTurn(tono, hue)
    Component.onCompleted: {
        tono = hue;
        _listo = true;
    }

    Behavior on tono {
        enabled: isla._listo && !Motion.still
        NumberAnimation {
            duration: 900
            // `ease` de CSS.
            easing.type: Easing.BezierSpline
            easing.bezierCurve: [.25, .1, .25, 1, 1, 1]
        }
    }

    shown: sample !== null || player !== null
    pad: mini ? .25 * em : .85 * em
    full: mini ? natural([portada.width]) : natural([eq.width, withSong ? cancion.width : null])
    parts: withSong ? { "#song": cancion.width + gap } : ({})

    // El tinte va dentro de la fila (así queda sobre el fondo y bajo el resto) en un item sin
    // tamaño, que la fila no acomoda, y desde ahí cubre la isla entera.
    Item {
        ClippingRectangle {
            id: tinte
            objectName: "tinte"

            // Los colores de las dos manchas.
            readonly property color a: isla.colors[0]
            readonly property color b: isla.colors[1]

            x: -isla.pad
            y: -parent.parent.y
            width: isla.width
            height: isla.height
            radius: height / 2 * Math.min(1, Config.c.redondez / 100)
            color: "transparent"
            visible: isla.style === "ambiente"

            // Como el `::before` del prototipo: dos manchas radiales, una de cada color.
            Mancha {
                cx: .16
                cy: .5
                rx: .6
                ry: 1.4
                color: tinte.a
                alpha: .64
            }

            Mancha {
                cx: .82
                cy: .4
                rx: .75
                ry: 1.6
                color: tinte.b
                alpha: .6
            }
        }
    }

    Item {
        id: portada
        objectName: "mini"
        anchors.verticalCenter: parent.verticalCenter
        width: isla.implicitHeight - .5 * isla.em
        height: width
        visible: isla.mini

        // Como el `<svg viewBox="0 0 40 40">` del prototipo: radio 17,5 y trazo 3,4.
        Ring {
            objectName: "anillo"
            anchors.fill: parent
            thickness: 3.4 / 40 * width
            radius: 17.5 / 40 * width
            value: isla.progress
        }

        Cover {
            anchors.centerIn: parent
            width: parent.width - .6 * isla.em
            radius: width / 2
            url: portada.visible ? isla.art : ""
            seed: isla.title
        }
    }

    Row {
        id: eq
        objectName: "eq"
        anchors.verticalCenter: parent.verticalCenter
        height: 1.1 * isla.em
        spacing: 2
        visible: !isla.mini

        Repeater {
            model: 5

            Rectangle {
                required property int index

                width: 3
                height: eq.height
                radius: 2
                color: isla.th.pri
                transform: Scale {
                    origin.y: eq.height / 2
                    yScale: B.lvl(index, 5, isla.t, isla.playing)
                }
            }
        }
    }

    Text {
        id: cancion
        objectName: "cancion"
        anchors.verticalCenter: parent.verticalCenter
        width: Math.min(11 * isla.em, implicitWidth)
        visible: isla.withSong && !isla.hides("#song")
        text: isla.title
        elide: Text.ElideRight
        color: isla.th.on
        font: isla.font()
    }

    // Los colores de la portada, solo en Ambiente y si la portada es un archivo (el
    // cuantizador no lee de la red). De los cuatro se toma el más vivo.
    ColorQuantizer {
        id: colores
        objectName: "colores"
        source: isla.style === "ambiente" && isla.art.startsWith("file:") ? isla.art : ""
        depth: 2
        rescaleSize: 64
    }

    // Solo anima mientras suena y se ve.
    FrameAnimation {
        running: isla.playing && isla.visible && !isla.mini && !Motion.still
        onTriggered: isla.t += frameTime * 1000
    }

    // Mpris no avisa el avance: hay que pedirlo, solo para el anillo de Mini.
    Timer {
        interval: 1000
        repeat: true
        running: isla.mini && isla.playing && isla.visible && isla.player !== null
        onTriggered: isla.player.positionChanged()
    }

    // Una mancha radial de color que se desvanece hacia afuera: centro y radios en fracciones de
    // la isla. El degradé es redondo; se estira en vertical con `Scale`.
    component Mancha: Shape {
        id: mancha

        property real cx
        property real cy
        property real rx
        property real ry
        property color color
        property real alpha: 1

        readonly property real k: isla.width > 0 ? ry / rx * isla.height / isla.width : 1

        width: isla.width
        height: isla.height / k
        transform: Scale {
            yScale: mancha.k
        }

        ShapePath {
            strokeColor: "transparent"
            fillGradient: RadialGradient {
                centerX: mancha.cx * mancha.width
                centerY: mancha.cy * mancha.height
                centerRadius: mancha.rx * mancha.width
                focalX: centerX
                focalY: centerY

                GradientStop {
                    position: 0
                    color: Qt.rgba(mancha.color.r, mancha.color.g, mancha.color.b, mancha.alpha)
                }
                GradientStop {
                    position: 1
                    color: Qt.rgba(mancha.color.r, mancha.color.g, mancha.color.b, 0)
                }
            }

            startX: 0
            startY: 0
            PathLine { x: mancha.width; y: 0 }
            PathLine { x: mancha.width; y: mancha.height }
            PathLine { x: 0; y: mancha.height }
            PathLine { x: 0; y: 0 }
        }
    }
}
