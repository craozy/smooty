import QtQuick
import "../core"
import "../widgets"

// El último error del núcleo de `fuente` (Core.errores), con un botón para cerrarlo. Lo usa
// cada sección para sus fuentes: así se ve al abrirla aunque haya llegado con ella cerrada.
Group {
    id: fallo

    property string fuente: ""
    readonly property string msg: Core.errores[fuente] || ""

    objectName: "fallo-" + fuente
    width: parent ? parent.width : 0
    visible: msg !== ""

    SetRow {
        objectName: "fallo-" + fallo.fuente + "-fila"
        desc: I18n.msg(fallo.msg)
        descColor: Theme.err

        Btn {
            objectName: "fallo-" + fallo.fuente + "-cerrar"
            text: I18n.t("Cerrar")
            onClicked: Core.clearError(fallo.fuente)
        }
    }
}
