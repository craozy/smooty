pragma Singleton
import QtQuick
import Quickshell

// Estado de los botones del Centro de control que no dependen del sistema.
Singleton {
    // `Date.now()` del comienzo de la grabación; 0 = no graba.
    property real rec: 0
    // No dejar que la pantalla se apague.
    property bool awake: false

    function toggleRec() {
        rec = rec ? 0 : Date.now();
    }
}
