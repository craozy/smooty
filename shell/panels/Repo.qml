import QtQuick
import "../core"

// El repo de un paquete, como `.pkr`: AUR con borde.
Rectangle {
    id: chip

    readonly property var th: Theme.of(chip)
    property string repo
    property bool sel

    readonly property bool esAur: repo === "aur"

    width: rotulo.implicitWidth + Config.em
    height: rotulo.implicitHeight + .3 * Config.em
    radius: .55 * Config.em
    color: esAur ? "transparent" : sel ? th.pri : th.s3
    border.width: esAur ? 1.5 : 0
    border.color: sel ? th.onpric : th.ter

    Mono {
        id: rotulo
        anchors.centerIn: parent
        text: chip.repo
        size: .72
        font.weight: 650
        color: chip.esAur ? (chip.sel ? chip.th.onpric : chip.th.ter) : chip.sel ? chip.th.onpri : chip.th.on
    }
}
