import QtQuick
import "../core"
import "../widgets"
import "clip.js" as C
import "tools.js" as T
import "../core/iaf.js" as F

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
    // La entrada con las acciones con IA abiertas ({id, pinned}), o null.
    property var _magia: null
    readonly property bool magia: Config.c.ia.funciones.clip === 1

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

            Column {
                id: entrada

                required property var modelData
                required property int index
                // Lo que hizo la IA con esta entrada, si fue la última.
                readonly property var ia: IaExtras.clip.id === modelData.id && IaExtras.clip.pinned === modelData.pinned && IaExtras.clip.k !== "" ? IaExtras.clip : null
                readonly property bool abierta: !!view._magia && view._magia.id === modelData.id && view._magia.pinned === modelData.pinned

                width: view.width
                spacing: .2 * Config.em

                ClipRow {
                    objectName: "fila"
                    width: view.width
                    item: entrada.modelData
                    selected: entrada.index === view.sel
                    magic: view.magia && F.clipable(entrada.modelData)
                    magicOpen: entrada.abierta
                    onClicked: view._copy(entrada.modelData)
                    onPin: Core.clipPin(entrada.modelData.id, entrada.modelData.pinned)
                    onMagicClicked: view._magia = entrada.abierta ? null : { id: entrada.modelData.id, pinned: entrada.modelData.pinned }
                }

                // Traducir, resumir, corregir y más formal, como `.cbx`.
                Flow {
                    objectName: "acciones"
                    x: 4 * Config.em
                    width: view.width - x - .4 * Config.em
                    visible: entrada.abierta
                    spacing: .35 * Config.em
                    bottomPadding: .35 * Config.em

                    Repeater {
                        model: F.CLIP

                        Btn {
                            required property var modelData

                            objectName: "accion-" + modelData[0]
                            height: 2.5 * Config.em
                            text: I18n.t(modelData[1])
                            onClicked: {
                                view._magia = null;
                                IaExtras.clipAction(entrada.modelData, modelData[0]);
                            }
                        }
                    }
                }

                // Lo que hizo: pensando, el resultado (ya copiado) con su motor, o el error.
                Row {
                    objectName: "resultado-ia"
                    x: 4 * Config.em
                    width: view.width - x - .4 * Config.em
                    visible: !!entrada.ia
                    spacing: .45 * Config.em
                    bottomPadding: .4 * Config.em

                    Label {
                        objectName: "pensando-ia"
                        visible: !!entrada.ia && entrada.ia.busy
                        text: I18n.t("Pensando…")
                        dim: true
                        size: .86
                        weight: 650
                    }

                    Column {
                        visible: !!entrada.ia && !entrada.ia.busy
                        width: parent.width - (chipIa.visible ? chipIa.width + parent.spacing : 0)
                        spacing: .15 * Config.em

                        Label {
                            objectName: "texto-ia"
                            width: parent.width
                            visible: text !== ""
                            text: entrada.ia ? entrada.ia.out : ""
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            maximumLineCount: 3
                            elide: Text.ElideRight
                            weight: 600
                        }

                        Label {
                            objectName: "estado-ia"
                            width: parent.width
                            text: !entrada.ia ? "" : entrada.ia.error !== "" ? entrada.ia.error : I18n.t("Copiado · {0}", F.clipDone(entrada.ia.k, I18n.t))
                            color: entrada.ia && entrada.ia.error !== "" ? Theme.err : Theme.dim
                            size: .86
                            weight: 600
                            wrapMode: Text.Wrap
                        }
                    }

                    EngineChip {
                        id: chipIa
                        objectName: "chip-ia"
                        visible: !!entrada.ia && !entrada.ia.busy
                        engine: entrada.ia ? entrada.ia.engine : "none"
                    }
                }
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
