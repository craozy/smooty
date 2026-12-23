import QtQuick
import Quickshell.Widgets
import "../core"
import "widgets.js" as W

// La tapa de un tema, como `.cover`: cuadrada y redondeada. Con `url` muestra esa imagen
// recortada para llenar el cuadro; sin ella, o mientras carga, la tapa de `cov()` armada con `seed`.
ClippingRectangle {
    id: cover

    property string url: ""
    property string seed: ""

    readonly property var spec: W.coverSpec(seed)
    readonly property bool hasImage: url !== "" && img.status === Image.Ready
    // Escala del cuadro de 100 del prototipo.
    readonly property real k: width / 100

    implicitWidth: 7.5 * Config.em
    implicitHeight: width
    radius: 1.6 * Config.em * Config.c.redondez / 100
    color: W.oklch(.42, .13, spec.h)

    // Las formas de `cov()`: translate(8 14) scale(1.15) y translate(34 40) scale(.5).
    Blob {
        visible: !cover.hasImage
        x: 8 * cover.k
        y: 14 * cover.k
        width: 115 * cover.k
        height: width
        n: cover.spec.a
        color: W.oklch(.72, .15, cover.spec.h + 40)
    }

    Blob {
        visible: !cover.hasImage
        x: 34 * cover.k
        y: 40 * cover.k
        width: 50 * cover.k
        height: width
        n: cover.spec.b
        color: W.oklch(.93, .07, cover.spec.h + 80)
    }

    Image {
        id: img
        anchors.fill: parent
        visible: cover.hasImage
        source: cover.url
        asynchronous: true
        fillMode: Image.PreserveAspectCrop
        // Se decodifica al tamaño en pantalla (con margen para pantallas densas), no al original.
        sourceSize: Qt.size(Math.ceil(2 * cover.width), Math.ceil(2 * cover.height))
    }
}
