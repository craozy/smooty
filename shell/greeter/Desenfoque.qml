import QtQuick
import QtQuick.Effects

// El fondo desenfocado (`blur(28px) saturate(1.15)` del prototipo). MultiEffect pide Qt ≥ 6.5:
// por eso Look lo carga aparte y, si no está, el fondo va sin desenfocar.
MultiEffect {
    autoPaddingEnabled: false
    blurEnabled: true
    blur: 1
    blurMax: 28
    saturation: .15
}
