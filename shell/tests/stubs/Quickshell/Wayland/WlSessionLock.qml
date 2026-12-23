import QtQuick

// Con `refuse`, el compositor no deja bloquear (o termina el bloqueo): `locked` vuelve a false.
QtObject {
    property bool locked
    property bool secure
    property bool refuse: false
    default property Component surface

    onLockedChanged: {
        if (locked && refuse)
            locked = false;
    }
}
