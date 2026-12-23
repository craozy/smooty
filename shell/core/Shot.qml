pragma Singleton
import QtQuick
import Quickshell

// Capturas de pantalla: el estado que miran las capas de selección de cada monitor.
// La captura de verdad llega con la Tarea 7.
Singleton {
    // Se está eligiendo un área en alguna pantalla.
    property bool selecting: false
    // Hay una captura en curso.
    property bool busy: false

    // Se hizo una captura en ese monitor: el destello.
    signal flashed(string screen)

    // Empieza a elegir un área. Con la sesión bloqueada no hace nada.
    function area() {
        if (Ctl.locked)
            return;
        Panels.close();
        selecting = true;
    }

    function cancel() {
        selecting = false;
    }

    // Captura el monitor con foco.
    function screen() {
    }

    // Captura el rectángulo (x, y, w, h) del monitor `screenName`, en px de ese monitor.
    function capture(screenName, x, y, w, h) {
    }
}
