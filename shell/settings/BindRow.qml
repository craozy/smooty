import QtQuick
import "../core"
import "../widgets"
import "keys.js" as K

// Una fila de Atajos: la acción y su combinación en un botón. Si otra fila usa la misma
// combinación, lo dice en rojo.
SetRow {
    id: fila

    // La fila de `keys.js current`.
    property var row: ({ label: "", keys: "", group: "", mods_only: false })
    // La etiqueta de la otra fila que usa la misma combinación; vacía si ninguna.
    property string dupe: ""
    property bool capturing: false

    signal picked

    objectName: "atajo-" + row.id
    label: row.label
    desc: dupe !== "" ? "También la usa " + dupe : ""
    descColor: Theme.err

    Btn {
        objectName: "boton"
        kind: fila.capturing ? "p" : ""
        text: fila.capturing ? "Presioná las teclas…" : K.shown(fila.row)
        onClicked: fila.picked()
    }
}
