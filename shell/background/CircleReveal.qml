import QtQuick

// Muestra la imagen de `path`. Al cambiarla, la nueva entra por un círculo que
// crece desde `origin`. Acá no se recorta: quien lo usa dibuja `incoming` con
// `mask` de máscara mientras `revealing`. Así no depende de QtQuick.Effects.
Item {
    id: root

    // Ruta local de la imagen; vacía, nada.
    property string path: ""
    property point origin: Qt.point(width / 2, 0)
    // Movimiento reducido: el cambio es inmediato.
    property bool still: false

    // La ruta como URL, con `#`, `?` y `%` escapados.
    readonly property url source: path ? "file://" + path.split("/").map(encodeURIComponent).join("/") : ""
    readonly property url shown: current.source
    readonly property bool shownReady: current.status === Image.Ready
    // La de `path` no se pudo leer (todavía no está, por ejemplo): se ve la de antes.
    readonly property bool failed: _fallo
    property bool _fallo: false
    // Radio actual y final (150vmax) del círculo.
    property real radius: 0
    readonly property real maxRadius: 1.5 * Math.max(width, height)
    readonly property bool revealing: radius > 0
    readonly property alias incoming: incomingItem
    readonly property alias mask: maskItem

    function _empezar() {
        if (still)
            _terminar();
        else
            grow.start();
    }

    // La nueva pasa a ser la actual; se suelta recién cuando la actual ya la tiene.
    function _terminar() {
        grow.stop();
        radius = maxRadius;
        current.source = next.source;
        _soltar();
    }

    function _soltar() {
        if (grow.running || current.status !== Image.Ready || String(current.source) !== String(next.source))
            return;
        radius = 0;
        next.source = "";
    }

    // Vuelve a intentar con la de `path` si no se pudo leer.
    function reload() {
        if (_fallo)
            _cargar();
    }

    function _cargar() {
        grow.stop();
        radius = 0;
        _fallo = false;
        // Se vacía siempre: entre dos imágenes ya cargadas `status` no cambiaría.
        next.source = "";
        // Sin nada a la vista todavía, no hay desde qué hacer la transición.
        if (current.status !== Image.Ready) {
            current.source = "";
            current.source = source;
        } else {
            next.source = source;
        }
    }

    onSourceChanged: _cargar()

    onStillChanged: {
        if (still && grow.running)
            _terminar();
    }

    Image {
        id: current
        anchors.fill: parent
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        clip: true
        onStatusChanged: {
            if (status === Image.Ready && root.radius > 0)
                root._soltar();
            else if (status === Image.Error)
                root._fallo = true;
        }
    }

    // La envoltura recorta la imagen al tamaño de la pantalla antes de la máscara.
    Item {
        id: incomingItem
        anchors.fill: parent
        visible: false

        Image {
            id: next
            anchors.fill: parent
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            onStatusChanged: {
                if (status === Image.Ready && String(source) !== "")
                    root._empezar();
                else if (status === Image.Error) {
                    source = "";
                    root._fallo = true;
                }
            }
        }
    }

    Item {
        id: maskItem
        anchors.fill: parent
        visible: false
        layer.enabled: true

        Rectangle {
            x: root.origin.x - root.radius
            y: root.origin.y - root.radius
            width: 2 * root.radius
            height: width
            radius: root.radius
            color: "black"
        }
    }

    NumberAnimation {
        id: grow
        target: root
        property: "radius"
        from: 0
        to: root.maxRadius
        duration: 750
        easing.type: Easing.BezierSpline
        easing.bezierCurve: [0.3, 0, 0.1, 1, 1, 1]
        onFinished: root._terminar()
    }
}
