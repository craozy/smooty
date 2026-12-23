import QtQuick

// La lista de sesiones (`select`): muestra la elegida y, con un clic, abre la lista hacia arriba
// en `overlay` (hasta 7 filas). Afuera de la lista, un clic la cierra.
Item {
    id: sel

    // Los nombres que se pueden elegir y el elegido.
    property var options: []
    property string current: ""
    // Donde se abre la lista: la vista entera.
    property Item overlay: null
    property bool opened: false

    readonly property real em: Look.em

    signal picked(string value)

    onOpenedChanged: {
        if (opened && overlay)
            lista.at = mapToItem(overlay, 0, 0);
    }

    implicitHeight: 2.75 * em
    implicitWidth: Math.max(6 * em, nombre.implicitWidth + 3.7 * em)

    Rectangle {
        anchors.fill: parent
        radius: 1.4 * sel.em
        color: area.containsMouse ? Look.s3 : Look.s2
    }

    Text {
        id: nombre
        anchors.left: parent.left
        anchors.leftMargin: 1.1 * sel.em
        anchors.right: flecha.left
        anchors.rightMargin: .5 * sel.em
        anchors.verticalCenter: parent.verticalCenter
        text: sel.current
        elide: Text.ElideRight
        color: Look.on
        textFormat: Text.PlainText
        font.family: Look.family
        font.pixelSize: Math.round(.94 * sel.em)
        font.weight: 650
    }

    // La flechita de `select` (un cuadrado de .4rem cortado en diagonal).
    Item {
        id: flecha
        anchors.right: parent.right
        anchors.rightMargin: 1.35 * sel.em - width / 2
        anchors.verticalCenter: parent.verticalCenter
        width: .55 * sel.em
        height: width
        clip: true

        Rectangle {
            width: parent.width
            height: parent.width
            y: -parent.height / 2
            rotation: 45
            color: Look.on
        }
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: sel.opened = !sel.opened
    }

    // La lista, en la capa de arriba: un clic afuera la cierra.
    Item {
        parent: sel.overlay
        anchors.fill: parent
        visible: sel.opened && sel.overlay !== null
        z: 10

        MouseArea {
            anchors.fill: parent
            onClicked: sel.opened = false
        }

        Rectangle {
            id: lista
            // Dónde está el selector en la capa; se mide al abrir.
            property point at: Qt.point(0, 0)
            readonly property real row: 2.6 * sel.em

            x: at.x
            y: at.y - height - .4 * sel.em
            width: Math.max(sel.width, 12 * sel.em)
            height: Math.min(7, sel.options.length) * row + .6 * sel.em
            radius: 1.4 * Math.min(1, Look.rk) * sel.em
            color: Look.s1
            clip: true

            Flickable {
                anchors.fill: parent
                anchors.margins: .3 * sel.em
                contentHeight: filas.height
                boundsBehavior: Flickable.StopAtBounds

                Column {
                    id: filas
                    width: parent.width

                    Repeater {
                        model: sel.options

                        Rectangle {
                            required property string modelData

                            objectName: "opcion"
                            width: filas.width
                            height: lista.row
                            radius: 1.1 * Math.min(1, Look.rk) * sel.em
                            color: modelData === sel.current ? Look.pri : fila.containsMouse ? Look.s3 : "transparent"

                            Text {
                                anchors.fill: parent
                                anchors.leftMargin: .9 * sel.em
                                anchors.rightMargin: .9 * sel.em
                                verticalAlignment: Text.AlignVCenter
                                text: parent.modelData
                                elide: Text.ElideRight
                                color: parent.modelData === sel.current ? Look.onpri : Look.on
                                textFormat: Text.PlainText
                                font.family: Look.family
                                font.pixelSize: Math.round(.94 * sel.em)
                                font.weight: 650
                            }

                            MouseArea {
                                id: fila
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    sel.opened = false;
                                    sel.picked(parent.modelData);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
