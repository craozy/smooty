import QtQuick

// Como el de Quickshell: los colores de la imagen `source` van en `colors`. El test los asigna.
// Igual que el de verdad, al quedar sin `source` no los borra: siguen los de la imagen anterior.
QtObject {
    property url source
    property real depth
    property real rescaleSize
    property var colors: []
}
