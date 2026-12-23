import QtQuick
import Quickshell.Widgets
import "../core"

// Un círculo con un ícono, como `.ico`. Con `source`, muestra esa imagen recortada en círculo.
ClippingRectangle {
    id: circle

    property string icon: ""
    property string source: ""
    property color fg: Theme.onpric

    readonly property bool hasImage: source !== "" && img.status === Image.Ready

    implicitWidth: 2.6 * Config.em
    implicitHeight: implicitWidth
    radius: width / 2
    color: Theme.pric

    // El ícono se carga solo si hay uno: Icon.qml pide Qt ≥ 6.7 y así lo demás se prueba igual.
    Loader {
        anchors.centerIn: parent
        active: circle.icon !== "" && !circle.hasImage
        source: "../bar/Icon.qml"
        onLoaded: {
            item.text = Qt.binding(() => circle.icon);
            item.color = Qt.binding(() => circle.fg);
            item.size = Qt.binding(() => 1.35 * Config.em);
        }
    }

    Image {
        id: img
        anchors.fill: parent
        visible: circle.hasImage
        source: circle.source
        asynchronous: true
        fillMode: Image.PreserveAspectCrop
        // Se decodifica al tamaño en pantalla (con margen para pantallas densas), no al original.
        sourceSize: Qt.size(Math.ceil(2 * circle.width), Math.ceil(2 * circle.height))
    }
}
