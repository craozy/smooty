pragma Singleton
import QtQuick
import Quickshell

// Notificaciones y su historial. Por ahora solo la API: la completa otra tarea de esta etapa.
Singleton {
    property var list: []
    readonly property int count: list.length
    readonly property bool dnd: Config.c.dnd === 1

    function push(n, live) {
    }

    function update(key, fields) {
    }

    function dismiss(key) {
    }

    function clear() {
    }

    function reply(key, text) {
    }

    function invoke(key) {
    }

    function setDnd(on) {
    }
}
