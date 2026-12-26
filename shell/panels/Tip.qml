import QtQuick
import "../core"
import "../widgets"

// El aviso corto, como `tip()` del prototipo: un momento debajo del reloj, con un ícono, el texto
// y, si va, el emoji que se copió. Lo muestra `Panels.tip`.
Item {
    id: tip

    property var panel: null

    readonly property real em: Config.em
    readonly property var dice: Panels.tipNow
    // Tan ancho como lo que dice (con el relleno del panel), sin pasarse de 34 rem.
    readonly property real ancho: Math.min(34, (fila.implicitWidth + 2.2 * em) / em)

    implicitHeight: fila.implicitHeight

    Row {
        id: fila
        anchors.horizontalCenter: parent.horizontalCenter
        spacing: .5 * tip.em

        Loader {
            anchors.verticalCenter: parent.verticalCenter
            active: tip.dice.icon !== ""
            source: "../bar/Icon.qml"
            onLoaded: {
                item.text = Qt.binding(() => tip.dice.icon);
                item.color = Qt.binding(() => Theme.of(tip).pri);
                item.size = Qt.binding(() => 1.25 * tip.em);
            }
        }

        Label {
            objectName: "texto"
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, 28 * tip.em)
            text: tip.dice.text
            weight: 650
            elide: Text.ElideRight
            textFormat: Text.PlainText
        }

        Text {
            objectName: "emoji"
            anchors.verticalCenter: parent.verticalCenter
            visible: tip.dice.emoji !== ""
            text: tip.dice.emoji
            font.family: "Noto Color Emoji"
            font.pixelSize: 1.2 * tip.em
            textFormat: Text.PlainText
        }
    }
}
