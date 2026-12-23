import QtQuick
import "../core"
import "../core/spring.js" as S
import "bar.js" as B

// Una isla de la barra: una píldora de vidrio. Si es un botón, crece al pasar el puntero.
Item {
    id: pill

    // Los asigna Bar.
    property string output: ""
    property var window: null
    // Selectores que `fit()` escondió.
    property var cut: []

    // Los define cada isla.
    property bool shown: true
    property bool button: true
    property real pad: .85 * em
    property real gap: .5 * em
    // Ancho con todas sus partes, y hasta dónde se puede achicar.
    property real full: 2 * pad + row.implicitWidth
    property real min: full
    // Partes que `fit()` puede esconder: {selector: ancho que suman}.
    property var parts: ({})

    readonly property real em: Config.em
    // Letra de la barra: la elegida o, si no está instalada, Nunito.
    readonly property string family: Qt.fontFamilies().indexOf(Config.c.letra) >= 0 ? Config.c.letra : "Nunito"
    readonly property bool hovered: area.containsMouse
    readonly property bool pressed: area.pressed
    default property alias content: row.data

    signal activated

    // Ancho de la isla con estos contenidos; los null no cuentan.
    function natural(widths) {
        const w = widths.filter(v => v !== null);
        return 2 * pad + w.reduce((s, v) => s + v, 0) + gap * Math.max(0, w.length - 1);
    }

    function hides(sel) {
        return cut.indexOf(sel) >= 0;
    }

    function font(weight, size, tabular) {
        const f = { family: family, pixelSize: Math.round((size || .94) * em), weight: weight || 600 };
        if (tabular)
            f.features = { tnum: 1 };
        return Qt.font(f);
    }

    implicitWidth: full
    implicitHeight: Config.c.alto / 16 * em
    scale: crecer.value

    Rectangle {
        anchors.fill: parent
        radius: height / 2 * Math.min(1, Config.c.redondez / 100)
        // En la barra continua, el fondo lo pone Bar.
        color: Config.c.barra === "continua" ? "transparent" : Theme.glass
    }

    Row {
        id: row
        x: pill.pad
        anchors.verticalCenter: parent.verticalCenter
        spacing: pill.gap
    }

    MouseArea {
        id: area
        anchors.fill: parent
        enabled: pill.button
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: pill.activated()
    }

    Ease {
        id: crecer
        goal: !pill.button ? 1 : pill.pressed ? .95 : pill.hovered ? 1.04 : 1
    }

    // Un valor que va hacia `goal` con la curva `fast` del prototipo (transition de CSS con linear()).
    component Ease: QtObject {
        id: ease

        property real goal: 1
        readonly property real value: _from + (_to - _from) * B.sample(_curve.points, _p)

        property real _from: goal
        property real _to: goal
        property real _p: 1
        readonly property var _curve: S.easeCurve("fast", Motion.rebote, Motion.velocidad, Motion.still)
        readonly property NumberAnimation _anim: NumberAnimation {
            target: ease
            property: "_p"
            from: 0
            to: 1
            duration: ease._curve.duration
        }

        onGoalChanged: {
            // Sale de donde esté, como una transición de CSS interrumpida.
            const now = value;
            _anim.stop();
            _p = 0;
            _from = now;
            _to = goal;
            if (Motion.still)
                _p = 1;
            else
                _anim.start();
        }
    }
}
