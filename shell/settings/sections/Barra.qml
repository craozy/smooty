import QtQuick
import "../../core"
import "../../widgets" as W
import ".."

// Ajustes → Barra superior: el editor de módulos y la forma de la barra.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    readonly property var c: Config.c

    spacing: 1.4 * Config.em

    BarEditor {
        objectName: "editor"
        width: parent.width
        overlay: seccion.win && seccion.win.overlay ? seccion.win.overlay : null
    }

    W.Group {
        objectName: "forma"
        width: parent.width
        title: I18n.t("Forma")

        W.SetRow {
            label: I18n.t("Estilo")

            W.Seg {
                options: [["islas", I18n.t("Islas")], ["continua", I18n.t("Continua")]]
                current: seccion.c.barra
                onPicked: v => Config.set("barra", v)
            }
        }

        W.SetRow {
            label: I18n.t("Posición")

            W.Seg {
                options: [["arriba", I18n.t("Arriba")], ["abajo", I18n.t("Abajo")]]
                current: seccion.c.lugar
                onPicked: v => Config.set("lugar", v)
            }
        }

        W.SetRow {
            label: I18n.t("Al abrir un panel")

            W.Seg {
                options: [["transforma", I18n.t("La isla se transforma")], ["desprende", I18n.t("Se desprende")]]
                current: seccion.c.abrir
                onPicked: v => Config.set("abrir", v)
            }
        }

        W.SetRow {
            label: I18n.t("Divisor en las islas compartidas")
            desc: I18n.t("Una línea fina entre los módulos que comparten isla")

            W.Switch {
                objectName: "sw-divisor"
                checked: seccion.c.divisor === "si"
                onToggled: Config.set("divisor", checked ? "no" : "si")
            }
        }

        W.SetRow {
            full: true

            W.RangeOpt {
                label: I18n.t("Alto")
                key: "alto"
                min: 30
                max: 56
                unit: " px"
            }
        }

        W.SetRow {
            full: true

            W.RangeOpt {
                label: I18n.t("Separación con los bordes")
                key: "separacion"
                min: 2
                max: 20
                unit: " px"
            }
        }
    }
}
