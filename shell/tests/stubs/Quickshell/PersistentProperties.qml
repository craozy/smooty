import QtQuick

// En la shell de verdad copia sus propiedades de la generación anterior al recargar y después
// manda `loaded()`. El test lo simula a mano.
QtObject {
    property string reloadableId: ""

    signal loaded
    signal reloaded
}
