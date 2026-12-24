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
        title: "Forma"

        W.SetRow {
            label: "Estilo"

            W.Seg {
                options: [["islas", "Islas"], ["continua", "Continua"]]
                current: seccion.c.barra
                onPicked: v => Config.set("barra", v)
            }
        }

        W.SetRow {
            label: "Posición"

            W.Seg {
                options: [["arriba", "Arriba"], ["abajo", "Abajo"]]
                current: seccion.c.lugar
                onPicked: v => Config.set("lugar", v)
            }
        }

        W.SetRow {
            label: "Al abrir un panel"

            W.Seg {
                options: [["transforma", "La isla se transforma"], ["desprende", "Se desprende"]]
                current: seccion.c.abrir
                onPicked: v => Config.set("abrir", v)
            }
        }

        W.SetRow {
            label: "Divisor en las islas compartidas"
            desc: "Una línea fina entre los módulos que comparten isla"

            W.Switch {
                objectName: "sw-divisor"
                checked: seccion.c.divisor === "si"
                onToggled: Config.set("divisor", checked ? "no" : "si")
            }
        }

        W.SetRow {
            full: true

            W.RangeOpt {
                label: "Alto"
                key: "alto"
                min: 30
                max: 56
                unit: " px"
            }
        }

        W.SetRow {
            full: true

            W.RangeOpt {
                label: "Separación con los bordes"
                key: "separacion"
                min: 2
                max: 20
                unit: " px"
            }
        }
    }
}
