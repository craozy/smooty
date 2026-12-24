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
    // Volviendo a bloquear después de una recarga: no se suelta nada aunque `sesion` lea false.
    property bool _restoring: false

    // Pasa lo que se escribió al bloqueo de la sesión y revisa si el compositor lo aceptó.
    function apply() {
        if (Ctl.locked && !keep.locked)
            st.reset();
        keep.locked = Ctl.locked;
        sesion.locked = Ctl.locked;
        if (Ctl.locked && !sesion.locked && !_restoring)
            release();
    }

    // Después de una recarga con la sesión bloqueada: vuelve a poner `Ctl.locked`.
    function restore() {
        if (!keep.locked || Ctl.locked)
            return;
        _restoring = true;
        Ctl.locked = true;
        _restoring = false;
        // No se suelta nada: se avisa, por si la sesión quedó a la vista.
        if (!sesion.locked)
            console.warn("Bloqueo: después de la recarga la sesión sigue sin bloquear.");
    }

    // Suelta todo: después de PAM, o porque el compositor ya no bloquea.
    function release() {
        fuera.stop();
        Ctl.locked = false;
        leaving = false;
        st.reset();
    }

    // Sobrevive a la recarga en vivo de Quickshell: el Ctl de la generación nueva nace sin
    // bloquear, y sin esto la recarga soltaba la sesión sin contraseña.
    // TIENE QUE SER EL HIJO 0 DEL SCOPE y no hay que reordenar lo que va antes del WlSessionLock:
    // dentro de un Scope la recarga empareja los hijos por posición (reloadableId no cuenta ahí),
    // y keep tiene que recargar antes que el WlSessionLock para que este ya tenga el objetivo en
    // true cuando, en su propio onReload, toma el bloqueo viejo (si lo tomara con false, lo suelta).
    PersistentProperties {
        id: keep

        reloadableId: "smootyLock"

        property bool locked: false

        // Se difiere: en este momento el WlSessionLock nuevo todavía no recargó y lee false; si
        // apply() corriera ahora, lo tomaría por un rechazo del compositor y soltaría la sesión.
        onLoaded: {
            if (keep.locked)
                Qt.callLater(lock.restore);
        }
    }

    // Para Idle: suspender recién con el bloqueo confirmado por el compositor.
    Binding {
        target: Ctl
        property: "secure"
        value: sesion.secure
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
            if (!locked && Ctl.locked && !lock._restoring)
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
