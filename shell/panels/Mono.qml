import QtQuick
import "../core"

// Texto monoespaciado, siempre texto plano.
Text {
    id: mono

    property real size: 1

    color: Theme.of(mono).on
    textFormat: Text.PlainText
    font.family: "monospace"
    font.pixelSize: Math.round(size * Config.em)
    font.weight: 500
}
