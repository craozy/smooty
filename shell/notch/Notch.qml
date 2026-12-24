import QtQuick
import "../core"

// Las formas de la barra en Notch, detrás de los módulos: la del centro y, con los costados en
// pestañas, una por esquina. Siguen a los módulos con el resorte y crecen desde el borde.
Item {
    id: notch

    // [desde, hasta] en px de la pantalla, o null si no va. Los asigna Bar.
    property var medio: null
    property var izq: null
    property var der: null
    // Alto de la barra y radio de las curvas.
    property real tall: 0
    property real radius: 0
    property bool abajo: false
    // El puntero está encima del centro: crece un poco.
    property bool hovered: false
    // Un panel ocupa el lugar del centro.
    property bool taken: false

    // Cuánto crece el centro con el puntero encima: de cada lado y hacia adentro.
    readonly property real grow: hovered ? .35 * em : 0
    readonly property real extra: hovered ? .22 * em : 0
    readonly property real em: Config.em
    readonly property color color: Config.c.ncolor === "negro" ? Theme.black.surface : Theme.glass

    Pieza {
        objectName: "pestana-izq"
        span: notch.izq
        side: "l"
    }

    Pieza {
        id: central
        objectName: "notch"
        span: notch.medio
        grow: notch.grow
        extra: notch.extra
        opacity: notch.taken ? 0 : 1

        // El parlante y la cámara, dibujados.
        Item {
            objectName: "lente"
            visible: Config.c.lente === "si"
            width: central.width
            height: central.height

            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                y: notch.abajo ? parent.height - height - .24 * notch.em : .24 * notch.em
                width: 3 * notch.em
                height: .2 * notch.em
                radius: height / 2
                color: "#26262b"
            }

            Rectangle {
                x: parent.width - width - .8 * notch.em
                anchors.verticalCenter: parent.verticalCenter
                width: .72 * notch.em
                height: width
                radius: width / 2
                color: "#1d1f28"

                Rectangle {
                    anchors.centerIn: parent
                    width: .5 * notch.em
                    height: width
                    radius: width / 2
                    color: "#141a3a"
                }

                Rectangle {
                    x: .2 * notch.em
                    y: .17 * notch.em
                    width: .14 * notch.em
                    height: width
                    radius: width / 2
                    color: "#7f95d8"
                }
            }
        }
    }

    Pieza {
        objectName: "pestana-der"
        span: notch.der
        side: "r"
    }

    component Pieza: Item {
        id: pieza

        property var span: null
        // Contra qué costado de la pantalla va: 'l', 'r' o ninguno.
        property string side: ""
        property real grow: 0
        property real extra: 0
        property bool _hay: false

        // Una nueva sale en su lugar; al irse se queda donde estaba mientras se achica.
        function _seguir() {
            if (!span) {
                _hay = false;
                return;
            }
            const a = span[0] - grow, b = span[1] + grow;
            if (_hay) {
                desde.target = a;
                hasta.target = b;
            } else {
                desde.jump(a);
                hasta.jump(b);
            }
            _hay = true;
        }

        x: side === "l" ? 0 : desde.value
        y: notch.abajo ? notch.height - height : 0
        width: Math.max(8, (side === "r" ? notch.width : hasta.value) - x)
        height: Math.max(0, alto.value)
        visible: alto.value > .5

        onSpanChanged: _seguir()
        onGrowChanged: _seguir()
        Component.onCompleted: _seguir()

        Spring { id: desde }
        Spring { id: hasta }
        Spring {
            id: alto
            target: pieza._hay ? notch.tall + pieza.extra : 0
        }

        NotchShape {
            x: -curve
            y: notch.abajo ? pieza.height - height : 0
            bodyW: pieza.width
            bodyH: pieza.height
            curve: notch.radius
            corner: notch.radius
            flush: pieza.side
            abajo: notch.abajo
            color: notch.color
        }
    }
}
