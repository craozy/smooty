pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io
import "config.js" as C

// Ajustes guardados en ~/.config/smooty/config.json.
Singleton {
    id: root

    readonly property string dir: Quickshell.env("HOME") + "/.config/smooty"
    // Siempre saneado; para cambiarlo, usar set().
    property var c: C.sanitize(null)
    // Tamaño de letra base, en píxeles.
    property real em: 16 * c.escala / 100

    // Ya se intentó leer config.json, y si se pudo, `c` ya lo tiene.
    readonly property bool leido: _leido
    property bool _leido: false

    function set(key, value) {
        const next = Object.assign({}, c);
        next[key] = value;
        c = C.sanitize(next);
        guardar.restart();
    }

    function _aplicar(text) {
        // Un cambio sin guardar le gana a lo que haya en el disco.
        if (guardar.running)
            return;
        const next = C.sanitize(text);
        if (JSON.stringify(next) !== JSON.stringify(c))
            c = next;
    }

    Binding { target: Motion; property: "rebote"; value: root.c.rebote }
    Binding { target: Motion; property: "velocidad"; value: root.c.velocidad }
    Binding { target: Motion; property: "still"; value: root.c.calma === "si" }

    FileView {
        id: archivo
        path: root.dir + "/config.json"
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            root._aplicar(text());
            root._leido = true;
        }
        onLoadFailed: error => {
            // Solo en el primer arranque: si desaparece después, se conserva lo que hay.
            if (!root._leido && error === FileViewError.FileNotFound)
                guardar.restart();
            root._leido = true;
        }
        // Recargar vuelve a armar la vigilancia, que no existe si el archivo no estaba.
        onSaved: reload()
        onSaveFailed: error => console.warn("No se pudo guardar config.json:", FileViewError.toString(error))
    }

    Timer {
        id: guardar
        interval: 300
        onTriggered: archivo.setText(JSON.stringify(root.c, null, 1))
    }

    Component.onCompleted: Quickshell.execDetached(["mkdir", "-p", root.dir])
}
