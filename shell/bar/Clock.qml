import QtQuick
import "../core"
import "../core/config.js" as C
import "bar.js" as B

// Fecha y hora, en el estilo elegido: Clásico (texto), Píldora (la hora en una píldora llena)
// o Insignia (la hora y una burbuja con el día). Se actualiza cada segundo si se ven los
// segundos; si no, cada minuto.
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    // Estilo; las vistas previas de Ajustes → Módulos lo fijan.
    property string look: Config.c.reloj
    // Datos de muestra {date}: con ellos se muestra esa fecha y el reloj no corre.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.reloj, look)
    readonly property bool pildora: style === "pildora"
    readonly property bool insignia: style === "insignia"
    readonly property var c: Config.c
    readonly property bool withDate: c.fecha === "si"
    readonly property bool dateShown: withDate && !hides("#cdate")
    readonly property string _idioma: I18n.lang
    property var now: B.clock(sample ? sample.date : new Date(), c, I18n.t)

    // Márgenes [izquierda, derecha] en em, con la fecha y sin ella.
    readonly property var _con: B.clockPads(style, true)
    readonly property var _sin: B.clockPads(style, false)
    readonly property real _anchoSin: (_sin[0] + _sin[1]) * em + caja.width
    // Lo que agrega la fecha con su separación.
    readonly property real _anchoFecha: (insignia ? insignia_.width : fecha.implicitWidth) + gap
    // De 0 a 1: cuánto se ve el fondo de Píldora.
    property real fill: pildora ? 1 : 0

    // Una vista previa no es un botón.
    button: sample === null
    pad: B.clockPads(style, dateShown)[0] * em
    full: withDate ? (_con[0] + _con[1]) * em + _anchoFecha + caja.width : _anchoSin
    parts: withDate ? { "#cdate": full - _anchoSin } : ({})

    Behavior on fill {
        enabled: !Motion.still
        NumberAnimation {
            duration: 300
            // `ease` de CSS.
            easing.type: Easing.BezierSpline
            easing.bezierCurve: [.25, .1, .25, 1, 1, 1]
        }
    }

    // Solo corre mientras la isla se ve, y nunca con muestra.
    function tick() {
        reloj.stop();
        if (sample) {
            now = B.clock(sample.date, c, I18n.t);
            return;
        }
        if (!visible)
            return;
        const d = new Date();
        now = B.clock(d, c, I18n.t);
        reloj.interval = B.nextTick(d, c.segundos === "si");
        reloj.start();
    }

    onCChanged: tick()
    on_IdiomaChanged: tick()
    onSampleChanged: tick()
    onVisibleChanged: tick()
    Component.onCompleted: tick()

    Text {
        id: fecha
        objectName: "fecha"
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.dateShown && !isla.insignia
        text: isla.now.date
        color: isla.th.on
        font: isla.font()
    }

    // La hora; en Píldora, sobre un fondo lleno.
    Item {
        id: caja
        anchors.verticalCenter: parent.verticalCenter
        implicitWidth: hora.implicitWidth + (isla.pildora ? 1.5 * isla.em : 0)
        implicitHeight: isla.pildora ? isla.height - .6 * isla.em : hora.implicitHeight

        Rectangle {
            objectName: "fondoHora"
            anchors.fill: parent
            radius: height / 2 * Math.min(1, isla.c.redondez / 100)
            color: isla.th.pri
            opacity: isla.fill
        }

        Text {
            id: hora
            objectName: "hora"
            anchors.centerIn: parent
            text: isla.now.time
            color: Qt.tint(isla.th.on, Qt.rgba(isla.th.onpri.r, isla.th.onpri.g, isla.th.onpri.b, isla.fill))
            font: isla.font(600, .94, true)
        }
    }

    // Insignia: el día en una burbuja, después de la hora.
    Rectangle {
        id: insignia_
        objectName: "insignia"
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.dateShown && isla.insignia
        width: dia.implicitWidth + isla.em
        height: Math.round(.8 * isla.em) + .64 * isla.em
        radius: .55 * isla.em * isla.c.redondez / 100
        color: isla.th.ter

        Text {
            id: dia
            objectName: "dia"
            anchors.centerIn: parent
            text: isla.now.day
            color: isla.th.onter
            font: isla.font(750, .8)
        }
    }

    Timer {
        id: reloj
        objectName: "tic"
        onTriggered: isla.tick()
    }
}
