import QtQuick
import "../core"
import "../widgets"
import "../core/iaf.js" as F
import "../panels" as P

// El OSD del dictado, como `#dict` del prototipo: el micrófono en rojo, la onda que sigue el
// nivel, lo que pasa (o lo dictado) y la etiqueta Local: el audio nunca sale del equipo.
Rectangle {
    id: osd

    readonly property var th: Theme.of(osd)
    readonly property real em: Config.em
    readonly property string estado: Dictado.state
    readonly property var niveles: Dictado.levels

    objectName: "dictado"
    visible: Dictado.shown
    implicitWidth: fila.implicitWidth + 1 * em
    implicitHeight: fila.implicitHeight + .9 * em
    radius: height / 2
    color: Qt.rgba(th.surface.r, th.surface.g, th.surface.b, .94)

    Row {
        id: fila
        x: .45 * osd.em
        y: .45 * osd.em
        spacing: .7 * osd.em

        IconCircle {
            anchors.verticalCenter: parent.verticalCenter
            icon: Ia.iconos ? "mic" : ""
            color: osd.th.err
            fg: "#2b0805"
        }

        // La onda: el nivel de los últimos instantes, el más nuevo a la derecha.
        Row {
            objectName: "onda"
            anchors.verticalCenter: parent.verticalCenter
            width: 6.5 * osd.em
            height: 2 * osd.em
            spacing: 3

            Repeater {
                model: F.BARS

                Rectangle {
                    required property int index
                    // El nivel de esta barra; escuchando sin nivel todavía, casi chata.
                    readonly property real nivel: {
                        const l = osd.niveles, i = l.length - F.BARS + index;
                        return osd.estado === "escuchando" ? (i >= 0 ? l[i] : 0) : .15;
                    }

                    objectName: "barra"
                    width: (6.5 * osd.em - (F.BARS - 1) * 3) / F.BARS
                    height: Math.max(.12, Math.min(1, .12 + .88 * nivel)) * 2 * osd.em
                    anchors.verticalCenter: parent.verticalCenter
                    radius: 2
                    color: osd.th.pri

                    Behavior on height {
                        NumberAnimation { duration: Motion.still ? 0 : 90 }
                    }
                }
            }
        }

        Label {
            objectName: "texto-dictado"
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, 15 * osd.em)
            text: osd.estado === "escuchando" ? I18n.t("Escuchando…") : osd.estado === "procesando" ? I18n.t("Pasando a texto…") : osd.estado === "error" ? Dictado.error : Dictado.text
            textFormat: Text.PlainText
            color: osd.estado === "error" ? osd.th.err : osd.th.on
            weight: 650
            elide: Text.ElideRight
        }

        P.EngineChip {
            objectName: "chip-dictado"
            anchors.verticalCenter: parent.verticalCenter
            engine: "local"
        }
    }
}
