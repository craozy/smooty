import QtQuick
import "../core"
import "../widgets"

// Una tarjeta con ícono, texto y botones, como `.acard`.
Rectangle {
    id: aviso

    readonly property var th: Theme.of(aviso)
    property string icono
    property string texto
    // El objectName del texto.
    property string nombre
    // Terminado bien: el ícono y el texto, apagados.
    property bool hecho: false
    default property alias botones: botonera.data

    height: Math.max(3.5 * Config.em, rotulo.implicitHeight + Config.em, botonera.height + Config.em)
    radius: Config.em * Config.c.redondez / 100
    color: th.s2

    Loader {
        id: glifo
        x: .85 * Config.em
        anchors.verticalCenter: parent.verticalCenter
        active: Ia.iconos
        visible: active
        source: "../bar/Icon.qml"
        onLoaded: {
            item.text = Qt.binding(() => aviso.icono);
            item.color = Qt.binding(() => aviso.hecho ? aviso.th.dim : aviso.th.pri);
            item.size = Qt.binding(() => 1.35 * Config.em);
        }
    }

    Label {
        id: rotulo
        objectName: aviso.nombre
        x: glifo.active ? glifo.x + glifo.width + .6 * Config.em : .85 * Config.em
        width: botonera.x - x - .6 * Config.em
        anchors.verticalCenter: parent.verticalCenter
        text: aviso.texto
        weight: 650
        dim: aviso.hecho
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
    }

    Row {
        id: botonera
        anchors.right: parent.right
        anchors.rightMargin: .5 * Config.em
        anchors.verticalCenter: parent.verticalCenter
        spacing: .4 * Config.em
    }
}
