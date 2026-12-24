import QtQuick
import Quickshell
import Quickshell.Wayland
import "idle.js" as I

// Bloquear, apagar la pantalla y suspender por inactividad (nada con "Sin suspender"), y lo
// que avisa logind: bloquear, bloquear antes de suspender y prender la pantalla al despertar.
Scope {
    id: root

    // logind espera a que la sesión esté bloqueada para suspender.
    property bool _durmiendo: false
    // Se bloqueó por inactividad y falta suspender: se espera al bloqueo confirmado.
    property bool _suspender: false

    function _listo() {
        _durmiendo = false;
        Core.sleepReady();
    }

    function _suspenderYa() {
        if (!_suspender)
            return;
        _suspender = false;
        seguro.stop();
        Quickshell.execDetached(["systemctl", "suspend"]);
    }

    IdleMonitor {
        objectName: "bloquear"
        respectInhibitors: true
        timeout: I.seconds(Config.c.lk)
        enabled: !Ctl.awake && timeout > 0
        onIsIdleChanged: {
            if (isIdle)
                Ctl.lock();
        }
    }

    IdleMonitor {
        objectName: "apagar"
        respectInhibitors: true
        timeout: I.seconds(Config.c.so)
        enabled: !Ctl.awake && timeout > 0
        onIsIdleChanged: Core.screenPower(!isIdle)
    }

    IdleMonitor {
        objectName: "suspender"
        respectInhibitors: true
        timeout: I.seconds(Config.c.su)
        enabled: !Ctl.awake && timeout > 0
        // Primero el bloqueo, y a suspender recién cuando el compositor confirma que cubre todas
        // las pantallas (`Ctl.secure`); si no lo confirma, a los 300 ms (`seguro`). Así logind no
        // recibe el bloqueo como hecho (`Ctl.locked`) antes de que se dibuje.
        onIsIdleChanged: {
            if (!isIdle)
                return;
            Ctl.lock();
            root._suspender = true;
            if (Ctl.secure)
                root._suspenderYa();
            else
                seguro.restart();
        }
    }

    Timer {
        id: seguro
        interval: 300
        onTriggered: root._suspenderYa()
    }

    Connections {
        target: Core

        function onLogind(event) {
            if (event === "lock") {
                Ctl.lock();
            } else if (event === "wake") {
                Core.screenPower(true);
            } else if (event === "sleep") {
                const ya = Ctl.locked;
                Ctl.lock();
                if (ya) {
                    root._listo();
                } else {
                    // Un rato con la pantalla de bloqueo ya dibujada.
                    root._durmiendo = true;
                    if (Ctl.locked)
                        dibujada.restart();
                }
            }
        }
    }

    Connections {
        target: Ctl

        function onLockedChanged() {
            if (root._durmiendo && Ctl.locked)
                dibujada.restart();
        }

        function onSecureChanged() {
            if (Ctl.secure)
                root._suspenderYa();
        }
    }

    Timer {
        id: dibujada
        interval: 300
        onTriggered: root._listo()
    }
}
