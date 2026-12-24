import QtQuick

// Como el de Quickshell: lo que se escribe en `locked` es el objetivo (`target`) y `locked` lee
// si de verdad hay bloqueo. Con `ready` en false (generación nueva antes de su `onReload`, sin
// manager) lee false aunque se haya pedido true; al ponerlo en true toma el bloqueo del objetivo.
// Con `refuse`, el compositor no deja bloquear (o termina el bloqueo): vuelve a false.
// Límite: QML no avisa una escritura que no cambia el valor, así que un false escrito mientras
// ya lee false no baja `target` (el de verdad sí lo bajaría).
QtObject {
    id: sesion

    property bool locked
    property bool secure
    property bool refuse: false
    property bool ready: true
    property bool target: false
    property bool _reverting: false
    default property Component surface

    onLockedChanged: {
        if (_reverting)
            return;
        target = locked && !refuse;
        if (locked && (!ready || refuse)) {
            _reverting = true;
            locked = false;
            _reverting = false;
        }
    }

    onReadyChanged: {
        if (ready)
            locked = target;
    }
}
