import QtQuick
import "../core"
import "widgets.js" as W

// El mes de `date`, como `.cal`: de lunes a domingo, con hoy sobre una forma pri.
Item {
    id: cal

    readonly property var th: Theme.of(cal)

    property var date: new Date()

    readonly property var cells: W.calendar(date)
    readonly property real em: Config.em
    readonly property real cw: width / 7

    implicitWidth: 7 * 2.6 * em
    implicitHeight: grid.implicitHeight

    Grid {
        id: grid
        width: cal.width
        columns: 7
        rowSpacing: .1 * cal.em

        Repeater {
            model: I18n.t("L M M J V S D").split(" ")

            Label {
                required property string modelData

                objectName: "cabecera"
                width: cal.cw
                height: 2 * cal.em
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                text: modelData
                size: .88
                dim: true
            }
        }

        Repeater {
            model: cal.cells

            Item {
                id: cell

                required property var modelData
                readonly property bool today: modelData.kind === "h"

                objectName: "dia"
                width: cal.cw
                height: 2 * cal.em
                opacity: modelData.kind === "o" ? .35 : 1

                Blob {
                    visible: cell.today
                    anchors.centerIn: parent
                    width: 2.3 * cal.em
                    height: width
                    n: 0
                    color: cal.th.pri
                }

                Label {
                    objectName: cell.today ? "hoy" : ""
                    anchors.fill: parent
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    text: cell.modelData.n
                    size: .88
                    weight: cell.today ? 800 : 500
                    color: cell.today ? cal.th.onpri : cal.th.on
                }
            }
        }
    }
}
