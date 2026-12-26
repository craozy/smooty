import QtQuick
import QtQuick.Shapes
import "../core"
import "../core/config.js" as C
import "../core/velocidad.js" as V
import "bar.js" as B
import "islands.js" as I

// Velocidad de internet, en vivo, en el estilo elegido: Bajada y subida, Solo bajada o Gráfico (el
// ícono y lo último de la bajada y la subida). En MB/s o en Mbit/s. El núcleo la mide solo
// mientras está en la barra (o su panel abierto). Con `sample` muestra esos datos y no pide nada.
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    // Estilo; las vistas previas de Ajustes → Módulos lo fijan.
    property string look: Config.c.trafico
    // Datos de muestra {down, up, downs, ups}, en bytes por segundo.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.trafico, look)
    readonly property real down: sample !== null ? sample.down : Velocidad.down
    readonly property real up: sample !== null ? sample.up : Velocidad.up
    // Los últimos 20 valores, para el gráfico.
    readonly property var downs: (sample !== null ? sample.downs : Velocidad.downs).slice(-20)
    readonly property var ups: (sample !== null ? sample.ups : Velocidad.ups).slice(-20)

    // Si esta isla está pidiendo la velocidad.
    property bool _mirando: false

    button: sample === null
    gap: style === "grafico" ? .45 * em : .55 * em
    full: style === "grafico" ? natural([icono.width, grafico.width]) : natural([bajada.width, style === "ambos" ? subida.width : null])

    function _mirar(ver) {
        if (ver === _mirando)
            return;
        _mirando = ver;
        Velocidad.watch(ver);
    }

    Component.onCompleted: _mirar(sample === null)
    Component.onDestruction: _mirar(false)

    // Una flecha y su valor, como `.nv`: el número con un ancho mínimo, para que la isla no salte.
    component Valor: Row {
        id: valor

        property string arrow
        property color arrowColor
        property real bytes

        anchors.verticalCenter: parent ? parent.verticalCenter : undefined
        spacing: .2 * isla.em

        Text {
            text: valor.arrow
            color: valor.arrowColor
            font: isla.font(800)
        }

        Text {
            objectName: "valor"
            width: Math.max(4.6 * isla.em, implicitWidth)
            text: V.speed(valor.bytes, Config.c.unidad, I18n.t)
            color: isla.th.on
            font: isla.font(600, .94, true)
        }
    }

    Valor {
        id: bajada
        objectName: "bajada"
        visible: isla.style !== "grafico"
        arrow: "↓"
        arrowColor: isla.th.pri
        bytes: isla.down
    }

    Valor {
        id: subida
        objectName: "subida"
        visible: isla.style === "ambos"
        arrow: "↑"
        arrowColor: isla.th.ter
        bytes: isla.up
    }

    Item {
        id: icono
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.style === "grafico"
        width: 1.2 * isla.em
        height: width

        LazyIcon {
            objectName: "icono"
            x: (parent.width - width) / 2
            text: isla.style === "grafico" ? "speed" : ""
            onLoaded: item.color = Qt.binding(() => isla.th.pri)
        }
    }

    // Gráfico: el relleno y la línea de la bajada, y la línea de la subida.
    Shape {
        id: grafico
        objectName: "grafico"

        readonly property var d: I.spark(V.norm(isla.downs), width, height)
        readonly property var u: I.spark(V.norm(isla.ups), width, height)

        anchors.verticalCenter: parent.verticalCenter
        visible: isla.style === "grafico"
        width: 3.4 * isla.em
        height: 1.25 * isla.em
        layer.enabled: visible
        layer.samples: 4

        ShapePath {
            fillColor: Qt.rgba(isla.th.pri.r, isla.th.pri.g, isla.th.pri.b, .28)
            strokeColor: "transparent"

            PathSvg {
                path: grafico.d.area
            }
        }

        ShapePath {
            fillColor: "transparent"
            strokeColor: isla.th.pri
            strokeWidth: 1.8
            joinStyle: ShapePath.RoundJoin
            capStyle: ShapePath.RoundCap

            PathSvg {
                path: grafico.d.line
            }
        }

        ShapePath {
            fillColor: "transparent"
            strokeColor: isla.th.ter
            strokeWidth: 1.5
            joinStyle: ShapePath.RoundJoin
            capStyle: ShapePath.RoundCap

            PathSvg {
                path: grafico.u.line
            }
        }
    }
}
