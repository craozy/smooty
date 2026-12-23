import QtQuick
import "../core"

// Grupo de filas de Ajustes (`grp`), con su título.
Column {
    id: group

    // Sin título no se ve.
    property string title: ""
    // Las filas.
    default property alias content: rows.data

    // Un `Repeater` mete sus filas al final y recién después las acomoda en su lugar, sin
    // avisar: hay que volver a contar en la vuelta siguiente.
    property int _turno: 0

    // Las filas a la vista, para marcar la primera y la última.
    readonly property var _shown: {
        group._turno;
        const all = [];
        const shown = [];
        for (let i = 0; i < rows.children.length; i++) {
            const c = rows.children[i];
            // `instanceof` no lee `first`: la marca no vuelve a disparar la cuenta.
            if (!(c instanceof SetRow))
                continue;
            all.push(c);
            if (c.visible)
                shown.push(c);
        }
        return { all: all, shown: shown };
    }

    function _mark() {
        const shown = _shown.shown;
        for (const c of _shown.all) {
            c.first = c === shown[0];
            c.last = c === shown[shown.length - 1];
        }
    }

    width: parent ? parent.width : 30 * Config.em
    spacing: .5 * Config.em

    function _recontar() {
        _turno++;
    }

    on_ShownChanged: _mark()
    Component.onCompleted: _mark()

    Label {
        visible: group.title !== ""
        width: group.width
        leftPadding: .3 * Config.em
        text: group.title
        size: .92
        weight: 650
        dim: true
        wrapMode: Text.Wrap
    }

    Column {
        id: rows
        width: group.width
        spacing: 3
        onChildrenChanged: Qt.callLater(group._recontar)
    }
}
