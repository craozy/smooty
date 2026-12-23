import QtQuick
import QtQuick.Effects

// El fondo de pantalla desenfocado del bloqueo, en lugar del `backdrop-filter` del prototipo:
// en un bloqueo de sesión no hay nada detrás. MultiEffect pide Qt ≥ 6.5: por eso LockView
// lo carga aparte y, si no está, el fondo va sin desenfocar.
MultiEffect {
    autoPaddingEnabled: false
    blurEnabled: true
    blur: 1
    blurMax: 64
}
