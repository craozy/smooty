import QtQuick

// Un ícono del prototipo (`ic()`), si se puede dibujar (ver Look.glyph).
Loader {
    id: icono

    property string name: ""
    property color color: Look.on
    property real size: 1.35 * Look.em

    width: size
    height: size
    sourceComponent: name !== "" ? Look.glyph : null
    onLoaded: {
        item.text = Qt.binding(() => icono.name);
        item.color = Qt.binding(() => icono.color);
        item.size = Qt.binding(() => icono.size);
    }
}
