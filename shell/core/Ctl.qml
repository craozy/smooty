pragma Singleton
import QtQuick
import Quickshell

// Estado de los botones del Centro de control que no dependen del sistema.
Singleton {
    // `Date.now()` del comienzo de la grabación; 0 = no graba.
    property real rec: 0
    // No dejar que la pantalla se apague.
    property bool awake: false
    // La sesión está bloqueada: lo muestra Lock y lo vuelve a false al desbloquear.
    property bool locked: false

    // Bloquea la sesión: antes cierra el panel abierto y la captura que se estaba eligiendo.
    function lock() {
        if (locked)
            return;
        Panels.close();
        Shot.cancel();
        locked = true;
    }

    function toggleRec() {
        rec = rec ? 0 : Date.now();
    }
}
