import QtQuick
import "../../core"

// Contenido de mentira para los tests del panel: lo que cargaría Dash.qml o Control.qml.
Column {
    property var panel
    // El ancho que pide, en rem (0: el del panel), como el lanzador en Paquetes.
    property real ancho: 0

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
