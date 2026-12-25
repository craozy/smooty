import QtQuick
import QtQuick.Window
import "../core"
import "../widgets"
import "../core/ia.js" as A

// El asistente en la isla, como `aiP()` del prototipo: el chat con sugerencias, las respuestas
// que van apareciendo, el motor que contestó y las tarjetas de lo que hizo (con Deshacer) o de
// lo que pide confirmar. La conversación vive en Ia: cerrar el panel no la borra.
Column {
    id: view

    // Lo pone PanelHost: {name, transient, close}.
    property var panel: null

    readonly property var th: Theme.of(view)
    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    readonly property var ia: Config.c.ia
    readonly property bool iconos: Ia.iconos

    function enviar(texto) {
        Ia.send(texto);
        campo.text = "";
    }

    // Una sugerencia: se ve y se manda traducida; las reglas miran la original, en castellano.
    function sugerir(s) {
        Ia.send(I18n.t(s), s);
        campo.text = "";
    }

    function ajustes() {
        Settings.open("ia", "");
    }

    spacing: .9 * em
    Component.onCompleted: campo.forceActiveFocus()

    // ---------- apagado ----------

    Head {
        width: view.width
        visible: !Ia.on
        title: I18n.t("Asistente")
    }

    Empty {
        objectName: "apagado"
        width: view.width
        visible: !Ia.on
        text: I18n.t("El asistente está apagado.")
    }

    Item {
        width: view.width
        height: encender.height
        visible: !Ia.on

        Btn {
            id: encender
            objectName: "encender"
            anchors.horizontalCenter: parent.horizontalCenter
            kind: "t"
            icon: view.iconos ? "tune" : ""
            text: I18n.t("Encenderlo en Ajustes")
            onClicked: view.ajustes()
        }
    }

    // ---------- encabezado ----------

    Item {
        width: view.width
        height: Math.max(circulo.height, titulos.height)
        visible: Ia.on

        IconCircle {
            id: circulo
            anchors.verticalCenter: parent.verticalCenter
            icon: view.iconos ? "auto_awesome" : ""
            color: view.th.pri
            fg: view.th.onpri
        }

        Column {
            id: titulos
            x: circulo.width + .75 * view.em
            width: botones.x - x - .75 * view.em
            anchors.verticalCenter: parent.verticalCenter

            Label {
                width: parent.width
                text: I18n.t("Asistente")
                size: 1.15
                weight: 700
                elide: Text.ElideRight
            }

            Label {
                objectName: "motor"
                width: parent.width
                text: A.motorText(view.ia.motor, I18n.t)
                dim: true
                size: .86
                elide: Text.ElideRight
            }
        }

        Row {
            id: botones
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: .4 * view.em

            Btn {
                objectName: "nueva"
                square: true
                icon: view.iconos ? "add_comment" : ""
                text: view.iconos ? "" : "+"
                onClicked: {
                    Ia.reset();
                    campo.forceActiveFocus();
                }
            }

            Btn {
                objectName: "ajustes-ia"
                square: true
                icon: view.iconos ? "tune" : ""
                text: view.iconos ? "" : "…"
                onClicked: view.ajustes()
            }
        }
    }

    // ---------- mensajes ----------

    Flickable {
        id: lista
        objectName: "mensajes"

        // Como `max-height: min(24rem, 46vh)` del prototipo.
        readonly property real maxH: Screen.height > 0 ? Math.min(24 * view.em, .46 * Screen.height) : 24 * view.em

        width: view.width
        height: Math.min(contentHeight, maxH)
        visible: Ia.on
        contentWidth: width
        contentHeight: mensajes.height
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        // Siempre se ve lo último.
        function abajo() {
            contentY = Math.max(0, contentHeight - height);
        }

        onContentHeightChanged: abajo()
        onHeightChanged: abajo()

        Column {
            id: mensajes
            width: lista.width
            spacing: .6 * view.em

            Column {
                objectName: "vacio"
                width: parent.width
                visible: Ia.msgs.count === 0
                spacing: .35 * view.em
                topPadding: .3 * view.em

                Label {
                    width: parent.width
                    text: I18n.t("¿En qué te ayudo?")
                    size: 1.3
                    weight: 700
                    wrapMode: Text.Wrap
                }

                Label {
                    width: parent.width
                    text: I18n.t("Puedo cambiar ajustes, abrir apps, ordenar ventanas y contestar preguntas. Lo privado se queda en tu equipo.")
                    dim: true
                    wrapMode: Text.Wrap
                }
            }

            Repeater {
                model: Ia.msgs

                AiMsg {
                    width: mensajes.width
                }
            }
        }
    }

    // ---------- sugerencias ----------

    Flow {
        width: view.width
        spacing: .4 * view.em
        visible: Ia.on && Ia.sug.length > 0

        Repeater {
            model: Ia.sug

            Rectangle {
                id: sugerencia

                required property string modelData

                objectName: "sugerencia"
                width: Math.min(view.width, texto.implicitWidth + 1.9 * view.em)
                height: 2.5 * view.em
                radius: 1.25 * view.em * Math.min(1, view.rk)
                color: zona.containsMouse ? view.th.s3 : view.th.s2

                Label {
                    id: texto
                    x: .95 * view.em
                    width: parent.width - 1.9 * view.em
                    anchors.verticalCenter: parent.verticalCenter
                    text: I18n.t(sugerencia.modelData)
                    size: .88
                    weight: 650
                    elide: Text.ElideRight
                }

                MouseArea {
                    id: zona
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: view.sugerir(sugerencia.modelData)
                }
            }
        }
    }

    // ---------- campo ----------

    Field {
        id: campo
        objectName: "campo"
        width: view.width
        visible: Ia.on
        h: 3.1
        pad: 1.1
        textSize: 1
        icon: view.iconos ? "chat" : ""
        placeholder: I18n.t("Pedile algo a Smooty")
        onAccepted: t => view.enviar(t)

        Btn {
            objectName: "enviar"
            visible: !Ia.busy
            kind: "p"
            square: true
            icon: view.iconos ? "arrow_upward" : ""
            text: view.iconos ? "" : "↑"
            onClicked: view.enviar(campo.text)
        }

        // Mientras contesta: dejar de esperar la respuesta.
        Btn {
            objectName: "parar"
            visible: Ia.busy
            kind: "t"
            square: true
            icon: view.iconos ? "stop" : ""
            text: view.iconos ? "" : "■"
            onClicked: Ia.stop()
        }
    }
}
