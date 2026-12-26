import QtQuick
import "../core"

// Los tres puntos mientras busca o instala, como `.think`.
Row {
    id: puntos

    spacing: .3 * Config.em

    Repeater {
        model: 3

        Rectangle {
            id: punto

            required property int index

            width: .45 * Config.em
            height: width
            radius: width / 2
            color: Theme.of(punto).pri
            opacity: .3

            SequentialAnimation on opacity {
                running: puntos.visible && !Motion.still
                loops: Animation.Infinite
                PauseAnimation { duration: 150 * punto.index }
                NumberAnimation { to: 1; duration: 300 }
                NumberAnimation { to: .3; duration: 300 }
                PauseAnimation { duration: 400 - 150 * punto.index }
            }
        }
    }
}
