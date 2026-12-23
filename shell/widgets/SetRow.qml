import QtQuick
import "../core"

// Fila de Ajustes (`rw`/`rx`): texto a la izquierda y el control a la derecha. Si no entran
// juntos, el control baja a otra línea de ancho entero.
Item {
    id: row

    property string label: ""
    property string desc: ""
    property color descColor: Theme.dim
    // Ícono a la izquierda; vacío, sin ícono.
    property string icon: ""
    // Como `rx`: solo el contenido, de ancho entero.
    property bool full: false
    // Los marca Group: primera y última fila a la vista.
    property bool first: false
    property bool last: false
    // El control.
    default property alias content: control.data

    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    readonly property real padX: 1.1 * em
    readonly property real padY: .8 * em
    readonly property real gap: em
    readonly property real inner: width - 2 * padX
    readonly property real _icon: icon !== "" ? circle.width + gap : 0
    // Lo que pide el control puesto en una sola línea.
    readonly property real _need: {
        let sum = 0;
        let n = 0;
        for (let i = 0; i < control.children.length; i++) {
            const c = control.children[i];
            if (!c.visible)
                continue;
            sum += c.implicitWidth > 0 ? c.implicitWidth : c.width;
            n++;
        }
        return n > 0 ? Math.ceil(sum) + (n - 1) * gap : 0;
    }
    readonly property bool _wraps: !full && _need > 0 && _icon + 12 * em + gap + _need > inner
    readonly property real _head: full ? 0 : Math.max(texts.height, icon !== "" ? circle.height : 0, _wraps ? 0 : control.height)
    readonly property real _block: full ? control.height : _head + (_wraps ? gap + control.height : 0)
    readonly property real _top: (height - _block) / 2

    width: parent ? parent.width : implicitWidth
    implicitWidth: 2 * padX + (full ? _need : _icon + 12 * em + (_need > 0 ? gap + _need : 0))
    implicitHeight: Math.max(3.9 * em, _block + 2 * padY)

    // Qt 6.4 no tiene radios por esquina: cada mitad es un rectángulo recortado.
    component Half: Item {
        id: half

        property bool lower: false
        property bool outer: false

        y: lower ? Math.round(row.height / 2) : 0
        width: row.width
        height: lower ? row.height - y : Math.round(row.height / 2)
        clip: true

        Rectangle {
            y: -half.y
            width: row.width
            height: row.height
            radius: (half.outer ? 1.4 : .4) * row.rk * row.em
            color: Theme.s1
        }
    }

    Half {
        outer: row.first
    }

    Half {
        lower: true
        outer: row.last
    }

    IconCircle {
        id: circle
        visible: !row.full && row.icon !== ""
        x: row.padX
        y: row._top + (row._head - height) / 2
        icon: row.icon
    }

    Column {
        id: texts
        objectName: "texto"
        visible: !row.full
        x: row.padX + row._icon
        y: row._top + (row._head - height) / 2
        width: Math.max(0, row.inner - row._icon - (row._wraps || row._need === 0 ? 0 : row.gap + row._need))

        Label {
            visible: row.label !== ""
            width: parent.width
            text: row.label
            weight: 700
            wrapMode: Text.Wrap
        }

        Label {
            visible: row.desc !== ""
            width: parent.width
            text: row.desc
            size: .86
            color: row.descColor
            wrapMode: Text.Wrap
        }
    }

    Flow {
        id: control
        x: row.full || row._wraps ? row.padX : row.width - row.padX - width
        y: row.full ? row._top : row._wraps ? row._top + row._head + row.gap : row._top + (row._head - height) / 2
        width: row.full || row._wraps ? row.inner : row._need
        spacing: row.gap
    }
}
