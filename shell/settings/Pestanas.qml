import QtQuick
import "../core"
import "../widgets"

// Pestañas como `.seg.wtab`: botones del mismo ancho con ícono, texto y una cuenta. `options` es
// [[valor, texto, ícono, cuenta]]; la cuenta se ve si es más de 0. Avisa con `picked`.
Item {
    id: tabs

    property var options: []
    property string current: ""
    // Icon.qml pide Qt ≥ 6.7: sin él, van sin ícono.
    property bool iconos: false

    signal picked(string value)

    readonly property real em: Config.em
    readonly property real gap: .2 * em

    implicitWidth: 20 * em
    implicitHeight: 2.75 * em

    Repeater {
        model: tabs.options

        Item {
            id: tab

            required property var modelData
            required property int index
            readonly property bool sel: modelData[0] === tabs.current
            readonly property bool first: index === 0
            readonly property bool last: index === tabs.options.length - 1
            readonly property real outer: 1.4 * tabs.em
            property color fg: sel ? Theme.onpri : Theme.on
            property color bg: sel ? Theme.pri : Theme.s2

            objectName: "pestana-" + modelData[0]
            x: index * (width + tabs.gap)
            width: (tabs.width - (tabs.options.length - 1) * tabs.gap) / Math.max(1, tabs.options.length)
            height: tabs.height

            Behavior on fg {
                ColorAnimation { duration: Motion.still ? 0 : 200 }
            }
            Behavior on bg {
                ColorAnimation { duration: Motion.still ? 0 : 200 }
            }

            // Qt 6.4 no tiene radios por esquina: como en Seg, el de radio mayor cubre todo y el
            // de radio menor tapa la mitad de adentro.
            Rectangle {
                anchors.fill: parent
                radius: tab.first || tab.last ? Math.max(tab.outer, inner.value) : inner.value
                color: tab.bg
            }

            Rectangle {
                visible: tab.first !== tab.last
                x: tab.first ? parent.width / 2 : 0
                width: parent.width / 2
                height: parent.height
                radius: Math.min(tab.outer, inner.value)
                color: tab.bg
            }

            Row {
                anchors.centerIn: parent
                spacing: .5 * tabs.em

                Loader {
                    active: tabs.iconos && tab.modelData[2] !== ""
                    visible: active
                    anchors.verticalCenter: parent.verticalCenter
                    source: "../bar/Icon.qml"
                    onLoaded: {
                        item.text = Qt.binding(() => tab.modelData[2]);
                        item.color = Qt.binding(() => tab.fg);
                        item.size = Qt.binding(() => 1.25 * tabs.em);
                    }
                }

                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    text: tab.modelData[1]
                    color: tab.fg
                    size: .9
                    weight: 650
                }

                Rectangle {
                    visible: tab.modelData[3] > 0
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.max(1.35 * tabs.em, cuenta.implicitWidth + .7 * tabs.em)
                    height: 1.35 * tabs.em
                    radius: height / 2
                    color: Theme.ter

                    Label {
                        id: cuenta
                        objectName: "cuenta-" + tab.modelData[0]
                        anchors.centerIn: parent
                        text: String(tab.modelData[3])
                        color: Theme.onter
                        size: .8
                        weight: 700
                    }
                }
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: tabs.picked(tab.modelData[0])
            }

            Ease {
                id: inner
                kind: "sp"
                goal: (tab.sel ? 1.4 : .5 * Config.c.redondez / 100) * tabs.em
            }
        }
    }
}
