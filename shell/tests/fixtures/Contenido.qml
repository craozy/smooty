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

        // Un control del contenido: tiene que seguir recibiendo sus clics.
        MouseArea {
            objectName: "boton"

            property int clics: 0

            width: 40
            height: 40
            onClicked: clics++
        }
    }
}
