import QtQuick
import "../core"
import "../core/config.js" as C
import "../core/shapes.js" as S
import "../wallpapers"
import "bar.js" as B

// Espacios de este monitor: un punto por espacio y el activo marcado según el estilo:
// Formas y Números con una forma, Píldoras estirando el activo, Rastro con una línea debajo.
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    // Estilo; las vistas previas de Ajustes → Módulos lo fijan.
    property string look: Config.c.tags
    // Datos de muestra {active, occupied: [índices]}: con ellos no se lee el compositor.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.tags, look)
    readonly property bool numbers: style === "numeros"
    readonly property bool pills: style === "pildoras"
    readonly property var salida: sample ? null : Core.outputFor(output)
    // Con muestra, cinco espacios como en el prototipo.
    readonly property var espacios: sample ? [0, 1, 2, 3, 4].map(i => ({
                "id": "",
                "index": i + 1,
                "active": i === sample.active,
                "occupied": (sample.occupied || []).indexOf(i) >= 0
            })) : salida ? salida.workspaces : []
    readonly property int active: espacios.findIndex(w => w.active)
    // Ancho de cada espacio.
    readonly property real bw: 1.75 * em

    // Espacio que marca la forma, y las formas entre las que va.
    property int cur: -1
    property var from: S.SH[0]
    property var to: S.SH[0]

    // Fuera de los compositores conocidos, la isla no se muestra.
    shown: (sample !== null || Core.compositor !== "unknown") && espacios.length > 0
    button: false
    pad: .55 * em
    gap: 0
    // En Píldoras el estirado suma siempre una píldora entera, repartida entre dos espacios.
    full: 2 * pad + (pills ? espacios.length * 1.15 * em + 1.6 * em : espacios.length * bw)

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

    // El centro del botón del espacio `index` (su número), en la ventana; null si no se ve. Con
    // un fondo por escritorio, el fondo nuevo crece desde ahí (ver Wallpapers.tagPoint).
    function spot(index) {
        const i = espacios.findIndex(w => w.index === index);
        const it = i >= 0 && shown && visible ? botones.itemAt(i) : null;
        return it ? it.mapToItem(null, it.width / 2, it.height / 2) : null;
    }

    onActiveChanged: setTag(active)
    Component.onCompleted: {
        setTag(active);
        if (sample === null)
            Wallpapers.addTags(isla);
    }
    Component.onDestruction: Wallpapers.removeTags(isla)

    // Posición de la forma, en espacios.
    Spring {
        id: tagX
    }

    // Avance de una forma a la otra.
    Spring {
        id: tm
    }

    Item {
        width: fila.implicitWidth
        height: isla.height

        TagShape {
            objectName: "forma"
            x: tagX.value * isla.bw
            anchors.verticalCenter: parent.verticalCenter
            width: isla.bw
            height: isla.bw
            rotation: tagX.value * 60
            visible: isla.cur >= 0 && !isla.pills && isla.style !== "rastro"
            a: isla.from
            b: isla.to
            t: tm.value
            color: isla.th.pri
        }

        // Rastro: una línea bajo los puntos que va al activo y se estira con la velocidad.
        Rectangle {
            readonly property var tramo: B.trail(tagX.value, tagX.velocity, isla.bw)

            objectName: "linea"
            visible: isla.style === "rastro" && isla.cur >= 0
            x: tramo.x
            y: parent.height - .3 * isla.em - height
            width: tramo.w
            height: 3
            radius: 2
            color: isla.th.pri
        }

        Row {
            id: fila
            height: parent.height

            Repeater {
                id: botones
                // Por cantidad: así los puntos sobreviven a cada evento y la opacidad se anima.
                model: isla.espacios.length

                Item {
                    id: tag

                    required property int index
                    readonly property var ws: isla.espacios[index] || {}
                    readonly property var dot: B.dot(!!ws.occupied, !!ws.active, isla.style)
                    // Píldoras: cuánto se estira este espacio según dónde va la marca.
                    readonly property real stretch: B.stretch(index, tagX.value)
                    readonly property var pill: B.tagPill(stretch, !!ws.occupied)

                    objectName: "espacio" + index
                    width: isla.pills ? pill.box * isla.em : isla.bw
                    height: parent.height

                    // El punto o el número, sobre la forma.
                    Item {
                        anchors.fill: parent
                        opacity: isla.pills ? tag.pill.opacity : tag.dot.opacity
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
                            objectName: "punto" + tag.index
                            anchors.centerIn: parent
                            visible: !isla.numbers
                            width: (isla.pills ? tag.pill.w : .5) * isla.em
                            height: .5 * isla.em
                            radius: height / 2
                            color: isla.pills ? Qt.tint(isla.th.on, Qt.rgba(isla.th.pri.r, isla.th.pri.g, isla.th.pri.b, tag.stretch)) : Theme[tag.dot.color]
                        }

                        Text {
                            objectName: "numero" + tag.index
                            anchors.centerIn: parent
                            visible: isla.numbers
                            text: tag.ws.index || ""
                            color: Theme[tag.dot.color]
                            font: isla.font(700, .9)
                        }
                    }

                    MouseArea {
                        id: area
                        anchors.fill: parent
                        // Las vistas previas no responden al puntero.
                        enabled: isla.sample === null
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Core.focusWorkspace(tag.ws.id)
                    }

                    Island.Ease {
                        id: pop
                        goal: area.containsMouse ? 1.5 : isla.style === "rastro" && tag.ws.active ? 1.25 : 1
                    }
                }
            }
        }
    }
}
