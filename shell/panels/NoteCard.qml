import QtQuick
import Quickshell
import "../core"
import "../widgets"
import "notifs.js" as N

// Un aviso, como `.note`: se arrastra para descartarlo, con un clic corre su acción y,
// si la app lo admite, se responde ahí mismo.
Item {
    id: card

    readonly property var th: Theme.of(card)

    // La nota de Notifs.list.
    property var note: null

    // El usuario la sacó (descarte, respuesta o clic); se avisa antes de tocar la lista.
    signal gone

    // Respondiendo, con el campo enfocado o con algo escrito.
    readonly property bool busy: _replying && (field.activeFocus || field.text !== "")

    property bool _replying: false
    property real _now: Date.now()
    readonly property real em: Config.em

    objectName: "aviso"
    implicitWidth: 23 * em
    implicitHeight: (_replying ? field.height : Math.max(ico.height, texts.height, answer.visible ? answer.height : 0)) + 1.6 * em

    function _dismiss() {
        const key = note.key;
        gone();
        Notifs.dismiss(key);
    }

    function _invoke() {
        const key = note.key;
        gone();
        Notifs.invoke(key);
    }

    function _reply(text) {
        if (!text.trim())
            return;
        const key = note.key;
        gone();
        Notifs.reply(key, text);
    }

    Spring {
        id: slide
        kind: "fast"
    }

    Timer {
        interval: 30000
        repeat: true
        running: card.visible
        onTriggered: card._now = Date.now()
    }

    // Va debajo de la tarjeta y no se mueve con ella: así `x` mide el arrastre.
    MouseArea {
        id: area

        property point from
        // Se movió (ya no es un clic) y, de costado, es un arrastre.
        property bool moved: false
        property bool swiping: false

        anchors.fill: parent
        cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
        // Ya es un arrastre: que la lista no se lo quede.
        preventStealing: swiping

        onPressed: mouse => {
            from = Qt.point(mouse.x, mouse.y);
            moved = false;
            swiping = false;
            slide.jump(slide.value);
        }
        onPositionChanged: mouse => {
            const dx = mouse.x - from.x, dy = mouse.y - from.y;
            if (Math.abs(dx) > 4 || Math.abs(dy) > 4)
                moved = true;
            if (Math.abs(dx) > 4 && Math.abs(dx) > Math.abs(dy))
                swiping = true;
            if (swiping)
                slide.jump(dx);
        }
        onReleased: {
            if (swiping && N.swipeDismiss(slide.value)) {
                card._dismiss();
                return;
            }
            // También si el clic cortó la vuelta de un arrastre anterior.
            slide.target = 0;
            if (!moved && containsMouse && !card._replying)
                card._invoke();
        }
        onCanceled: slide.target = 0
    }

    Rectangle {
        objectName: "carta"
        x: slide.value
        width: card.width
        height: card.height
        opacity: N.swipeOpacity(x)
        radius: 1.3 * card.em * Config.c.redondez / 100
        color: card.th.s1

        IconCircle {
            id: ico
            x: .9 * card.em
            anchors.verticalCenter: parent.verticalCenter
            icon: card._replying ? "reply" : card.note && card.note.symbol ? card.note.symbol : "notifications"
            source: card._replying || !card.note ? "" : N.iconSource(card.note.image, card.note.icon, name => Quickshell.iconPath(name, true))
        }

        Column {
            id: texts
            x: ico.x + ico.width + .75 * card.em
            // La tercera columna mide 0 sin botón, pero su separación queda.
            width: card.width - x - (answer.visible ? answer.width : 0) - 1.65 * card.em
            anchors.verticalCenter: parent.verticalCenter
            visible: !card._replying

            Row {
                spacing: .28 * card.em

                Label {
                    id: title
                    objectName: "titulo"
                    width: Math.min(implicitWidth, texts.width - age.implicitWidth - parent.spacing)
                    text: card.note ? card.note.title : ""
                    textFormat: Text.PlainText
                    weight: 700
                    elide: Text.ElideRight
                }

                Label {
                    id: age
                    objectName: "hace"
                    anchors.baseline: title.baseline
                    text: card.note ? N.ago(Math.max(card._now, card.note.time), card.note.time, I18n.t) : ""
                    size: .86
                    dim: true
                }
            }

            Label {
                objectName: "cuerpo"
                width: texts.width
                visible: text !== ""
                text: card.note ? card.note.body.replace(/\s+/g, " ").trim() : ""
                // El texto es de la app: nunca se interpreta como marcado.
                textFormat: Text.PlainText
                dim: true
                elide: Text.ElideRight
            }
        }

        Btn {
            id: answer
            objectName: "responder"
            x: card.width - width - .9 * card.em
            anchors.verticalCenter: parent.verticalCenter
            visible: !card._replying && !!card.note && card.note.reply
            square: true
            kind: "t"
            icon: "reply"
            onClicked: {
                card._replying = true;
                field.forceActiveFocus();
            }
        }

        Field {
            id: field
            objectName: "respuesta"
            x: texts.x
            width: card.width - x - .9 * card.em
            anchors.verticalCenter: parent.verticalCenter
            visible: card._replying
            h: 2.75
            pad: 1
            placeholder: I18n.t("Escribí y Enter")
            onAccepted: text => card._reply(text)
        }
    }
}
