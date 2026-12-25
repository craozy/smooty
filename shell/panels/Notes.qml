import QtQuick
import "../core"
import "../widgets"

// El panel de notificaciones, como `notes()`.
Column {
    id: notes

    property var panel: null

    spacing: .9 * Config.em

    // Las claves de Notifs.list. Un modelo aparte conserva las tarjetas cuando cambia la
    // lista: así no se pierde una respuesta a medio escribir ni un arrastre.
    function _sync() {
        const keys = Notifs.list.map(n => n.key);
        for (let i = model.count - 1; i >= 0; i--) {
            if (keys.indexOf(model.get(i).key) < 0)
                model.remove(i);
        }
        for (let i = 0; i < keys.length; i++) {
            let j = i;
            while (j < model.count && model.get(j).key !== keys[i])
                j++;
            if (j >= model.count)
                model.insert(i, { key: keys[i] });
            else if (j !== i)
                model.move(j, i, 1);
        }
    }

    Component.onCompleted: _sync()

    Connections {
        target: Notifs

        function onListChanged() {
            notes._sync();
        }
    }

    ListModel {
        id: model
    }

    Head {
        width: notes.width
        title: I18n.t("Notificaciones")

        Btn {
            objectName: "limpiar"
            visible: Notifs.count > 0
            text: I18n.t("Limpiar")
            onClicked: Notifs.clear()
        }
    }

    // Con tres o más, el resumen de la IA.
    AiSummary {
        width: notes.width
    }

    Column {
        width: notes.width
        spacing: .4 * Config.em
        visible: Notifs.count > 0

        Repeater {
            model: model

            NoteCard {
                required property string key

                width: notes.width
                note: Notifs.list.find(n => n.key === key) ?? null
            }
        }
    }

    Label {
        objectName: "pista"
        width: notes.width
        visible: Notifs.count > 0
        text: I18n.t("Deslizá un aviso hacia un costado para descartarlo.")
        size: .86
        dim: true
        wrapMode: Text.Wrap
    }

    Empty {
        objectName: "vacio"
        width: notes.width
        visible: Notifs.count === 0
        text: I18n.t("Estás al día. No hay avisos pendientes.")
    }
}
