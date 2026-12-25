import QtQuick
import Quickshell
import Quickshell.Io
import "../core"
import "../core/core.js" as K
import "../settings"
import "../settings/chooser.js" as Ch

// Suma una imagen (o un video corto o GIF) de la persona a la carpeta de fondos: la elige con el selector del sistema, o
// la recibe, y la copia. No la pone de fondo: avisa con `added`.
Item {
    id: add

    // La carpeta de fondos, según el núcleo; vacía hasta que conteste.
    readonly property string carpeta: Core.wallpapers.dir

    // Quedó copiada en `path`.
    signal added(string path)

    function pick() {
        chooser.pick("imagen");
    }

    // Lo que se soltó encima: la primera dirección es la que vale.
    function take(urls) {
        const url = urls.length > 0 ? String(urls[0]) : "";
        if (url.startsWith("file://"))
            copy(K.localPath(url));
        else
            _fallo();
    }

    // Copia la imagen a la carpeta, sin pisar nada (ver chooser.js).
    function copy(src) {
        if (!/\.(jpe?g|png|webp|gif|mp4|webm|mkv)$/i.test(src)) {
            _fallo();
            return;
        }
        if (carpeta === "" || copia.running)
            return;
        copia.command = Ch.copyCommand(src, carpeta);
        copia.running = true;
    }

    function _fallo() {
        Notifs.push({
            id: 0,
            summary: I18n.t("No pude abrir la imagen"),
            body: I18n.t("Probá con un JPG, PNG o WebP, un GIF o un video corto"),
            symbol: "broken_image"
        }, null);
    }

    Process {
        id: copia
        stdout: StdioCollector {
            id: copiada
        }
        onExited: code => {
            if (code === 0 && copiada.text !== "")
                add.added(copiada.text);
            else
                add._fallo();
        }
    }

    Chooser {
        id: chooser
        onChosen: path => add.copy(path)
        // Sin selector, se abre la carpeta para que la persona la copie a mano.
        onUnavailable: {
            if (add.carpeta !== "")
                Quickshell.execDetached(["xdg-open", add.carpeta]);
        }
    }
}
