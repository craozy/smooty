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

    function _listo() {
        _durmiendo = false;
        Core.sleepReady();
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
        onIsIdleChanged: {
            if (!isIdle)
                return;
            Ctl.lock();
            Quickshell.execDetached(["systemctl", "suspend"]);
        }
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
    }

    Timer {
        id: dibujada
        interval: 300
        onTriggered: root._listo()
    }
}
