import QtQuick
import "../core"
import "../widgets"
import "../core/ia.js" as A

// El resumen de avisos, como `sumH` del prototipo: con tres o más, una tarjeta arriba en el panel
// con lo que dijo la IA, el motor y "Volver a resumir". Se pide al verse y cuando cambian los
// avisos; con los mismos avisos queda el de antes (IaExtras lo guarda).
Card {
    id: tarjeta

    readonly property var r: IaExtras.resumen
    // Lo que respondería ahora, mientras no hay respuesta: con la privacidad prendida, el local.
    readonly property string previsto: A.engine("avisos", Config.c.ia, Core.ai)

    objectName: "resumen"
    pad: .9
    gap: .45
    visible: Config.c.ia.funciones.avisos === 1 && Notifs.count >= 3

    onVisibleChanged: if (visible) IaExtras.resumir(false)
    Component.onCompleted: if (visible) IaExtras.resumir(false)

    // Si los avisos cambian seguido (uno que se actualiza varias veces), se resume una vez que
    // se quedan quietos.
    Connections {
        target: Notifs

        function onListChanged() {
            if (tarjeta.visible)
                espera.restart();
        }
    }

    Timer {
        id: espera
        interval: 1500
        onTriggered: if (tarjeta.visible) IaExtras.resumir(false)
    }

    Item {
        width: parent.width
        height: Math.max(volver.height, chip.height)

        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: .5 * tarjeta.em

            Loader {
                active: Ia.iconos
                visible: active
                anchors.verticalCenter: parent.verticalCenter
                source: "../bar/Icon.qml"
                onLoaded: {
                    item.text = "auto_awesome";
                    item.color = Qt.binding(() => tarjeta.th.pri);
                }
            }

            Label {
                objectName: "titulo-resumen"
                anchors.verticalCenter: parent.verticalCenter
                text: I18n.t("Resumen")
                weight: 700
            }
        }

        Row {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: .5 * tarjeta.em

            EngineChip {
                id: chip
                objectName: "chip-resumen"
                anchors.verticalCenter: parent.verticalCenter
                engine: tarjeta.r.busy || tarjeta.r.engine === "" ? tarjeta.previsto : tarjeta.r.engine
            }

            Btn {
                id: volver
                objectName: "resumir"
                anchors.verticalCenter: parent.verticalCenter
                width: 2.4 * tarjeta.em
                height: 2.4 * tarjeta.em
                square: true
                icon: Ia.iconos ? "refresh" : ""
                text: Ia.iconos ? "" : "↻"
                onClicked: IaExtras.resumir(true)
            }
        }
    }

    // Mientras resume, dos líneas que brillan (`.shim`).
    Column {
        objectName: "resumiendo"
        width: parent.width
        visible: tarjeta.r.busy
        spacing: .35 * tarjeta.em

        Repeater {
            model: [1, .7]

            Rectangle {
                required property real modelData

                width: tarjeta.width * modelData - 1.8 * tarjeta.em
                height: .8 * tarjeta.em
                radius: .4 * tarjeta.em
                color: tarjeta.th.s2

                SequentialAnimation on opacity {
                    running: tarjeta.r.busy && !Motion.still
                    loops: Animation.Infinite
                    NumberAnimation { to: .45; duration: 600 }
                    NumberAnimation { to: 1; duration: 600 }
                }
            }
        }
    }

    Label {
        objectName: "texto-resumen"
        width: parent.width
        visible: !tarjeta.r.busy && tarjeta.r.text !== ""
        text: tarjeta.r.text
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        lineHeight: 1.1
    }

    Label {
        objectName: "error-resumen"
        width: parent.width
        visible: !tarjeta.r.busy && tarjeta.r.error !== ""
        text: tarjeta.r.error
        dim: true
        size: .86
        wrapMode: Text.Wrap
    }
}
