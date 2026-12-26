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

    // Un monitor terminó de cerrar sus paneles (PanelHost no tiene ninguno en pantalla): la barra
    // ya soltó el teclado y el compositor se lo devuelve a la ventana.
    signal settled(string screen)

    // Los monitores conectados. Si se desconecta el del panel abierto, el panel se cierra: si no,
    // al volver a enchufarlo (con el mismo nombre) la barra volvería con el panel y su máscara.
    readonly property var _pantallas: Quickshell.screens.map(s => s.name)
    on_PantallasChanged: {
        if (shown.screen !== "" && _pantallas.indexOf(shown.screen) < 0)
            close();
    }

    // Lo que dice el aviso corto (`tip` del prototipo): un ícono, el texto y, si va, un emoji.
    property var tipNow: ({ icon: "", text: "", emoji: "" })

    // Con la sesión bloqueada no hace nada. Abrir un panel de verdad deja de elegir el área
    // de una captura.
    function toggle(name, screen) {
        if (Ctl.locked)
            return;
        const k = P.resolve(name);
        if (!k) {
            console.warn("No existe el panel", name);
            return;
        }
        if (P.DF[k].tr) {
            flash(k);
            return;
        }
        // Sin monitor es el principal, con su nombre: así abrir por IPC y tocar la isla de ese
        // monitor es el mismo panel y se cierra, en vez de volver a abrirse.
        const s = screen || primaryScreen();
        if (shown.name === k && shown.screen === s) {
            close();
        } else {
            Shot.cancel();
            shown = { name: k, screen: s };
        }
    }

    function close() {
        shown = { name: "", screen: "" };
    }

    function flash(name) {
        flashed(name, focusedScreen());
    }

    // Muestra un momento el aviso corto, debajo del reloj (Tip.qml).
    function tip(icon, text, emoji) {
        tipNow = { icon: icon, text: text, emoji: emoji || "" };
        flash("tip");
    }

    // El nombre del monitor principal (el primero); vacío si no hay monitores.
    function primaryScreen() {
        const l = Quickshell.screens;
        return l.length > 0 ? l[0].name : "";
    }

    function focusedScreen() {
        return K.focusedOutput(Core.outputs);
    }
}
