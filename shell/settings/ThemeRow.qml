import QtQuick
import "../core"
import "../widgets"

// Una fila de "Usar los colores de la shell en". Sin `question`, el nombre de la app y su
// interruptor (`temas[app]`); con `question`, la pregunta por la línea de importación, que va
// debajo. Son dos filas sueltas para que Group les dé forma.
SetRow {
    id: row

    // Clave de `temas` y de las filas que informa el núcleo.
    property string app: ""
    property string name: ""
    property bool question: false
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
    // El archivo donde iría la línea, relativo a la carpeta personal.
    readonly property string _file: {
        const file = _info ? _info.file : "";
        return file.startsWith(Config.home + "/") ? "~" + file.slice(Config.home.length) : file;
    }
    // En GTK la línea va en los dos archivos; el núcleo informa el de 3.0.
    readonly property string _files: app === "gtk" ? _file + " y " + _file.replace("/gtk-3.0/", "/gtk-4.0/") : _file
    readonly property bool _asks: on && _file !== "" && !_info.linked && Config.c.sinLinea.indexOf(app) < 0

    objectName: (question ? "linea-" : "tema-") + app
    visible: shown && (!question || _asks)
    label: question ? "¿Agregar la línea en " + _files + "?" : name
    desc: question ? "" : _error || note
    descColor: !question && _error !== "" ? Theme.err : Theme.dim

    Switch {
        objectName: "interruptor"
        visible: !row.question
        checked: row.on
        onToggled: {
            const value = !row.on;
            Config.set("temas", Object.assign({}, Config.c.temas, { [row.app]: value ? 1 : 0 }));
            row.toggled(value);
        }
    }

    Btn {
        objectName: "si"
        visible: row.question
        kind: "p"
        text: "Sí"
        onClicked: Core.themeLink(row.app)
    }

    Btn {
        objectName: "no"
        visible: row.question
        text: "No"
        onClicked: Config.set("sinLinea", Config.c.sinLinea.concat(row.app))
    }
}
