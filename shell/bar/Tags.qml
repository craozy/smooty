import QtQuick
import "../core"
import "../core/shapes.js" as S
import "bar.js" as B

// Espacios de este monitor: un punto por espacio y una forma que marca el activo.
Island {
    id: isla

    readonly property var salida: Core.outputFor(output)
    readonly property var espacios: salida ? salida.workspaces : []
    readonly property int active: espacios.findIndex(w => w.active)
    readonly property bool numbers: Config.c.tags === "numeros"
    // Ancho de cada espacio.
    readonly property real bw: 1.75 * em

    // Espacio que marca la forma, y las formas entre las que va.
    property int cur: -1
    property var from: S.SH[0]
    property var to: S.SH[0]

    // Fuera de los compositores conocidos, la isla no se muestra.
    shown: Core.compositor !== "unknown" && espacios.length > 0
    button: false
    pad: .55 * em
    gap: 0
    full: 2 * pad + espacios.length * bw

    function setTag(i) {
        if (i < 0 || i === cur)
            return;
        if (cur < 0) {
            // La primera vez llega sin animación.
            from = to = S.SH[i % 8];
            tm.jump(1);
            tagX.jump(i);
        } else {
            from = S.lerp(from, to, tm.value);
            to = S.SH[i % 8];
            tm.jump(0);
            tm.target = 1;
            tagX.target = i;
        }
        cur = i;
    }

    onActiveChanged: setTag(active)
    Component.onCompleted: setTag(active)

    // Posición de la forma, en espacios.
    Spring {
        id: tagX
    }

    // Avance de una forma a la otra.
    Spring {
        id: tm
    }

    Item {
        width: isla.espacios.length * isla.bw
        height: isla.height

        TagShape {
            x: tagX.value * isla.bw
            anchors.verticalCenter: parent.verticalCenter
            width: isla.bw
            height: isla.bw
            rotation: tagX.value * 60
            visible: isla.cur >= 0
            a: isla.from
            b: isla.to
            t: tm.value
            color: Theme.pri
        }

        Row {
            height: parent.height

            Repeater {
                // Por cantidad: así los puntos sobreviven a cada evento y la opacidad se anima.
                model: isla.espacios.length

                Item {
                    id: tag

                    required property int index
                    readonly property var ws: isla.espacios[index] || {}
                    readonly property var look: B.dot(!!ws.occupied, !!ws.active, isla.numbers)

                    width: isla.bw
                    height: parent.height

                    // El punto o el número, sobre la forma.
                    Item {
                        anchors.fill: parent
                        opacity: tag.look.opacity
                        scale: pop.value

                        Behavior on opacity {
                            NumberAnimation {
                                duration: Motion.still ? 0 : 200
                                // `ease` de CSS.
                                easing.type: Easing.BezierSpline
                                easing.bezierCurve: [.25, .1, .25, 1, 1, 1]
                            }
                        }

                        Rectangle {
                            anchors.centerIn: parent
                            visible: !isla.numbers
                            width: .5 * isla.em
                            height: width
                            radius: width / 2
                            color: Theme[tag.look.color]
                        }

                        Text {
                            anchors.centerIn: parent
                            visible: isla.numbers
                            text: tag.ws.index || ""
                            color: Theme[tag.look.color]
                            font: isla.font(700, .9)
                        }
                    }

                    MouseArea {
                        id: area
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Core.focusWorkspace(tag.ws.id)
                    }

                    Island.Ease {
                        id: pop
                        goal: area.containsMouse ? 1.5 : 1
                    }
                }
            }
        }
    }
}
