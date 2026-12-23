import QtQuick
import "../core"

// El aviso en pantalla, como `toast()`: la tarjeta de la última nota.
Item {
    id: toast

    property var panel: null

    // Mientras se responde no se cierra solo ni se cambia por otro aviso.
    property bool hold: false

    // La nota que se muestra. Una vez que el usuario la saca, queda hasta cerrarse.
    property var _note: null
    property bool _leaving: false
    readonly property string _key: _note ? _note.key : ""

    implicitHeight: cards.height - .8 * Config.em

    // La más nueva: al nacer y cada vez que Notifs avisa que hay que mostrarla.
    function _take() {
        if (!_leaving && !hold && Notifs.count > 0)
            _note = Notifs.list[0];
    }

    // Los demás cambios de la lista solo refrescan la que se ve; si ya no está, se cierra.
    function _refresh() {
        if (_leaving)
            return;
        const n = Notifs.list.find(x => x.key === _key);
        if (n) {
            _note = n;
        } else {
            _leaving = true;
            _close();
        }
    }

    // El fantasma de un panel que ya cambió está deshabilitado: no tiene que cerrar nada.
    function _close() {
        if (panel && enabled)
            panel.close();
    }

    onPanelChanged: {
        if (_leaving || !_note)
            _close();
    }
    Component.onCompleted: _take()

    Connections {
        target: Notifs

        function onListChanged() {
            toast._refresh();
        }
    }

    Connections {
        target: Panels

        function onFlashed(name, screen) {
            if (name === "toast" && toast.enabled)
                toast._take();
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
                onBusyChanged: toast.hold = busy
                onGone: {
                    toast._leaving = true;
                    toast._close();
                }
            }
        }
    }
}
