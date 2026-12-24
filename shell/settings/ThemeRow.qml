import QtQuick
import "../core"
import "../widgets"

// Una fila de "Usar los colores de la shell en": el nombre de la app y su interruptor
// (`temas[app]`). La línea de importación la agrega el núcleo solo; si no puede, el error
// sale acá.
SetRow {
    id: row

    // Clave de `temas` y de las filas que informa el núcleo.
    property string app: ""
    property string name: ""
    // La app se puede ofrecer (está instalada).
    property bool shown: true
    // Aclaración y error propios de la app, además del que trae su fila del núcleo.
    property string note: ""
    property string error: ""

    // La persona prendió o apagó el interruptor.
    signal toggled(bool on)

    readonly property bool on: Config.c.temas[app] === 1
    readonly property var _info: Core.themes.find(t => t.id === app) || null
    readonly property string _error: [error, on && _info ? _info.msg : ""].filter(m => m !== "").join("\n")

    objectName: "tema-" + app
    visible: shown
    label: name
    desc: I18n.msg(_error) || note
    descColor: _error !== "" ? Theme.err : Theme.dim

    Switch {
        objectName: "interruptor"
        checked: row.on
        onToggled: {
            const value = !row.on;
            Config.set("temas", Object.assign({}, Config.c.temas, { [row.app]: value ? 1 : 0 }));
            row.toggled(value);
        }
    }
}
