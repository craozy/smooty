import QtQuick
import "../core"

// El aviso en pantalla, como `toast()`: la tarjeta de la última nota.
Item {
    id: toast

    property var panel: null

    // La nota que se muestra. Una vez que el usuario la saca, queda hasta cerrarse.
    property var _note: null
    property bool _leaving: false
    readonly property string _key: _note ? _note.key : ""

    implicitHeight: cards.height - .8 * Config.em

    function _sync() {
        if (_leaving)
            return;
        if (Notifs.count > 0)
            _note = Notifs.list[0];
        else
            _close();
    }

    // El fantasma de un panel que ya cambió está deshabilitado: no tiene que cerrar nada.
    function _close() {
        if (panel && enabled)
            panel.close();
    }

    onPanelChanged: _sync()
    Component.onCompleted: _sync()

    Connections {
        target: Notifs

        function onListChanged() {
            toast._sync();
        }
    }

    // Margen de -.4em: la tarjeta se come parte del relleno del panel.
    Column {
        id: cards
        x: -.4 * Config.em
        y: -.4 * Config.em
        width: toast.width + .8 * Config.em

        Repeater {
            // Una tarjeta nueva por cada nota; si la app la reemplaza, queda la misma.
            model: toast._key === "" ? [] : [toast._key]

            NoteCard {
                width: cards.width
                note: toast._note
                onGone: {
                    toast._leaving = true;
                    toast._close();
                }
            }
        }
    }
}
