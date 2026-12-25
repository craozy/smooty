import QtQuick
import "../core"
import "../widgets"

// La etiqueta del motor que respondió, como `chipE` del prototipo: Local, Nube (en pric) o Sin
// motor (con borde de error).
Rectangle {
    id: chip

    readonly property var th: Theme.of(chip)

    // 'local', 'nube' o 'none'.
    property string engine: "local"
    readonly property string text: engine === "local" ? I18n.t("Local") : engine === "nube" ? I18n.t("Nube") : I18n.t("Sin motor")
    readonly property color fg: engine === "nube" ? th.onpric : engine === "local" ? th.on : th.err
    readonly property real em: Config.em

    implicitWidth: fila.implicitWidth + .95 * em
    implicitHeight: 1.5 * em
    radius: .75 * em
    color: engine === "nube" ? th.pric : engine === "local" ? th.s3 : "transparent"
    border.width: engine === "local" || engine === "nube" ? 0 : 1.5
    border.color: th.err

    Row {
        id: fila
        x: (Ia.iconos ? .4 : .55) * chip.em
        anchors.verticalCenter: parent.verticalCenter
        spacing: .25 * chip.em

        Loader {
            active: Ia.iconos
            visible: active
            anchors.verticalCenter: parent.verticalCenter
            source: "../bar/Icon.qml"
            onLoaded: {
                item.text = Qt.binding(() => chip.engine === "local" ? "memory" : chip.engine === "nube" ? "cloud" : "cloud_off");
                item.color = Qt.binding(() => chip.fg);
                item.size = Qt.binding(() => .95 * chip.em);
            }
        }

        Label {
            anchors.verticalCenter: parent.verticalCenter
            text: chip.text
            color: chip.fg
            size: .8
            weight: 750
        }
    }
}
