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
    readonly property bool notch: c.barra === "notch"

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
                options: [["islas", I18n.t("Islas")], ["continua", I18n.t("Continua")], ["notch", I18n.t("Notch")]]
                current: seccion.c.barra
                onPicked: v => Config.set("barra", v)
            }
        }

        W.SetRow {
            objectName: "costados"
            visible: seccion.notch
            label: I18n.t("A los costados")
            desc: I18n.t("Sueltos sobre el fondo, como en un celular, o en una pestaña por esquina")

            W.Seg {
                options: [["pestanas", I18n.t("Pestañas")], ["sueltos", I18n.t("Sueltos")]]
                current: seccion.c.costados
                onPicked: v => Config.set("costados", v)
            }
        }

        W.SetRow {
            objectName: "ncolor"
            visible: seccion.notch
            label: I18n.t("Color del notch")

            W.Seg {
                options: [["negro", I18n.t("Negro")], ["tema", I18n.t("Del tema")]]
                current: seccion.c.ncolor
                onPicked: v => Config.set("ncolor", v)
            }
        }

        W.SetRow {
            objectName: "nancho"
            visible: seccion.notch
            full: true

            W.RangeOpt {
                label: I18n.t("Ancho mínimo del notch")
                key: "nancho"
                min: 160
                max: 420
                unit: " px"
            }
        }

        W.SetRow {
            objectName: "lente"
            visible: seccion.notch
            label: I18n.t("Cámara y parlante")
            desc: I18n.t("Un detalle dibujado, sin función")

            W.Switch {
                objectName: "sw-lente"
                checked: seccion.c.lente === "si"
                onToggled: Config.set("lente", checked ? "no" : "si")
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
