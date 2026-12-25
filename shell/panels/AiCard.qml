import QtQuick
import "../core"
import "../widgets"

// Lo que hizo el asistente o lo que pide confirmar, como `cardH` del prototipo: confirmar
// (Cancelar o hacerlo), hecho (con Deshacer si se puede), deshecho, cancelado o configurar un
// motor. `i` es el mensaje de Ia.msgs.
Rectangle {
    id: tj

    readonly property var th: Theme.of(tj)
    readonly property real em: Config.em

    property int i: -1
    // 'conf', 'done', 'undone', 'no' o 'cfg'.
    property string card: ""
    property string ct: ""
    property string ok: ""
    property string ci: ""
    property bool undo: false
    readonly property bool apagada: card === "undone" || card === "no"

    objectName: "tarjeta"
    implicitHeight: filas.height + em
    radius: em * Config.c.redondez / 100
    color: th.s2

    Column {
        id: filas
        x: .85 * tj.em
        y: .5 * tj.em
        width: tj.width - 1.35 * tj.em
        spacing: .4 * tj.em

        Row {
            spacing: .6 * tj.em

            Loader {
                id: glifo
                active: Ia.iconos
                visible: active
                anchors.verticalCenter: parent.verticalCenter
                source: "../bar/Icon.qml"
                onLoaded: {
                    item.text = Qt.binding(() => tj.card === "conf" ? tj.ci || "help" : tj.card === "done" ? "check_circle" : tj.card === "undone" ? "undo" : tj.card === "no" ? "block" : "tune");
                    item.color = Qt.binding(() => tj.apagada ? tj.th.dim : tj.th.pri);
                }
            }

            Label {
                objectName: "texto-tarjeta"
                width: filas.width - (glifo.active ? glifo.width + .6 * tj.em : 0)
                anchors.verticalCenter: parent.verticalCenter
                text: tj.card === "done" ? I18n.t("Hecho: {0}", tj.ct) : tj.card === "undone" ? I18n.t("Deshecho: {0}", tj.ct) : tj.card === "no" ? I18n.t("Cancelado. No cambié nada.") : tj.ct
                wrapMode: Text.Wrap
                weight: 650
                color: tj.apagada ? tj.th.dim : tj.th.on
            }
        }

        Row {
            anchors.right: parent.right
            spacing: .4 * tj.em
            visible: tj.card === "conf" || tj.card === "cfg" || tj.card === "done" && tj.undo

            Btn {
                objectName: "cancelar"
                visible: tj.card === "conf"
                text: I18n.t("Cancelar")
                onClicked: Ia.confirm(tj.i, false)
            }

            Btn {
                objectName: "confirmar"
                visible: tj.card === "conf"
                kind: "p"
                text: tj.ok
                onClicked: Ia.confirm(tj.i, true)
            }

            Btn {
                objectName: "deshacer"
                visible: tj.card === "done" && tj.undo
                kind: "t"
                icon: Ia.iconos ? "undo" : ""
                text: I18n.t("Deshacer")
                onClicked: Ia.undo(tj.i)
            }

            Btn {
                objectName: "abrir-ajustes"
                visible: tj.card === "cfg"
                kind: "t"
                text: I18n.t("Abrir ajustes")
                onClicked: Settings.open("ia", "")
            }
        }
    }
}
