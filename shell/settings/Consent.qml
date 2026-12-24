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

    // El archivo personal que dice el núcleo, con `~` por la carpeta personal.
    function personal(path) {
        if (!path)
            return I18n.t("tu archivo personal");
        return Config.home && path.indexOf(Config.home + "/") === 0 ? "~" + path.slice(Config.home.length) : path;
    }

    objectName: "permiso"
    visible: G.supported(Core.compositor) && (no || preguntar)

    SetRow {
        label: permiso.no ? I18n.t("Smooty no maneja la configuración de {0}.", permiso.nombre) : I18n.t("Smooty quiere manejar la configuración de {0}", permiso.nombre)
        desc: permiso.preguntar ? I18n.t("Tu configuración de {0} tiene cambios tuyos. Smooty guarda una copia y la reemplaza. Lo tuyo podés pasarlo a {1}.", permiso.nombre, permiso.personal(Core.compositorConfig.personal)) : ""

        Btn {
            objectName: "reemplazar"
            visible: permiso.preguntar
            kind: "p"
            text: I18n.t("Reemplazar")
            onClicked: Gen.accept()
        }

        Btn {
            objectName: "ahora-no"
            visible: permiso.preguntar
            text: I18n.t("Ahora no")
            onClicked: Gen.decline()
        }

        Btn {
            objectName: "dejar"
            visible: permiso.no
            kind: "p"
            text: I18n.t("Dejar que la maneje")
            onClicked: {
                Config.set("generar", "");
                Gen.accept();
            }
        }
    }
}
