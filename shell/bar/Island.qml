import QtQuick
import "../core"
import "../widgets" as W

// Una isla de la barra: una píldora de vidrio. Si es un botón, crece al pasar el puntero.
Item {
    id: pill

    readonly property var th: Theme.of(pill)

    // Los asigna Bar.
    property string output: ""
    property var window: null
    // Selectores que `fit()` escondió.
    property var cut: []
    // Lo asigna PanelHost: hay un panel que salió de esta isla.
    property bool morphed: false
    // Los asigna Bar: comparte isla con sus vecinos (el fondo lo pone Shared, debajo) y dónde
    // está en ella: 'solo', 'first', 'middle' o 'last'. Si se pega a la anterior, lleva el divisor.
    property bool grouped: false
    property string edge: "solo"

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
    // Color del fondo. En Continua y en Notch lo pone Bar; en una isla compartida, Shared.
    property color tint: !islas || grouped ? "transparent" : pill.th.glass

    // Cada módulo tiene su fondo: ni en Continua ni en Notch.
    readonly property bool islas: Config.c.barra === "islas"
    // Está en el centro del notch: el que crece con el puntero es el notch.
    property bool inNotch: false
    readonly property real em: Config.em
    readonly property string family: Theme.family
    // El contenido sin el fondo: lo que copia el fantasma del panel.
    readonly property Item face: row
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
        objectName: "fondo"
        anchors.fill: parent
        radius: height / 2 * Math.min(1, Config.c.redondez / 100)
        color: pill.tint
        // Con `transforma` el panel ocupa el lugar de la isla; su contenido lo esconde el fantasma.
        opacity: pill.morphed && Config.c.abrir === "transforma" ? 0 : 1
    }

    Row {
        id: row
        x: pill.pad
        anchors.verticalCenter: parent.verticalCenter
        spacing: pill.gap
    }

    // La línea finita entre dos módulos de una isla compartida, como `.jl::after` del prototipo.
    Rectangle {
        objectName: "divisor"
        visible: (pill.edge === "middle" || pill.edge === "last") && Config.c.divisor === "si" && islas
        y: parent.height * .28
        width: 1
        height: parent.height * .44
        radius: .5
        color: Qt.rgba(pill.th.dim.r, pill.th.dim.g, pill.th.dim.b, .45)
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
        kind: "fast"
        goal: !pill.button ? 1 : pill.pressed ? .95 : pill.hovered && !pill.inNotch ? 1.04 : 1
    }

    // La curva `fast` de las piezas; Tags la usa como `Island.Ease`.
    component Ease: W.Ease {}
}
