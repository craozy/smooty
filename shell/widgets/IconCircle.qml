import QtQuick
import Quickshell.Widgets
import "../core"

// Un círculo con un ícono, como `.ico`. Con `source`, muestra esa imagen recortada en círculo;
// con `fit`, entera y más chica, sobre el color del círculo (una miniatura o el ícono de una app).
ClippingRectangle {
    id: circle

    readonly property var th: Theme.of(circle)

    property string icon: ""
    property string source: ""
    property color fg: circle.th.onpric
    property bool fit: false

    readonly property bool hasImage: source !== "" && img.status === Image.Ready

    implicitWidth: 2.6 * Config.em
    implicitHeight: implicitWidth
    radius: width / 2
    color: circle.th.pric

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
        objectName: "imagen"
        anchors.centerIn: parent
        width: circle.fit ? .65 * circle.width : circle.width
        height: circle.fit ? .65 * circle.height : circle.height
        visible: circle.hasImage
        source: circle.source
        asynchronous: true
        fillMode: circle.fit ? Image.PreserveAspectFit : Image.PreserveAspectCrop
        // Se decodifica al tamaño en pantalla (con margen para pantallas densas), no al original.
        sourceSize: Qt.size(Math.ceil(2 * circle.width), Math.ceil(2 * circle.height))
    }
}
