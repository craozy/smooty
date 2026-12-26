import QtQuick
import "../core"

// La vista previa de un estilo de Alt + Tab en Ajustes → Ventanas, como `atMini` del prototipo:
// tres ventanas en chiquito (las primeras de verdad, o una terminal, un editor y una carpeta), con
// la del medio elegida. StyleTile la crea con `look` y `sample`.
Item {
    id: mini

    readonly property var th: Theme.of(mini)
    readonly property real em: Config.em

    property string look: "vista"
    // Los Material Symbols de las tres ventanas.
    property var sample: ["terminal", "code", "folder"]
    readonly property bool shown: true
    readonly property bool iconos: Ia.iconos
    readonly property bool lista: look === "lista"

    width: caja.width
    height: caja.height

    Rectangle {
        id: caja
        width: (mini.lista ? 6.6 * mini.em : filas.implicitWidth) + .7 * mini.em
        height: (mini.lista ? columna.implicitHeight : filas.implicitHeight) + .7 * mini.em
        radius: .9 * mini.em
        color: Qt.alpha(mini.th.surface, .88)

        Row {
            id: filas
            x: .35 * mini.em
            y: .35 * mini.em
            visible: !mini.lista
            spacing: .3 * mini.em

            Repeater {
                model: mini.lista ? [] : mini.sample

                Rectangle {
                    id: ventana

                    required property string modelData
                    required property int index
                    readonly property bool sel: index === 1

                    width: (mini.look === "vista" ? 2.5 : 1.75) * mini.em
                    height: (mini.look === "vista" ? 1.65 : 1.75) * mini.em
                    radius: mini.look === "vista" ? .35 * mini.em : sel ? width / 2 : .55 * mini.em
                    color: mini.look === "vista" ? mini.th.s1 : sel ? mini.th.pri : mini.th.s2
                    border.width: mini.look === "vista" ? (sel ? 2 : 1) : 0
                    border.color: sel ? mini.th.pri : mini.th.s3

                    // La barra de título de la ventana.
                    Rectangle {
                        visible: mini.look === "vista"
                        x: .2 * mini.em
                        y: .18 * mini.em
                        width: parent.width - .4 * mini.em
                        height: .16 * mini.em
                        radius: .1 * mini.em
                        color: mini.th.s3
                    }

                    Simbolo {
                        anchors.centerIn: parent
                        nombre: ventana.modelData
                        color: mini.look === "iconos" && ventana.sel ? mini.th.onpri : mini.th.pri
                    }
                }
            }
        }

        Column {
            id: columna
            x: .35 * mini.em
            y: .35 * mini.em
            width: 6.6 * mini.em
            visible: mini.lista
            spacing: .15 * mini.em

            Repeater {
                model: mini.lista ? mini.sample : []

                Rectangle {
                    id: fila

                    required property string modelData
                    required property int index

                    width: columna.width
                    height: 1.05 * mini.em
                    radius: .35 * mini.em
                    color: index === 1 ? mini.th.pric : "transparent"

                    Row {
                        x: .3 * mini.em
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: .3 * mini.em

                        Simbolo {
                            anchors.verticalCenter: parent.verticalCenter
                            nombre: fila.modelData
                            color: fila.index === 1 ? mini.th.onpric : mini.th.pri
                        }

                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: columna.width - 1.75 * mini.em
                            height: .2 * mini.em
                            radius: .1 * mini.em
                            color: mini.th.s3
                        }
                    }
                }
            }
        }
    }

    // Un Material Symbol chiquito, si Icon.qml carga.
    component Simbolo: Loader {
        id: simbolo

        property string nombre: ""
        property color color: mini.th.pri

        width: .85 * mini.em
        height: width
        active: mini.iconos
        source: "../bar/Icon.qml"
        onLoaded: {
            item.text = Qt.binding(() => simbolo.nombre);
            item.size = Qt.binding(() => .85 * mini.em);
            item.color = Qt.binding(() => simbolo.color);
        }
    }
}
