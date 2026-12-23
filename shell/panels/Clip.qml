import QtQuick
import "../core"
import "../widgets"
import "clip.js" as C
import "tools.js" as T

// El portapapeles con historial y fijados, como `clip()`. Se maneja con el teclado igual que
// el lanzador, y Supr borra la entrada elegida.
Column {
    id: view

    // Lo pone PanelHost: {name, transient, close}.
    property var panel: null

    // La fila elegida.
    property int sel: 0
    readonly property var rows: C.rows(Core.clip, search.text)

    spacing: .9 * Config.em

    // Si la lista se achica (se borró algo), la elección no se va del final.
    onRowsChanged: {
        if (sel >= rows.length)
            sel = Math.max(0, rows.length - 1);
    }

    Component.onCompleted: {
        // El historial se lista solo mientras se mira.
        Core.watch("clip");
        search.forceActiveFocus();
    }
    Component.onDestruction: Core.unwatch("clip")

    function _copy(row) {
        if (!row)
            return;
        Core.clipCopy(row.id, row.pinned);
        if (panel)
            panel.close();
    }

    Head {
        width: view.width
        title: "Portapapeles"
    }

    Field {
        id: search
        objectName: "buscar"
        width: view.width
        icon: "search"
        placeholder: "Buscar en el historial"
        passDelete: true
        onTextChanged: view.sel = 0
        onAccepted: view._copy(view.rows[view.sel])
        onDeletePressed: {
            const row = view.rows[view.sel];
            if (row)
                Core.clipDelete(row.id, row.pinned);
        }
        Keys.onUpPressed: view.sel = T.step(view.sel, view.rows.length, -1)
        Keys.onDownPressed: view.sel = T.step(view.sel, view.rows.length, 1)
    }

    Column {
        width: view.width
        spacing: .2 * Config.em
        visible: view.rows.length > 0

        Repeater {
            model: view.rows

            ClipRow {
                required property var modelData
                required property int index

                objectName: "fila"
                width: view.width
                item: modelData
                selected: index === view.sel
                onClicked: view._copy(modelData)
                onPin: Core.clipPin(modelData.id, modelData.pinned)
            }
        }
    }

    // Sin cliphist no hay historial, pero los fijados se siguen viendo.
    Empty {
        objectName: "sin-historial"
        width: view.width
        visible: !!Core.clip && !Core.clip.available
        text: "Para tener historial hace falta cliphist."
    }

    Empty {
        objectName: "vacio"
        width: view.width
        visible: !!Core.clip && view.rows.length === 0 && (Core.clip.available || Core.clip.pins.length > 0)
        text: "Nada copiado coincide."
    }
}
