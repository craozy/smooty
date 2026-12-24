import QtQuick
import "../core"
import "../widgets"
import "shot.js" as S

// Elegir un área arrastrando, como `#shot` del prototipo: oscurece la pantalla y deja a la
// vista lo elegido, con su medida. No sabe de ventanas: la pone ShotOverlay.
Item {
    id: area

    // Se está eligiendo: si no, no se ve nada.
    property bool active: false

    signal chosen(real x, real y, real w, real h)
    signal cancelled

    readonly property real em: Config.em
    readonly property color sombra: "#77000000"
    // Donde se apretó, y lo elegido; null si no se está arrastrando.
    property var _desde: null
    property var _sel: null

    visible: active
    focus: true

    onActiveChanged: _empezar()
    Component.onCompleted: _empezar()
    Keys.onEscapePressed: cancelled()

    function _empezar() {
        _desde = null;
        _sel = null;
        if (active)
            forceActiveFocus();
    }

    // El punto del mouse, sin salirse del monitor.
    function _punto(m) {
        return { x: Math.max(0, Math.min(width, m.x)), y: Math.max(0, Math.min(height, m.y)) };
    }

    Rectangle {
        anchors.fill: parent
        visible: !area._sel
        color: area.sombra
    }

    Rectangle {
        objectName: "ayuda"
        anchors.centerIn: parent
        visible: !area._sel
        width: ayuda.implicitWidth + 2.6 * area.em
        height: ayuda.implicitHeight + 1.6 * area.em
        radius: Math.min(2 * area.em, height / 2)
        color: Theme.surface

        Label {
            id: ayuda
            anchors.centerIn: parent
            text: I18n.t("Arrastrá para elegir un área. Esc cancela.")
            weight: 650
        }
    }

    // Lo de afuera: un borde enorme alrededor de lo elegido, como la sombra de 200vmax. Llega a
    // las esquinas y deja el hueco redondeado.
    Rectangle {
        readonly property real grosor: 2 * Math.max(area.width, area.height)

        visible: !!area._sel
        x: area._sel ? area._sel.x - grosor : 0
        y: area._sel ? area._sel.y - grosor : 0
        width: area._sel ? area._sel.w + 2 * grosor : 0
        height: area._sel ? area._sel.h + 2 * grosor : 0
        radius: .6 * area.em + grosor
        color: "transparent"
        border.width: grosor
        border.color: area.sombra
    }

    Item {
        visible: !!area._sel
        x: area._sel ? area._sel.x : 0
        y: area._sel ? area._sel.y : 0
        width: area._sel ? area._sel.w : 0
        height: area._sel ? area._sel.h : 0

        Rectangle {
            anchors.fill: parent
            anchors.margins: -2.5
            radius: .6 * area.em + 2.5
            color: "transparent"
            border.width: 2.5
            border.color: Theme.pri
        }

        Rectangle {
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.margins: .4 * area.em
            width: medida.implicitWidth + 1.2 * area.em
            height: medida.implicitHeight + .3 * area.em
            radius: Math.min(area.em, height / 2)
            color: Theme.pri

            Label {
                id: medida
                objectName: "medida"
                anchors.centerIn: parent
                text: area._sel ? S.label(area._sel) : ""
                color: Theme.onpri
                size: .86
                weight: 700
                tabular: true
            }
        }
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.CrossCursor
        onPressed: m => area._desde = area._punto(m)
        onPositionChanged: m => {
            if (area._desde)
                area._sel = S.rect(area._desde, area._punto(m));
        }
        onReleased: m => {
            if (!area._desde)
                return;
            const r = S.rect(area._desde, area._punto(m));
            area._desde = null;
            area._sel = null;
            if (S.valid(r))
                area.chosen(r.x, r.y, r.w, r.h);
        }
        onCanceled: area._empezar()
    }
}
