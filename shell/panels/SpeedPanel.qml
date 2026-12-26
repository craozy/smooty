import QtQuick
import QtQuick.Shapes
import "../core"
import "../widgets"
import "../bar/islands.js" as I
import "../core/velocidad.js" as V

// El panel de la velocidad de internet, como `netP` del prototipo: la interfaz y la red, la bajada
// y la subida del último minuto con lo de ahora y el pico, y lo de hoy. Mientras está abierto, el
// núcleo mide (aunque el módulo no esté en la barra).
Column {
    id: root

    objectName: "velocidad"

    readonly property var th: Theme.of(root)
    readonly property real em: Config.em
    // Icon.qml pide Qt ≥ 6.7: con un Qt más viejo (el de los tests) va sin íconos.
    readonly property bool iconos: Qt.createComponent("../bar/Icon.qml").status === Component.Ready
    readonly property bool wifi: Core.net.kind === "wifi"

    // Lo asigna PanelItem.
    property var panel: null

    spacing: .7 * em

    // En negrita y en el color del texto, dentro de un texto tenue.
    function fuerte(t) {
        return "<b><font color=\"" + th.on + "\">" + t + "</font></b>";
    }

    Component.onCompleted: {
        Velocidad.watch(true);
        Core.watch("net");
    }
    Component.onDestruction: {
        Velocidad.watch(false);
        Core.unwatch("net");
    }

    Head {
        width: root.width
        title: I18n.t("Velocidad de internet")

        Btn {
            objectName: "ajustes-modulo"
            square: true
            icon: root.iconos ? "tune" : ""
            onClicked: {
                Settings.open("modulos", Panels.shown.screen);
                Settings.jump = "mc-net";
            }
        }
    }

    Item {
        width: root.width
        height: Math.max(red.implicitHeight, senal.implicitHeight)

        Row {
            width: parent.width - (senal.visible ? senal.width + .6 * root.em : 0)
            anchors.verticalCenter: parent.verticalCenter
            spacing: .5 * root.em

            Loader {
                anchors.verticalCenter: parent.verticalCenter
                active: root.iconos
                visible: active
                source: "../bar/Icon.qml"
                onLoaded: {
                    item.text = Qt.binding(() => Velocidad.iface === "" ? "wifi_off" : Core.net.kind === "ethernet" ? "lan" : "wifi");
                    item.color = Qt.binding(() => root.th.dim);
                    item.size = Qt.binding(() => 1.1 * root.em);
                }
            }

            Label {
                id: red
                objectName: "interfaz"
                anchors.verticalCenter: parent.verticalCenter
                text: V.ifaceText(Velocidad.iface, Core.net, I18n.t)
                size: .86
                dim: true
                elide: Text.ElideRight
                textFormat: Text.PlainText
            }
        }

        Label {
            id: senal
            objectName: "senal"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            visible: Velocidad.iface !== "" && root.wifi
            text: I18n.t("Señal {0} %", Core.net.signal)
            size: .86
            dim: true
        }
    }

    Tarjeta {
        objectName: "bajada"
        width: root.width
        arrow: "↓"
        label: I18n.t("Bajada")
        tint: root.th.pri
        now: Velocidad.down
        values: Velocidad.downs
    }

    Tarjeta {
        objectName: "subida"
        width: root.width
        arrow: "↑"
        label: I18n.t("Subida")
        tint: root.th.ter
        now: Velocidad.up
        values: Velocidad.ups
    }

    Label {
        objectName: "hoy"
        width: root.width
        text: I18n.t("Hoy: {0} bajados · {1} subidos", root.fuerte(V.total(Velocidad.todayDown, I18n.t)), root.fuerte(V.total(Velocidad.todayUp, I18n.t)))
        textFormat: Text.StyledText
        size: .86
        dim: true
        wrapMode: Text.Wrap
    }

    // Una de las dos, como `.ncd`: lo de ahora, el gráfico del último minuto y el pico.
    component Tarjeta: Rectangle {
        id: tarjeta

        readonly property var th: Theme.of(tarjeta)
        readonly property real em: Config.em
        property string arrow
        property string label
        property color tint
        property real now
        property var values: []

        height: col.implicitHeight + 1.7 * em
        radius: 1.4 * em * Config.c.redondez / 100
        color: th.s1

        Column {
            id: col
            x: em
            y: .85 * tarjeta.em
            width: parent.width - 2 * tarjeta.em
            spacing: .35 * tarjeta.em

            Item {
                width: col.width
                height: Math.max(nombre.implicitHeight, valor.implicitHeight)

                Row {
                    id: nombre
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: .3 * tarjeta.em

                    Label {
                        text: tarjeta.arrow
                        weight: 800
                        color: tarjeta.tint
                    }

                    Label {
                        text: tarjeta.label
                        weight: 650
                    }
                }

                Label {
                    id: valor
                    objectName: "ahora"
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    text: V.speed(tarjeta.now, Config.c.unidad, I18n.t)
                    size: 1.5
                    weight: 800
                    tabular: true
                }
            }

            Shape {
                id: grafico

                readonly property var d: I.spark(V.norm(tarjeta.values), width, height)

                width: col.width
                height: 3.6 * tarjeta.em
                layer.enabled: true
                layer.samples: 4

                ShapePath {
                    fillColor: Qt.rgba(tarjeta.tint.r, tarjeta.tint.g, tarjeta.tint.b, .28)
                    strokeColor: "transparent"

                    PathSvg {
                        path: grafico.d.area
                    }
                }

                ShapePath {
                    fillColor: "transparent"
                    strokeColor: tarjeta.tint
                    strokeWidth: 1.8
                    joinStyle: ShapePath.RoundJoin
                    capStyle: ShapePath.RoundCap

                    PathSvg {
                        path: grafico.d.line
                    }
                }
            }

            Item {
                width: col.width
                height: ultimo.implicitHeight

                Label {
                    id: ultimo
                    text: I18n.t("Últimos 60 s")
                    size: .86
                    dim: true
                }

                Label {
                    objectName: "pico"
                    anchors.right: parent.right
                    text: I18n.t("Pico {0}", "<b><font color=\"" + tarjeta.th.on + "\">" + V.speed(V.peak(tarjeta.values), Config.c.unidad, I18n.t) + "</font></b>")
                    textFormat: Text.StyledText
                    size: .86
                    dim: true
                }
            }
        }
    }
}
