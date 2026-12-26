import QtQuick
import "../core"
import "../core/config.js" as C
import "bar.js" as B

// Temporizador y Pomodoro: quieto, el ícono; corriendo (o en pausa a medias), lo que falta en el
// estilo elegido: Anillo (el avance alrededor del ícono), Texto o Píldora con barra. En un descanso
// va en ter; en pausa, el número más tenue. Al terminar, late (no con movimiento reducido).
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    // Estilo; las vistas previas de Ajustes → Módulos lo fijan.
    property string look: Config.c.tempo
    // Datos de muestra {run, tot, left, resting}: con ellos no se lee nada y no es un botón.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.tempo, look)
    // {run, tot, left} del que se ve, o null.
    readonly property var clock: sample !== null ? sample : Temporizador.clock
    readonly property bool on: clock !== null
    readonly property bool paused: on && !clock.run
    readonly property bool resting: sample !== null ? !!sample.resting : Temporizador.resting
    readonly property real progress: on && clock.tot > 0 ? clock.left / clock.tot : 0
    readonly property string texto: on ? B.mmss(Math.ceil(clock.left)) : ""
    readonly property color acento: resting ? th.ter : th.pri
    readonly property bool anillo: on && style === "anillo"
    readonly property bool pildora: on && style === "pildora"
    readonly property bool latiendo: latido.running
    // Cuánto crece al latir: de 1 a 1,16.
    property real pulso: 1

    button: sample === null
    // Al latir, el fondo se tiñe de pri.
    tint: !islas || grouped ? "transparent" : latiendo ? Qt.tint(th.glass, Qt.rgba(th.pri.r, th.pri.g, th.pri.b, Math.max(0, Math.min(1, (pulso - 1) / .16)))) : th.glass
    pad: anillo ? .25 * em : pildora ? .75 * em : .85 * em
    gap: .45 * em
    full: anillo ? .25 * em + caja.width + gap + numero.width + .8 * em
        : pildora ? .75 * em + caja.width + gap + barrita.width + .3 * em
        : natural([caja.width, on ? numero.width : null])

    // Late tres veces, como `tmpz` del prototipo.
    function latir() {
        if (!Motion.still && visible)
            latido.restart();
    }

    Connections {
        target: isla.sample === null ? Temporizador : null

        function onEnded() {
            isla.latir();
        }
    }

    SequentialAnimation {
        id: latido
        loops: 3
        NumberAnimation { target: isla; property: "pulso"; to: 1.16; duration: 300; easing.type: Easing.OutQuad }
        NumberAnimation { target: isla; property: "pulso"; to: 1; duration: 450; easing.type: Easing.InOutQuad }
    }

    transform: Scale {
        origin.x: isla.width / 2
        origin.y: isla.height / 2
        xScale: isla.pulso
        yScale: isla.pulso
    }

    // El ícono; en Anillo, con el avance alrededor.
    Item {
        id: caja
        anchors.verticalCenter: parent.verticalCenter
        width: isla.anillo ? isla.height - .5 * isla.em : 1.2 * isla.em
        height: width

        Ring {
            objectName: "anillo"
            anchors.fill: parent
            visible: isla.anillo
            value: isla.progress
            thickness: width * 3.4 / 40
            fill: isla.acento
        }

        LazyIcon {
            objectName: "icono"
            anchors.centerIn: parent
            text: "timer"
            onLoaded: {
                item.size = Qt.binding(() => isla.anillo ? .95 * isla.em : 1.2 * isla.em);
                item.color = Qt.binding(() => isla.on && isla.resting ? isla.th.ter : isla.th.on);
            }
        }
    }

    // Texto y Anillo: lo que falta al lado.
    Text {
        id: numero
        objectName: "texto"
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.on && !isla.pildora
        text: isla.texto
        color: isla.th.on
        opacity: isla.paused ? .55 : 1
        font: isla.font(700, .94, true)
    }

    // Píldora con barra: lo que falta en una píldora llena, con el avance abajo.
    Rectangle {
        id: barrita
        objectName: "pildora"
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.pildora
        height: isla.height - .6 * isla.em
        width: visible ? cifra.implicitWidth + 1.6 * isla.em : 0
        radius: height / 2 * Math.min(1, Config.c.redondez / 100)
        color: isla.resting ? isla.th.ter : isla.th.pric
        clip: true

        Text {
            id: cifra
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.verticalCenter: parent.verticalCenter
            anchors.verticalCenterOffset: -.06 * isla.em
            text: isla.texto
            color: isla.resting ? isla.th.onter : isla.th.onpric
            opacity: isla.paused ? .55 : 1
            font: isla.font(700, .94, true)
        }

        Rectangle {
            objectName: "avance"
            x: .55 * isla.em
            y: parent.height - .3 * isla.em - height
            width: (parent.width - 1.1 * isla.em) * isla.progress
            height: 3
            radius: 1.5
            color: cifra.color
        }
    }
}
