import QtQuick
import "../core"
import "widgets.js" as W

// Un control deslizante, como `.sl`: relleno pri, resto s3 y una manija fina entre los dos.
// No cambia `value` solo: avisa con `moved` y quien lo usa decide.
Item {
    id: sl

    readonly property var th: Theme.of(sl)

    property real value: 50
    property string icon: ""
    property bool thin: false

    readonly property real em: Config.em
    // Mientras se arrastra muestra donde está el puntero, aunque `value` todavía no haya cambiado.
    readonly property real shown: area.pressed ? _live : value
    readonly property var parts: W.sliderParts(shown, width, em)
    // Radio de los extremos y del lado de la manija. En `.sl.thin` todas las esquinas van a .7.
    readonly property real _r: thin ? .7 * em : em * Config.c.redondez / 100
    readonly property real _rHandle: thin ? .7 * em : .25 * em
    readonly property bool _low: W.iconLow(shown)
    property real _live: 0

    signal moved(real value)

    implicitWidth: 14 * em
    implicitHeight: (thin ? 1.5 : 2.9) * em

    function _seguir(x) {
        _live = W.sliderValue(x, width, em);
        moved(_live);
    }

    Sides {
        objectName: "relleno"
        width: sl.parts.fill
        height: sl.height
        leftRadius: sl._r
        rightRadius: sl._rHandle
        color: sl.th.pri
    }

    Sides {
        objectName: "resto"
        x: sl.width - width
        width: sl.parts.rest
        height: sl.height
        leftRadius: sl._rHandle
        rightRadius: sl._r
        color: sl.th.s3
    }

    Rectangle {
        id: manija
        objectName: "manija"
        x: sl.parts.handle
        y: -.2 * sl.em
        width: .3 * sl.em
        height: sl.height + .4 * sl.em
        radius: .2 * sl.em
        color: sl.th.pri
        transform: Scale {
            origin.x: manija.width / 2
            origin.y: manija.height / 2
            xScale: 1 - .4 * apretar.value
            yScale: 1 + .08 * apretar.value
        }
    }

    // El ícono se carga solo si hay uno: Icon.qml pide Qt ≥ 6.7 y así lo demás se prueba igual.
    Loader {
        x: (sl._low ? 1.6 : .8) * sl.em
        anchors.verticalCenter: parent.verticalCenter
        active: sl.icon !== ""
        source: "../bar/Icon.qml"
        onLoaded: {
            item.text = Qt.binding(() => sl.icon);
            item.color = Qt.binding(() => sl._low ? sl.th.on : sl.th.onpri);
            item.size = Qt.binding(() => 1.35 * sl.em);
        }
    }

    MouseArea {
        id: area
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onPressed: mouse => sl._seguir(mouse.x)
        onPositionChanged: mouse => sl._seguir(mouse.x)
    }

    Ease {
        id: apretar
        goal: area.pressed ? 1 : 0
    }

    // Un rectángulo con un radio a la izquierda y otro a la derecha. Qt 6.4 no tiene radios por esquina:
    // uno con el radio mayor cubre todo y otro con el menor tapa la mitad de ese lado.
    component Sides: Item {
        id: sides

        property real leftRadius: 0
        property real rightRadius: 0
        property color color

        Rectangle {
            anchors.fill: parent
            radius: Math.max(sides.leftRadius, sides.rightRadius)
            color: sides.color
        }

        Rectangle {
            x: sides.leftRadius < sides.rightRadius ? 0 : sides.width / 2
            width: sides.width / 2
            height: sides.height
            radius: Math.min(sides.leftRadius, sides.rightRadius)
            color: sides.color
        }
    }
}
