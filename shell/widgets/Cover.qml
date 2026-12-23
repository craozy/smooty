import QtQuick
import "../core"
import "../core/shapes.js" as S
import "widgets.js" as W

// La tapa de un tema, como `.cover`: cuadrada y redondeada. Con `url` muestra esa imagen;
// sin ella, la tapa de `cov()` armada con `seed`.
Item {
    id: cover

    property string url: ""
    property string seed: ""

    readonly property var spec: W.coverSpec(seed)
    readonly property bool hasImage: url !== "" && img.status === Image.Ready
    readonly property real radius: 1.6 * Config.em * Config.c.redondez / 100

    implicitWidth: 7.5 * Config.em
    implicitHeight: width

    Image {
        id: img
        visible: false
        source: cover.url
        asynchronous: true
        sourceSize: Qt.size(Math.ceil(cover.width * 2), Math.ceil(cover.height * 2))
    }

    // Qt 6.4 no recorta con radio sin efectos: todo se dibuja en un Canvas.
    Canvas {
        id: canvas
        anchors.fill: parent

        // Una forma en el cuadro de 100 del prototipo, movida y escalada como en `cov()`.
        function shape(ctx, n, dx, dy, k, color) {
            ctx.save();
            ctx.translate(dx, dy);
            ctx.scale(k, k);
            ctx.path = S.path(S.SH[n]);
            ctx.fillStyle = color;
            ctx.fill();
            ctx.restore();
        }

        onPaint: {
            const ctx = getContext("2d");
            ctx.reset();
            const r = Math.min(cover.radius, width / 2, height / 2);
            ctx.beginPath();
            ctx.roundedRect(0, 0, width, height, r, r);
            ctx.clip();
            if (cover.hasImage) {
                const c = W.crop(img.implicitWidth, img.implicitHeight, width, height);
                ctx.drawImage(img, c.x, c.y, c.w, c.h, 0, 0, width, height);
                return;
            }
            const h = cover.spec.h;
            ctx.fillStyle = W.oklch(.42, .13, h);
            ctx.fillRect(0, 0, width, height);
            ctx.scale(width / 100, height / 100);
            shape(ctx, cover.spec.a, 8, 14, 1.15, W.oklch(.72, .15, h + 40));
            shape(ctx, cover.spec.b, 34, 40, .5, W.oklch(.93, .07, h + 80));
        }
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
    }

    onSpecChanged: canvas.requestPaint()
    onRadiusChanged: canvas.requestPaint()
    onHasImageChanged: canvas.requestPaint()
}
