import QtQuick
import "../core"

// La barra de avance y la salida de una instalación o de una actualización, como `.pkbar` y `.pko`
// del prototipo. `model` tiene una línea por fila ({line, kind}; ver `lineKind` en paquetes.js).
// Los `objectName` llevan `prefijo` adelante (`pk-barra`, `pk-salida`, `pk-linea`).
Column {
    id: salida

    readonly property var th: Theme.of(salida)
    readonly property real em: Config.em

    property string prefijo: "pk"
    // De 0 a 100.
    property real pct: 0
    property var model: null

    spacing: .7 * em

    Rectangle {
        id: barra

        readonly property real pct: salida.pct

        objectName: salida.prefijo + "-barra"
        width: salida.width
        height: .4 * salida.em
        radius: height / 2
        color: salida.th.s2
        clip: true

        Rectangle {
            width: parent.width * barra.pct / 100
            height: parent.height
            radius: parent.radius
            color: salida.th.pri

            Behavior on width {
                NumberAnimation { duration: Motion.still ? 0 : 300 }
            }
        }
    }

    Rectangle {
        width: salida.width
        height: 13.5 * salida.em
        radius: salida.em * Config.c.redondez / 100
        color: salida.th.surface

        ListView {
            id: lista

            // Se va al final con cada línea, salvo que la persona haya subido (con la rueda o
            // arrastrando): vuelve a seguir cuando baja hasta el final.
            property bool sigue: true

            objectName: salida.prefijo + "-salida"
            x: .9 * salida.em
            y: .7 * salida.em
            width: parent.width - 1.8 * salida.em
            height: parent.height - 1.4 * salida.em
            clip: true
            model: salida.model
            boundsBehavior: Flickable.StopAtBounds

            function alFinal() {
                if (sigue)
                    positionViewAtEnd();
            }

            onMovementStarted: sigue = false
            onMovementEnded: sigue = contentY + height >= contentHeight + originY - 8
            onCountChanged: Qt.callLater(alFinal)
            onVisibleChanged: {
                if (visible) {
                    sigue = true;
                    Qt.callLater(alFinal);
                }
            }
            Component.onCompleted: Qt.callLater(alFinal)

            delegate: Mono {
                required property string line
                required property string kind

                objectName: salida.prefijo + "-linea"
                width: lista.width
                text: line
                size: .8
                wrapMode: Text.WrapAnywhere
                color: kind === "b" ? salida.th.pri : kind === "i" ? salida.th.dim : salida.th.on
                font.weight: kind === "b" ? 700 : 500
            }
        }
    }
}
