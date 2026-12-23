pragma Singleton
import QtQuick
import Quickshell
import "../settings/settings.js" as S

// La ventana de Ajustes: si está abierta, en qué monitor, en qué sección y dónde.
Singleton {
    id: root

    property bool shown: false
    // Nombre del monitor donde se ve.
    property string screen: ""
    // Clave de la sección, de `SEC`.
    property string tab: "barra"
    // `objectName` de la parte de la sección a la que hay que bajar; vacío si ninguna.
    property string jump: ""
    property bool max: false
    // La movieron arrastrando: ya no se centra sola. `x` e `y` son su lugar.
    property bool moved: false
    property real x: 0
    property real y: 0
    // Lo escrito en "Buscar un ajuste".
    property string query: ""
    // Se está capturando una combinación de teclas: la barra toma todo el teclado.
    property bool capturing: false

    // Abre en `section` (una clave de `SEC` o `fondo`; otra cosa deja la que estaba) en el
    // monitor `screen`. Sin monitor, el que tiene el foco o el principal.
    function open(section, screen) {
        Panels.close();
        const r = S.resolve(section);
        if (r) {
            tab = r.tab;
            jump = r.jump;
        }
        root.screen = screen || Panels.focusedScreen() || Panels.primaryScreen();
        if (!shown)
            moved = false;
        shown = true;
    }

    // Cierra si está abierta en `screen` (o sin monitor, donde esté); si no, la abre ahí.
    function toggle(screen) {
        if (shown && (!screen || screen === root.screen))
            close();
        else
            open("", screen);
    }

    // `max` se conserva para la próxima vez, como el prototipo.
    function close() {
        shown = false;
        capturing = false;
    }
}
