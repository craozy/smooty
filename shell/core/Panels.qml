pragma Singleton
import QtQuick
import Quickshell
import "core.js" as K
import "../panels/panels.js" as P

// Qué panel está abierto y en qué monitor. Un `screen` vacío es el monitor principal.
Singleton {
    id: root

    // Se asigna siempre entero, para que avise el cambio.
    property var shown: ({ name: "", screen: "" })
    readonly property string current: shown.name

    // Un panel de paso (OSD, aviso) se muestra un rato en ese monitor.
    signal flashed(string name, string screen)

    function toggle(name, screen) {
        const k = P.resolve(name);
        if (!k) {
            console.warn("No existe el panel", name);
            return;
        }
        if (P.DF[k].tr) {
            flash(k);
            return;
        }
        const s = screen || "";
        if (shown.name === k && shown.screen === s)
            close();
        else
            shown = { name: k, screen: s };
    }

    function close() {
        shown = { name: "", screen: "" };
    }

    function flash(name) {
        flashed(name, focusedScreen());
    }

    function focusedScreen() {
        return K.focusedOutput(Core.outputs);
    }
}
