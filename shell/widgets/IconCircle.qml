import QtQuick
import "../core"
import "widgets.js" as W

// Un círculo con un ícono, como `.ico`. Con `source`, muestra esa imagen recortada en círculo.
Rectangle {
    id: circle

    property string icon: ""
    property string source: ""
    property color fg: Theme.onpric

    readonly property bool hasImage: source !== "" && img.status === Image.Ready

    implicitWidth: 2.6 * Config.em
    implicitHeight: implicitWidth
    radius: width / 2
    color: hasImage ? "transparent" : Theme.pric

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
        visible: false
        source: circle.source
        asynchronous: true
        sourceSize: Qt.size(Math.ceil(circle.width * 2), Math.ceil(circle.height * 2))
    }

    // Qt 6.4 no recorta en círculo sin efectos: la imagen se dibuja en un Canvas.
    Canvas {
        id: canvas
        anchors.fill: parent
        visible: circle.hasImage
        onPaint: {
            const ctx = getContext("2d");
            ctx.reset();
            if (!circle.hasImage)
                return;
            const c = W.crop(img.implicitWidth, img.implicitHeight, width, height);
            ctx.beginPath();
            ctx.arc(width / 2, height / 2, Math.min(width, height) / 2, 0, 2 * Math.PI);
            ctx.clip();
            ctx.drawImage(img, c.x, c.y, c.w, c.h, 0, 0, width, height);
        }
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
    }

    onHasImageChanged: canvas.requestPaint()
}
