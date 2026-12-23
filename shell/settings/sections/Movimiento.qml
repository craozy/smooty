import QtQuick
import "../../core"
import "../../widgets" as W

// Ajustes → Movimiento: el resorte de las animaciones y el movimiento reducido.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    spacing: 1.4 * Config.em

    function _cerrarDemo() {
        if (Panels.current === "dash")
            Panels.close();
    }

    // Si la sección se va antes, la isla no queda abierta.
    Component.onDestruction: if (demo.running) _cerrarDemo()

    Timer {
        id: demo
        interval: 1100
        onTriggered: seccion._cerrarDemo()
    }

    W.Group {
        width: parent.width
        title: "Resorte"

        W.SetRow {
            full: true

            W.RangeOpt {
                label: "Rebote"
                key: "rebote"
                max: 90
                unit: " %"
            }
        }

        W.SetRow {
            full: true

            W.RangeOpt {
                label: "Velocidad"
                key: "velocidad"
                min: 40
                max: 200
                unit: " %"
            }
        }

        W.SetRow {
            label: "Probar"
            desc: "Abre y cierra la isla central"

            W.Btn {
                objectName: "probar"
                text: "Probar"
                kind: "p"
                onClicked: {
                    Panels.toggle("dash", Settings.screen);
                    demo.restart();
                }
            }
        }
    }

    W.Group {
        width: parent.width
        title: "Accesibilidad"

        W.SetRow {
            label: "Movimiento reducido"
            desc: "Los cambios son inmediatos"

            W.Switch {
                objectName: "calma"
                checked: Config.c.calma === "si"
                onToggled: Config.set("calma", checked ? "no" : "si")
            }
        }
    }
}
