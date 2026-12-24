import QtQuick
import "../core"
import "wallpapers.js" as F

// Los fondos en cuadrícula, con un anillo en el elegido.
GridView {
    id: grilla

    property var items: []
    property string selected: ""
    property string current: ""

    readonly property real em: Config.em
    readonly property real gap: .7 * em
    // Lugar para el anillo de los bordes.
    readonly property real pad: 6
    readonly property int columns: F.columns(width - 2 * pad, 11 * em, gap)
    readonly property int k: F.find(items, selected)

    signal picked(string path)

    // La tarjeta lleva la mitad de la separación de cada lado.
    leftMargin: pad - gap / 2
    rightMargin: leftMargin
    topMargin: leftMargin
    bottomMargin: leftMargin
    cellWidth: Math.floor((width - 2 * leftMargin) / columns)
    cellHeight: (cellWidth - gap) * 9 / 16 + gap
    implicitHeight: Math.min(Math.ceil(items.length / columns) * cellHeight + 2 * topMargin, 22.5 * em)
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    model: items

    function _mostrar() {
        if (k >= 0)
            positionViewAtIndex(k, GridView.Contain);
    }

    onKChanged: _mostrar()
    Component.onCompleted: Qt.callLater(_mostrar)

    delegate: Item {
        id: celda

        required property var modelData
        required property int index
        readonly property bool sel: modelData.path === grilla.selected

        width: grilla.cellWidth
        height: grilla.cellHeight

        // 6 px de `pri` con 3 px de `surface` adentro.
        Repeater {
            model: celda.sel ? [[6, foto.th.pri], [3, foto.th.surface]] : []

            Rectangle {
                required property var modelData

                anchors.fill: foto
                anchors.margins: -modelData[0]
                radius: foto.radius + modelData[0]
                color: modelData[1]
            }
        }

        Picture {
            id: foto
            objectName: "fondo-" + celda.index
            Accessible.name: F.label(celda.modelData.path)
            anchors.fill: parent
            anchors.margins: grilla.gap / 2
            path: celda.modelData.path
            current: celda.modelData.path === grilla.current
            radius: 1.1 * grilla.em * Config.c.redondez / 100
            onClicked: grilla.picked(celda.modelData.path)
        }
    }
}
