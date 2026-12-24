import QtQuick
import "../core"

// Deslizador de una clave numérica de Config (`rg`), con su nombre y su valor.
Opt {
    id: range

    // La clave de Config que cambia.
    property string key: ""
    property real min: 0
    property real max: 100
    property string unit: ""

    readonly property real _value: key !== "" ? Config.c[key] : min

    width: parent ? parent.width : implicitWidth
    implicitWidth: 14 * Config.em
    valueText: _value + unit

    Slider {
        objectName: "barra"
        width: range.width
        thin: true
        value: (range._value - range.min) * 100 / (range.max - range.min)
        onMoved: p => Config.set(range.key, Math.round(range.min + p * (range.max - range.min) / 100))
    }
}
