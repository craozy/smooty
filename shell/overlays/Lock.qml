import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"

// La pantalla de bloqueo, una sola en la shell: cubre todos los monitores mientras `Ctl.locked`.
// Solo se desbloquea cuando PAM da Success (LockState); entonces se desvanece y suelta la sesión.
Scope {
    id: lock

    // Desbloqueada: las pantallas se están yendo.
    property bool leaving: false

    LockState {
        id: st

        onUnlocked: {
            lock.leaving = true;
            fuera.interval = Motion.still ? 0 : 300;
            fuera.restart();
        }
    }

    Timer {
        id: fuera

        onTriggered: {
            Ctl.locked = false;
            lock.leaving = false;
            st.reset();
        }
    }

    WlSessionLock {
        locked: Ctl.locked

        WlSessionLockSurface {
            color: Theme.surface

            LockView {
                anchors.fill: parent
                state: st
                leaving: lock.leaving
                focus: true
            }
        }
    }
}
