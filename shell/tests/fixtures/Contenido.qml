import QtQuick
import "../../core"

// Contenido de mentira para los tests del panel: lo que cargaría Dash.qml o Control.qml.
Column {
    property var panel

    spacing: .9 * Config.em

    Rectangle {
        width: parent.width
        height: 200
        color: "gray"
    }
}
