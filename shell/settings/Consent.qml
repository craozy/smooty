import QtQuick
import "../core"
import "../widgets"
import "../core/gen.js" as G

// El permiso para que Smooty maneje la configuración del compositor: la tarjeta cuando el núcleo
// encontró cambios de la persona (`preguntar`), o el aviso de que no la maneja (`generar` 'no').
Group {
    id: permiso

    readonly property string nombre: G.pretty(Core.compositor)
    readonly property bool no: Config.c.generar === "no"
    readonly property bool preguntar: !no && !!Core.compositorConfig && Core.compositorConfig.state === "preguntar"

    // El archivo personal, junto al principal y con `~` por la carpeta personal.
    function personal(path) {
        if (!path)
            return "tu archivo personal";
        const archivo = /\.lua$/.test(path) ? "personal.lua" : Core.compositor === "niri" ? "personal.kdl" : "personal.conf";
        const ruta = path.slice(0, path.lastIndexOf("/") + 1) + archivo;
        return Config.home && ruta.indexOf(Config.home + "/") === 0 ? "~" + ruta.slice(Config.home.length) : ruta;
    }

    objectName: "permiso"
    visible: G.supported(Core.compositor) && (no || preguntar)

    SetRow {
        label: permiso.no ? "Smooty no maneja la configuración de " + permiso.nombre + "." : "Smooty quiere manejar la configuración de " + permiso.nombre
        desc: permiso.preguntar ? "Tu configuración de " + permiso.nombre + " tiene cambios tuyos. Smooty guarda una copia y la reemplaza. Lo tuyo podés pasarlo a " + permiso.personal(Core.compositorConfig.path) + "." : ""

        Btn {
            objectName: "reemplazar"
            visible: permiso.preguntar
            kind: "p"
            text: "Reemplazar"
            onClicked: Gen.accept()
        }

        Btn {
            objectName: "ahora-no"
            visible: permiso.preguntar
            text: "Ahora no"
            onClicked: Gen.decline()
        }

        Btn {
            objectName: "dejar"
            visible: permiso.no
            kind: "p"
            text: "Dejar que la maneje"
            onClicked: {
                Config.set("generar", "");
                Gen.accept();
            }
        }
    }
}
