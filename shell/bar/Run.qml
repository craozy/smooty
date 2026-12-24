import QtQuick
import "../core"
import "../core/config.js" as C
import "bar.js" as B

// Launcher, en el estilo elegido: Ícono, Texto (el ícono y "Apps") o Puntos (una grilla de
// 3 × 3 que ondula desde el centro al pasar el puntero).
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    // Estilo; las vistas previas de Ajustes → Módulos lo fijan.
    property string look: Config.c.lanzador
    // Con muestra ({}) es una vista previa: no es un botón y los puntos ondulan solos.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.lanzador, look)
    readonly property bool puntos: style === "puntos"

    button: sample === null
    full: puntos ? natural([grilla.width]) : natural([icono.width, style === "texto" ? texto.implicitWidth : null])

    // Una ola: cada punto sube y baja con su demora. `up` y `down` en ms.
    function ola(up, down) {
        if (Motion.still || !puntos)
            return;
        for (let i = 0; i < grilla.children.length; i++) {
            const p = grilla.children[i];
            if (p.ola)
                p.ola(up, down);
        }
    }

    // Al pasar el puntero, como `rip` del prototipo (.5 s, el pico al 35 %).
    onHoveredChanged: {
        if (hovered)
            ola(175, 325);
    }

    LazyIcon {
        id: icono
        objectName: "icono"
        visible: !isla.puntos
        text: isla.puntos ? "" : "apps"
    }

    Text {
        id: texto
        objectName: "texto"
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.style === "texto"
        text: I18n.t("Apps")
        color: isla.th.on
        font: isla.font()
    }

    Grid {
        id: grilla
        objectName: "puntos"
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.puntos
        columns: 3
        spacing: .18 * isla.em
        // Fijo, para que el ancho de la isla no espere a que la grilla se acomode.
        width: 3 * .3 * isla.em + 2 * spacing
        height: width

        Repeater {
            model: 9

            Rectangle {
                id: punto

                required property int index
                // Demora de la ola: el centro primero, después los lados y al final las esquinas.
                readonly property int demora: index === 4 ? 0 : index % 2 === 1 ? 1 : 2
                // De 0 a 1: cuánto subió.
                property real a: 0

                function ola(up, down) {
                    sube.duration = up;
                    baja.duration = down;
                    onda.restart();
                }

                objectName: "punto"
                width: .3 * isla.em
                height: width
                radius: width / 2
                scale: 1 + .75 * a
                color: index === 4 ? isla.th.pri : Qt.tint(isla.th.on, Qt.rgba(isla.th.pri.r, isla.th.pri.g, isla.th.pri.b, a))

                SequentialAnimation {
                    id: onda

                    PauseAnimation {
                        duration: punto.demora * 80
                    }
                    NumberAnimation {
                        id: sube
                        target: punto
                        property: "a"
                        to: 1
                        // `ease` de CSS.
                        easing.type: Easing.BezierSpline
                        easing.bezierCurve: [.25, .1, .25, 1, 1, 1]
                    }
                    NumberAnimation {
                        id: baja
                        target: punto
                        property: "a"
                        to: 0
                        easing.type: Easing.BezierSpline
                        easing.bezierCurve: [.25, .1, .25, 1, 1, 1]
                    }
                }
            }
        }
    }

    // La vista previa ondula cada 2,4 s, como `rip2` (el pico al 8 %, quieto desde el 22 %).
    Timer {
        objectName: "ola"
        interval: 2400
        repeat: true
        triggeredOnStart: true
        running: isla.sample !== null && isla.puntos && !Motion.still && isla.visible
        onTriggered: isla.ola(192, 336)
    }
}
