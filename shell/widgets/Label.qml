import QtQuick
import "../core"

// Texto de los paneles con la letra de la shell. `size` va en em.
Text {
    id: label

    readonly property var th: Theme.of(label)

    property real size: 1
    property int weight: 500
    property bool dim: false
    // Cifras del mismo ancho, como `.num` del prototipo.
    property bool tabular: false

    color: dim ? label.th.dim : label.th.on
    font: {
        const f = { family: Theme.family, pixelSize: Math.round(size * Config.em), weight: weight };
        if (tabular)
            f.features = { tnum: 1 };
        return Qt.font(f);
    }
}
