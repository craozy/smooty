import QtQuick
import "../core"
import "../widgets"

// "¿Se ve bien?" de la pantalla, como `#keep` del prototipo. La cuenta es solo para mostrar: al
// llegar a 0 la vuelta atrás la hace el núcleo.
Rectangle {
    id: keep

    readonly property real em: Config.em
    readonly property bool pending: Core.display.pending !== ""
    // Los segundos que quedan.
    property int n: 15

    // Lo aplicado en vivo: si cambia, el núcleo volvió a empezar su plazo.
    readonly property string _puesto: pending ? JSON.stringify([Core.display.pending, Core.display.outputs.map(o => [o.name, o.mode, o.scale, o.transform, o.vrr])]) : ""

    visible: pending
    implicitHeight: 4.15 * em
    radius: 1.8 * em
    color: Theme.pric

    on_PuestoChanged: _empezar()
    Component.onCompleted: _empezar()

    function _empezar() {
        if (_puesto === "") {
            reloj.stop();
            return;
        }
        n = 15;
        reloj.restart();
    }

    Timer {
        id: reloj
        interval: 1000
        repeat: true
        onTriggered: {
            keep.n = Math.max(0, keep.n - 1);
            if (keep.n === 0)
                stop();
        }
    }

    Label {
        x: 1.3 * keep.em
        width: botones.x - x - .6 * keep.em
        anchors.verticalCenter: parent.verticalCenter
        textFormat: Text.StyledText
        text: I18n.t("¿Se ve bien? Vuelve atrás en <b>{0}</b> s", keep.n)
        color: Theme.onpric
        weight: 650
        tabular: true
        wrapMode: Text.Wrap
    }

    Row {
        id: botones
        anchors.right: parent.right
        anchors.rightMargin: .7 * keep.em
        anchors.verticalCenter: parent.verticalCenter
        spacing: .6 * keep.em

        Btn {
            objectName: "volver"
            text: I18n.t("Volver")
            onClicked: Core.revertDisplay()
        }

        Btn {
            objectName: "conservar"
            text: I18n.t("Conservar")
            kind: "p"
            onClicked: Core.confirmDisplay()
        }
    }
}
