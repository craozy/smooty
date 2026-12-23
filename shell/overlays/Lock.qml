import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"

// La pantalla de bloqueo, una sola en la shell: cubre todos los monitores mientras `Ctl.locked`.
// Solo se desbloquea cuando PAM da Success (LockState); entonces se desvanece y suelta la sesión.
// Manda lo que diga el compositor: si no deja bloquear o termina el bloqueo, `Ctl.locked` vuelve
// a false, para que se pueda volver a bloquear.
Scope {
    id: lock

    // Desbloqueada: las pantallas se están yendo.
    property bool leaving: false

    // Pasa lo que se escribió al bloqueo de la sesión y revisa si el compositor lo aceptó.
    function apply() {
        if (Ctl.locked && !keep.locked)
            st.reset();
        keep.locked = Ctl.locked;
        sesion.locked = Ctl.locked;
        if (Ctl.locked && !sesion.locked)
            release();
    }

    // Suelta todo: después de PAM, o porque el compositor ya no bloquea.
    function release() {
        fuera.stop();
        Ctl.locked = false;
        leaving = false;
        st.reset();
    }

    // Sobrevive a la recarga en vivo de Quickshell: el Ctl de la generación nueva nace sin
    // bloquear, y sin esto la recarga soltaba la sesión sin contraseña. Va antes que el
    // WlSessionLock: la recarga los recorre en orden y así el bloqueo nuevo ya sabe que sigue.
    PersistentProperties {
        id: keep

        reloadableId: "smootyLock"

        property bool locked: false

        onLoaded: {
            if (keep.locked)
                Ctl.locked = true;
        }
    }

    // Defensa extra: mientras está bloqueada, cambiar un archivo no recarga la shell.
    Binding {
        target: Quickshell
        property: "watchFiles"
        value: false
        when: Ctl.locked
    }

    Connections {
        target: Ctl

        function onLockedChanged() {
            lock.apply();
        }
    }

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

        onTriggered: lock.release()
    }

    WlSessionLock {
        id: sesion

        // Arranca con lo guardado, por si viene de una recarga; después lo maneja apply().
        locked: keep.locked

        onLockedChanged: {
            if (!locked && Ctl.locked)
                lock.release();
        }

        WlSessionLockSurface {
            color: Theme.surface

            LockView {
                anchors.fill: parent
                lockState: st
                leaving: lock.leaving
                focus: true
            }
        }
    }
}
