import QtQuick
import "../core"
import "../widgets"

// La tarjeta después de capturar un área, como `#sc` del prototipo: la captura, su medida,
// "Preguntar a la IA" y cerrar. Lo que muestra es Shot.card; la ubica ShotOverlay.
Rectangle {
    id: tarjeta

    readonly property var th: Theme.of(tarjeta)
    readonly property real em: Config.em
    readonly property var card: Shot.card

    objectName: "tarjeta-captura"
    implicitWidth: fila.implicitWidth + .9 * em
    implicitHeight: fila.implicitHeight + .9 * em
    radius: 1.5 * em * Math.min(1, Config.c.redondez / 100)
    color: Qt.rgba(th.surface.r, th.surface.g, th.surface.b, .95)
    scale: card ? 1 : .85
    opacity: card ? 1 : 0

    Behavior on opacity {
        NumberAnimation { duration: Motion.still ? 0 : 200 }
    }

    Behavior on scale {
        NumberAnimation { duration: Motion.still ? 0 : 250; easing.type: Easing.OutBack }
    }

    HoverHandler {
        onHoveredChanged: Shot.holding = hovered
    }

    Row {
        id: fila
        x: .45 * tarjeta.em
        y: .45 * tarjeta.em
        spacing: .6 * tarjeta.em

        Image {
            objectName: "miniatura"
            anchors.verticalCenter: parent.verticalCenter
            visible: status === Image.Ready
            source: tarjeta.card ? "file://" + tarjeta.card.file.split("/").map(encodeURIComponent).join("/") : ""
            height: 3.4 * tarjeta.em
            width: Math.min(6.5 * tarjeta.em, implicitHeight > 0 ? height * implicitWidth / implicitHeight : height)
            fillMode: Image.PreserveAspectCrop
            sourceSize.height: 2 * height
            asynchronous: true
        }

        Column {
            anchors.verticalCenter: parent.verticalCenter

            Label {
                objectName: "titulo"
                text: tarjeta.card && !tarjeta.card.copied ? I18n.t("Captura guardada") : I18n.t("Captura copiada")
                weight: 700
            }

            Label {
                objectName: "medida"
                text: tarjeta.card ? tarjeta.card.size : ""
                size: .86
                dim: true
                tabular: true
            }
        }

        Btn {
            objectName: "preguntar"
            anchors.verticalCenter: parent.verticalCenter
            kind: "p"
            icon: Ia.iconos ? "auto_awesome" : ""
            text: I18n.t("Preguntar a la IA")
            onClicked: Shot.ask()
        }

        Btn {
            objectName: "cerrar"
            anchors.verticalCenter: parent.verticalCenter
            square: true
            icon: Ia.iconos ? "close" : ""
            text: Ia.iconos ? "" : "×"
            onClicked: Shot.dismiss()
        }
    }
}
