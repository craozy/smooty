import QtQuick
import QtQuick.Shapes
import "../core"
import "islands.js" as I

// Un valor de las islas de estado y de sistema, como `.sv` del prototipo: el ícono y, según el
// estilo, su número, un anillo alrededor (`ring`) o un gráfico chico (`history`).
Item {
    id: grupo

    readonly property var th: Theme.of(grupo)

    property string icon: ""
    // De 0 a 100: lo que llena el anillo.
    property real value: 0
    // El número; vacío, sin número.
    property string text: ""
    // El número lo escondió `fit()`: no se ve, pero `whole` lo sigue contando.
    property bool cut: false
    property bool ring: false
    // Diámetro del anillo.
    property real size: 2 * em
    // Los valores del gráfico; null, sin gráfico.
    property var history: null
    property real spacing: .3 * em
    property font font
    // Lo que avisa (los auriculares con poca batería): el ícono, el número y el anillo en err.
    property bool alert: false

    readonly property real em: Config.em
    readonly property real _base: icono.width + (onda.visible ? spacing + onda.width : 0)
    // Lo que suma el número.
    readonly property real textWidth: !ring && text !== "" ? spacing + numero.implicitWidth : 0
    // Ancho con el número, se vea o no.
    readonly property real whole: ring ? size : _base + textWidth

    implicitWidth: ring ? size : numero.visible ? whole : _base
    implicitHeight: ring ? size : Math.max(icono.height, onda.visible ? onda.height : 0, numero.visible ? numero.implicitHeight : 0)
    anchors.verticalCenter: parent ? parent.verticalCenter : undefined

    Ring {
        objectName: "anillo"
        anchors.fill: parent
        visible: grupo.ring
        value: grupo.value / 100
        fill: grupo.alert ? grupo.th.err : grupo.th.pri
    }

    LazyIcon {
        id: icono
        objectName: "icono"
        x: grupo.ring ? (grupo.width - width) / 2 : 0
        text: grupo.icon
        onLoaded: {
            item.size = Qt.binding(() => grupo.ring ? .95 * grupo.em : 1.2 * grupo.em);
            item.color = Qt.binding(() => grupo.alert ? grupo.th.err : grupo.th.on);
        }
    }

    Shape {
        id: onda
        objectName: "onda"

        readonly property var d: I.spark(grupo.history || [], width, height)
        readonly property string area: d.area
        readonly property string line: d.line

        x: icono.width + grupo.spacing
        anchors.verticalCenter: parent.verticalCenter
        width: 2.4 * grupo.em
        height: 1.1 * grupo.em
        visible: !grupo.ring && grupo.history !== null
        // Bordes suaves.
        layer.enabled: visible
        layer.samples: 4

        ShapePath {
            fillColor: Qt.rgba(grupo.th.pri.r, grupo.th.pri.g, grupo.th.pri.b, .28)
            strokeColor: "transparent"

            PathSvg {
                path: onda.area
            }
        }

        ShapePath {
            fillColor: "transparent"
            strokeColor: grupo.th.pri
            strokeWidth: 1.8
            joinStyle: ShapePath.RoundJoin
            capStyle: ShapePath.RoundCap

            PathSvg {
                path: onda.line
            }
        }
    }

    Text {
        id: numero
        objectName: "numero"
        x: grupo._base + grupo.spacing
        anchors.verticalCenter: parent.verticalCenter
        visible: !grupo.ring && grupo.text !== "" && !grupo.cut
        text: grupo.text
        color: grupo.alert ? grupo.th.err : grupo.th.on
        font: grupo.font
    }
}
