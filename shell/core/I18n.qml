pragma Singleton
import QtQuick
import Quickshell
import "../i18n/i18n.js" as I

// Los textos de la shell en el idioma elegido en Ajustes → Sistema (`lengua`). Una vinculación
// que llama a estas funciones se actualiza sola al cambiar de idioma.
Singleton {
    id: root

    readonly property string system: Quickshell.env("LC_ALL") || Quickshell.env("LC_MESSAGES") || Quickshell.env("LANG") || ""
    readonly property string lang: I.resolve(Config.c.lengua, system)

    // `text` está en español; `args` reemplaza sus {0}, {1}…
    function t(text, ...args) {
        return I.tr(root.lang, text, args);
    }

    // Un mensaje ya armado en español, como los del núcleo.
    function msg(text) {
        return I.message(root.lang, text);
    }

    function keys(combo) {
        return I.keys(root.lang, combo);
    }

    // Las opciones [valor, texto] de un `Seg` o un `Select`, con sus textos traducidos.
    function opts(list) {
        return list.map(o => [o[0], root.t(o[1])]);
    }
}
