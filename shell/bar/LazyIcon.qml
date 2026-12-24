import QtQuick

// Un Icon cargado aparte, y solo si hay ícono: Icon.qml pide Qt ≥ 6.7 y así la isla que
// lo usa carga (y se prueba) también sin él.
Loader {
    id: carga

    property string text: ""

    anchors.verticalCenter: parent ? parent.verticalCenter : undefined
    active: text !== ""
    source: "Icon.qml"
    onLoaded: item.text = Qt.binding(() => carga.text)
}
