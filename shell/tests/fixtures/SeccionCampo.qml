import QtQuick
import Quickshell.Io

// Sección de mentira para tst_settings_focus: un campo como TextBox (`accepted` con Enter y al
// perder el foco) con su manejador declarado, como lo escribe una sección de verdad. No avisa al
// esconderse ni al destruirse: la ventana tiene que soltar el foco antes de eso.
Column {
    property var win

    Item {
        objectName: "campo"
        width: 200
        height: 40

        property alias input: entrada
        property string _dado: ""

        signal accepted(string text)

        function _dar() {
            if (entrada.text === _dado)
                return;
            _dado = entrada.text;
            accepted(_dado);
        }

        onAccepted: text => Stub.escrituras.push(text)
        TextInput {
            id: entrada
            anchors.fill: parent
            onAccepted: parent._dar()
            onActiveFocusChanged: {
                if (!activeFocus)
                    parent._dar();
            }
        }
    }

    // Más alta que un campo, para que quede cuerpo libre donde hacer clic.
    Item {
        width: 10
        height: 100
    }
}
