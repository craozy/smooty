import QtQuick
import "../core"

// El idioma del teclado. Solo se ve si el compositor lo informa; el clic pasa al siguiente.
Island {
    id: isla

    shown: Core.keyboard !== null
    full: natural([codigo.implicitWidth])
    onActivated: Core.switchLayout()

    Text {
        id: codigo
        anchors.verticalCenter: parent.verticalCenter
        text: Core.keyboard ? Core.keyboard.short : ""
        color: Theme.on
        font: isla.font(600)
    }
}
