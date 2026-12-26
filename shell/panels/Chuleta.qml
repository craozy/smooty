import QtQuick
import "../core"
import "../widgets"
import "../core/core.js" as K
import "../settings/keys.js" as KS
import "chuleta.js" as H

// La chuleta de atajos, como `ksP` del prototipo: la misma lista que Ajustes → Atajos, en grupos
// y en columnas, con buscador, las teclas como `kbd`, los choques marcados y una nota de la sesión.
// «Cambiar atajos» abre Ajustes → Atajos.
Column {
    id: view

    // Lo pone PanelHost: {name, transient, close}.
    property var panel: null

    readonly property var th: Theme.of(view)
    readonly property real em: Config.em
    readonly property real rk: Config.c.redondez / 100
    readonly property var rows: KS.current(Core.binds, Config.c.atajos, I18n.t)
    readonly property var grupos: H.sheet(rows, buscar.text, I18n.t)
    readonly property int cuantas: H.count(width, em)
    readonly property var columnas: H.columns(grupos, cuantas)
    readonly property string sesion: K.sessionName(Core.compositor)
    readonly property string nota: H.note(Core.compositor)
    readonly property bool iconos: Ia.iconos

    spacing: .9 * em

    Component.onCompleted: buscar.forceActiveFocus()

    Head {
        width: view.width
        title: I18n.t("Atajos de teclado")

        Btn {
            objectName: "cambiar"
            icon: view.iconos ? "edit" : ""
            text: I18n.t("Cambiar atajos")
            onClicked: Settings.open("atajos", Panels.shown.screen)
        }
    }

    Field {
        id: buscar
        objectName: "buscar"
        width: view.width
        h: 2.9
        icon: view.iconos ? "search" : ""
        placeholder: I18n.t("Buscar: captura, escritorio, emojis…")
    }

    // Dónde los guarda Smooty en el compositor de la sesión, como `.knote`.
    Rectangle {
        objectName: "nota"
        width: view.width
        height: notaTexto.implicitHeight + 1.3 * view.em
        radius: view.em * view.rk
        color: view.th.s1
        visible: view.sesion !== ""

        Loader {
            x: .85 * view.em
            y: .7 * view.em
            active: view.iconos
            source: "../bar/Icon.qml"
            onLoaded: {
                item.text = "info";
                item.size = Qt.binding(() => 1.15 * view.em);
                item.color = Qt.binding(() => view.th.pri);
            }
        }

        Label {
            id: notaTexto
            x: (view.iconos ? 2.6 : .85) * view.em
            y: .65 * view.em
            width: parent.width - x - .85 * view.em
            textFormat: Text.StyledText
            wrapMode: Text.Wrap
            size: .88
            text: "<b>" + I18n.t("Sesión: {0}.", view.sesion) + "</b>" + (view.nota ? " " + I18n.t(view.nota) : "")
        }
    }

    // Los grupos en columnas, como `.kcols`.
    Row {
        objectName: "columnas"
        width: view.width
        spacing: 1.2 * view.em
        visible: view.grupos.length > 0

        Repeater {
            model: view.columnas

            Column {
                required property var modelData

                width: (view.width - (view.cuantas - 1) * 1.2 * view.em) / view.cuantas
                spacing: 1 * view.em

                Repeater {
                    model: parent.modelData

                    Grupo {
                        required property var modelData

                        width: parent.width
                        g: view.grupos[modelData]
                    }
                }
            }
        }
    }

    Empty {
        objectName: "vacio"
        width: view.width
        visible: view.grupos.length === 0
        text: I18n.t("Ningún atajo coincide.")
    }

    Teclas {
        objectName: "pie"
        width: view.width
        tokens: H.foot(view.rows)
    }

    // Un grupo, como `.kg`: el título con su ícono y las filas.
    component Grupo: Column {
        id: grupo

        property var g: ({ title: "", icon: "", items: [] })

        objectName: "grupo-" + g.title
        spacing: .1 * view.em

        Row {
            leftPadding: .45 * view.em
            bottomPadding: .3 * view.em
            spacing: .45 * view.em

            Loader {
                anchors.verticalCenter: parent.verticalCenter
                active: view.iconos
                source: "../bar/Icon.qml"
                onLoaded: {
                    item.text = Qt.binding(() => grupo.g.icon);
                    item.size = Qt.binding(() => 1.1 * view.em);
                    item.color = Qt.binding(() => view.th.pri);
                }
            }

            Label {
                anchors.verticalCenter: parent.verticalCenter
                text: grupo.g.title
                color: view.th.pri
                weight: 700
            }
        }

        Repeater {
            model: grupo.g.items

            Fila {
                required property var modelData

                width: grupo.width
                it: modelData
            }
        }
    }

    // Un atajo, como `.kit`: el nombre (y con quién choca) y las teclas.
    component Fila: Item {
        id: fila

        property var it: ({ id: "", label: "", keys: [], dupe: "" })

        objectName: "atajo-" + it.id
        implicitHeight: Math.max(2.4 * view.em, textos.implicitHeight + .5 * view.em)

        Rectangle {
            anchors.fill: parent
            radius: .8 * view.em * view.rk
            color: view.th.s1
            visible: encima.hovered
        }

        HoverHandler {
            id: encima
        }

        Column {
            id: textos
            x: .45 * view.em
            anchors.verticalCenter: parent.verticalCenter
            width: fila.width - x - teclas.width - 1.05 * view.em

            Label {
                width: parent.width
                text: fila.it.label
                size: .92
                weight: 600
                wrapMode: Text.Wrap
            }

            Label {
                objectName: "choque"
                width: parent.width
                visible: fila.it.dupe !== ""
                text: I18n.t("Repetido con {0}", fila.it.dupe)
                color: Theme.err
                size: .8
                weight: 650
                wrapMode: Text.Wrap
            }
        }

        Row {
            id: teclas
            objectName: "teclas"
            anchors.right: parent.right
            anchors.rightMargin: .45 * view.em
            anchors.verticalCenter: parent.verticalCenter
            spacing: .2 * view.em

            Repeater {
                model: fila.it.keys

                Row {
                    required property string modelData
                    required property int index

                    spacing: .2 * view.em

                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: index > 0
                        text: "+"
                        dim: true
                        size: .72
                    }

                    Kbd {
                        anchors.verticalCenter: parent.verticalCenter
                        text: I18n.keys(modelData)
                        min: 1.75
                        bad: fila.it.dupe !== ""
                    }
                }
            }
        }
    }
}
