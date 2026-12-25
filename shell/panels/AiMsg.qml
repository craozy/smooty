import QtQuick
import "../core"
import "../widgets"
import "../core/ia.js" as A

// Un mensaje del asistente (ver Ia.msgs): lo que escribió la persona, a la derecha en pric, o lo
// que contestó el asistente, con su tarjeta y la etiqueta del motor, como `mH` del prototipo.
Item {
    id: msg

    required property int index
    required property string r
    required property string t
    required property string img
    required property string st
    required property string e
    required property string out
    required property string card
    required property string ct
    required property string ok
    required property string ci
    required property bool undo

    readonly property var th: Theme.of(msg)
    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    readonly property bool yo: r === "yo"
    readonly property real pad: .95 * em
    readonly property real maxW: .9 * width
    // El ancho del texto sin cortar: los mensajes cortos quedan angostos.
    readonly property real natural: Math.max(texto.visible ? texto.implicitWidth : 0, meta.visible ? meta.implicitWidth : 0, pensando.visible ? pensando.width : 0, captura.visible ? captura.width : 0)

    objectName: yo ? "yo" : "ia"
    height: globo.height

    Rectangle {
        id: globo
        objectName: "globo"
        x: msg.yo ? msg.width - width : 0
        width: tarjeta.visible ? msg.maxW : Math.min(msg.maxW, msg.natural + 2 * msg.pad)
        height: contenido.height + 1.3 * msg.em
        radius: 1.2 * msg.em * msg.rk
        color: msg.yo ? msg.th.pric : msg.th.s1

        Column {
            id: contenido
            x: msg.pad
            y: .65 * msg.em
            width: globo.width - 2 * msg.pad
            spacing: .5 * msg.em

            // La captura adjunta, como `.msg.yo img`.
            Image {
                id: captura
                objectName: "captura"
                visible: msg.img !== ""
                source: msg.img !== "" ? "file://" + msg.img.split("/").map(encodeURIComponent).join("/") : ""
                height: visible ? 6 * msg.em : 0
                width: visible ? Math.min(msg.maxW - 2 * msg.pad, implicitHeight > 0 ? height * implicitWidth / implicitHeight : height) : 0
                fillMode: Image.PreserveAspectFit
                asynchronous: true
                sourceSize.height: 12 * msg.em
            }

            // Los tres puntos mientras piensa.
            Row {
                id: pensando
                objectName: "pensando"
                visible: msg.st === "think"
                spacing: .3 * msg.em
                topPadding: .4 * msg.em
                bottomPadding: .4 * msg.em

                Repeater {
                    model: 3

                    Rectangle {
                        id: punto

                        required property int index

                        width: .45 * msg.em
                        height: width
                        radius: width / 2
                        color: msg.th.pri
                        opacity: .3

                        SequentialAnimation on opacity {
                            running: pensando.visible && !Motion.still
                            loops: Animation.Infinite
                            PauseAnimation { duration: 150 * punto.index }
                            NumberAnimation { to: 1; duration: 300 }
                            NumberAnimation { to: .3; duration: 300 }
                            PauseAnimation { duration: 400 - 150 * punto.index }
                        }
                    }
                }
            }

            Label {
                id: texto
                objectName: "texto"
                width: parent.width
                visible: text !== ""
                // La barrita del final mientras llega la respuesta. Texto plano: nada de lo que
                // conteste el modelo se interpreta (ni enlaces ni imágenes).
                text: msg.yo ? msg.t : msg.out + (msg.st === "stream" ? " ▍" : "")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: msg.yo ? msg.th.onpric : msg.th.on
            }

            AiCard {
                id: tarjeta
                width: parent.width
                visible: !msg.yo && msg.st === "done" && msg.card !== ""
                i: msg.index
                card: msg.card
                ct: msg.ct
                ok: msg.ok
                ci: msg.ci
                undo: msg.undo
            }

            Row {
                id: meta
                objectName: "meta"
                visible: !msg.yo && msg.st === "done" && msg.e !== ""
                spacing: .45 * msg.em

                EngineChip {
                    objectName: "chip"
                    anchors.verticalCenter: parent.verticalCenter
                    engine: msg.e === "reglas" ? "local" : msg.e
                }

                Label {
                    objectName: "nombre-motor"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: text !== ""
                    text: A.engineName(msg.e, Config.c.ia, I18n.t)
                    dim: true
                    size: .8
                }
            }
        }
    }
}
