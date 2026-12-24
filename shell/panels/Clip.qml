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

    // La fila elegida y, si la persona la eligió con las flechas, a qué entrada corresponde
    // ({id, pinned}).
    property int sel: 0
    property var _elegida: null
    // Lo buscado. Se copia del campo recién después de olvidar la elegida.
    property string _busqueda: ""
    readonly property var rows: C.rows(Core.clip, _busqueda, I18n.t)

    spacing: .9 * Config.em

    function _elegir(i) {
        sel = i;
        const row = rows[i];
        _elegida = row ? { id: row.id, pinned: row.pinned } : null;
    }

    // Puede entrar otra copia con el panel abierto. Sin haber elegido nada queda la primera,
    // que es lo último que se copió (al abrir se ve un momento el historial anterior). Si se
    // eligió una, se la sigue; y si ya no está (se borró o se fijó), queda la que ocupó su lugar.
    onRowsChanged: {
        const e = _elegida;
        if (!e) {
            sel = 0;
            return;
        }
        const i = rows.findIndex(r => r.id === e.id && r.pinned === e.pinned);
        _elegir(i >= 0 ? i : Math.max(0, Math.min(sel, rows.length - 1)));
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
        title: I18n.t("Portapapeles")
    }

    Field {
        id: search
        objectName: "buscar"
        width: view.width
        icon: "search"
        placeholder: I18n.t("Buscar en el historial")
        passDelete: true
        onTextChanged: {
            view._elegida = null;
            view.sel = 0;
            view._busqueda = text;
        }
        onAccepted: view._copy(view.rows[view.sel])
        onDeletePressed: {
            const row = view.rows[view.sel];
            if (row)
                Core.clipDelete(row.id, row.pinned);
        }
        Keys.onUpPressed: view._elegir(T.step(view.sel, view.rows.length, -1))
        Keys.onDownPressed: view._elegir(T.step(view.sel, view.rows.length, 1))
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
        text: I18n.t("Para tener historial hace falta cliphist.")
    }

    Empty {
        objectName: "vacio"
        width: view.width
        visible: !!Core.clip && view.rows.length === 0 && (Core.clip.available || Core.clip.pins.length > 0)
        text: I18n.t("Nada copiado coincide.")
    }
}
