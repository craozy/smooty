import QtQuick

// Un ícono de Material Symbols Rounded, relleno. Lo carga Icono (pide Qt ≥ 6.7).
Text {
    property real size: 16

    font.family: "Material Symbols Rounded"
    font.pixelSize: Math.round(size)
    // El eje `opsz` va de 20 a 48, como el `font-optical-sizing` de Chrome.
    font.variableAxes: ({ "FILL": 1, "opsz": Math.max(20, Math.min(48, font.pixelSize)) })
    horizontalAlignment: Text.AlignHCenter
    verticalAlignment: Text.AlignVCenter
}
