import QtQuick
import QtQuick.Window
import "../core"
import "tint.js" as T

// El ícono de una app de la bandeja, pintado con el color de los demás íconos de la barra.
Item {
    id: icono

    readonly property var th: Theme.of(icono)

    property string source: ""
    property color color: icono.th.on

    // Se trabaja al doble y se achica: así queda nítido. El lienzo se mide en píxeles; el
    // Image y su copia ya cuentan la escala de la pantalla.
    readonly property int _lado: Math.max(1, Math.ceil(2 * width * Screen.devicePixelRatio))
    // La copia del ícono ya dibujado (ItemGrabResult): mientras viva, el lienzo la puede leer.
    property var _copia: null

    function _copiar() {
        _copia = null;
        lienzo.requestPaint();
        const de = source;
        if (de !== "" && original.status === Image.Ready && Window.window)
            original.grabToImage(r => {
                // Mientras tanto la app pudo cambiar su ícono.
                if (de !== icono.source)
                    return;
                icono._copia = r;
                lienzo.loadImage(r.url);
                lienzo.requestPaint();
            });
    }

    // El lienzo no carga el ícono él mismo: lo haría en otro hilo, y el proveedor de íconos de
    // Quickshell se cae si a la vez se le pide otro desde el principal.
    Image {
        id: original
        objectName: "original"
        visible: false
        width: 2 * icono.width
        height: width
        sourceSize: Qt.size(width, width)
        fillMode: Image.PreserveAspectFit
        source: icono.source
        onStatusChanged: icono._copiar()
        onSourceSizeChanged: Qt.callLater(icono._copiar)
    }

    Canvas {
        id: lienzo
        objectName: "lienzo"
        anchors.centerIn: parent
        width: icono._lado
        height: icono._lado
        scale: icono.width / icono._lado
        onImageLoaded: requestPaint()
        onPaint: {
            const c = getContext("2d"), n = icono._lado;
            c.reset();
            const copia = icono._copia ? icono._copia.url : "";
            if (!copia || !isImageLoaded(copia))
                return;
            c.drawImage(copia, 0, 0, n, n);
            const imagen = c.getImageData(0, 0, n, n);
            T.tint(imagen.data, Math.round(255 * icono.color.r), Math.round(255 * icono.color.g), Math.round(255 * icono.color.b));
            c.clearRect(0, 0, n, n);
            // Con los siete argumentos: con tres, el Canvas de QML no dibuja nada.
            c.putImageData(imagen, 0, 0, 0, 0, n, n);
        }
    }

    onSourceChanged: Qt.callLater(_copiar)
    onColorChanged: lienzo.requestPaint()
    Window.onWindowChanged: Qt.callLater(_copiar)
}
