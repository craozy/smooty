import QtQuick
import "../core"

// La píldora del modo juego, al lado del reloj (`#p-game` del prototipo): se ve mientras está
// prendido o con su panel abierto (más tenue si ya se apagó). Un clic abre el panel. La pone Bar
// en el centro.
Island {
    id: isla

    readonly property var th: Theme.of(isla)
    readonly property color ink: isla.th.onpric

    shown: ModoJuego.on || Panels.current === "game"
    tint: isla.th.pric
    opacity: ModoJuego.on ? 1 : .6
    full: natural([icono.item ? icono.width : null, texto.implicitWidth])

    onActivated: Panels.toggle("game", isla.output)

    // Icon.qml pide Qt ≥ 6.7: con un Qt más viejo (el de los tests) la isla queda sin ícono.
    Loader {
        id: icono

        readonly property Component icon: Qt.createComponent("Icon.qml")

        sourceComponent: icon.status === Component.Ready ? icon : null
        anchors.verticalCenter: parent.verticalCenter
        onLoaded: {
            item.text = "sports_esports";
            item.color = Qt.binding(() => isla.ink);
        }
    }

    Text {
        id: texto
        objectName: "texto"
        anchors.verticalCenter: parent.verticalCenter
        text: I18n.t("Modo juego")
        color: isla.ink
        font: isla.font(700, .94)
    }
}
