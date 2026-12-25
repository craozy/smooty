import QtQuick
import "../core"

// Fila de Ajustes (`rw`/`rx`): texto a la izquierda y el control a la derecha. Si no entran
// juntos, el control baja a otra línea de ancho entero.
Item {
    id: row

    readonly property var th: Theme.of(row)

    property string label: ""
    property string desc: ""
    property color descColor: row.th.dim
    // `Text.PlainText` para lo que escribió la persona o llega de afuera.
    property int textFormat: Text.AutoText
    // Ícono a la izquierda; vacío, sin ícono.
    property string icon: ""
    // Como `rx`: solo el contenido, de ancho entero.
    property bool full: false
    // Atenuada (como `.rof`): el texto y los controles a .45; el fondo de la fila, no.
    property bool dim: false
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
    // Los controles que ocupan lugar (un Repeater, por ejemplo, no).
    readonly property var _controls: {
        const list = [];
        for (let i = 0; i < control.children.length; i++) {
            const c = control.children[i];
            if (c.visible && c.width > 0 && c.height > 0)
                list.push(c);
        }
        return list;
    }
    // Lo que miden los controles puestos en una sola línea.
    readonly property real _need: {
        const sum = _controls.reduce((s, c) => s + c.width, 0);
        return _controls.length > 0 ? Math.ceil(sum) + (_controls.length - 1) * gap : 0;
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
            color: row.th.s1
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
        opacity: row.dim ? .45 : 1
        x: row.padX
        y: row._top + (row._head - height) / 2
        icon: row.icon
    }

    Column {
        id: texts
        objectName: "texto"
        visible: !row.full
        opacity: row.dim ? .45 : 1
        x: row.padX + row._icon
        y: row._top + (row._head - height) / 2
        width: Math.max(0, row.inner - row._icon - (row._wraps || row._need === 0 ? 0 : row.gap + row._need))

        Label {
            visible: row.label !== ""
            width: parent.width
            text: row.label
            textFormat: row.textFormat
            weight: 700
            wrapMode: Text.Wrap
        }

        Label {
            visible: row.desc !== ""
            width: parent.width
            text: row.desc
            textFormat: row.textFormat
            size: .86
            color: row.descColor
            wrapMode: Text.Wrap
        }
    }

    // Ocupa siempre todo el ancho, para que un control con `width: parent.width` no dependa de
    // lo que él mismo mide. Los controles se acomodan como con `flex-wrap` y `align-items: center`:
    // a la derecha si van junto al texto, a la izquierda si van solos en su línea.
    Item {
        id: control

        readonly property bool toRight: !row.full && !row._wraps
        // Dónde va cada control, según sus medidas.
        readonly property var places: {
            const lines = [];
            let line = null;
            for (const c of row._controls) {
                if (line && line.width + row.gap + c.width <= width + 1) {
                    line.items.push(c);
                    line.width += row.gap + c.width;
                    line.height = Math.max(line.height, c.height);
                } else {
                    line = { items: [c], width: c.width, height: c.height };
                    lines.push(line);
                }
            }
            const list = [];
            let y = 0;
            for (const l of lines) {
                let x = toRight ? width - l.width : 0;
                for (const c of l.items) {
                    list.push({ item: c, x: x, y: y + (l.height - c.height) / 2 });
                    x += c.width + row.gap;
                }
                y += l.height + row.gap;
            }
            return { list: list, height: Math.max(0, y - row.gap) };
        }

        function place() {
            for (const p of places.list) {
                p.item.x = p.x;
                p.item.y = p.y;
            }
        }

        // En una sola capa: si no, se ven las piezas encimadas de cada control.
        opacity: row.dim ? .45 : 1
        layer.enabled: row.dim
        x: row.padX
        y: row.full ? row._top : row._wraps ? row._top + row._head + row.gap : row._top + (row._head - height) / 2
        width: Math.max(0, row.inner)
        height: places.height

        onPlacesChanged: place()
        Component.onCompleted: place()
    }
}
