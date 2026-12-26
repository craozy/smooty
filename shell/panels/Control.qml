import QtQuick
import Quickshell.Bluetooth
import Quickshell.Services.Pipewire
import "../core"
import "../widgets"
import "../bar/bar.js" as B
import "ctl.js" as K
import "../core/auris.js" as A

// El Centro de control, como `ctl()` del prototipo.
Column {
    id: control

    property var panel

    readonly property real em: Config.em
    readonly property var adapter: Bluetooth.defaultAdapter
    readonly property var sink: Pipewire.defaultAudioSink
    readonly property var source: Pipewire.defaultAudioSource

    spacing: .9 * em

    // La red y el brillo se leen solo mientras el panel está.
    Component.onCompleted: {
        Core.watch("net");
        Core.watch("brightness");
    }
    Component.onDestruction: {
        Core.unwatch("net");
        Core.unwatch("brightness");
    }

    function _checked(key) {
        switch (key) {
        case "wifi":
            return Core.net.wifi;
        case "bt":
            return adapter !== null && adapter.enabled;
        case "dnd":
            return Notifs.dnd;
        case "night":
            // El ajuste: con horario, de día la luz está apagada aunque esté prendido.
            return Config.c.night === 1;
        case "awake":
            return Ctl.awake;
        default:
            return Ctl.rec !== 0;
        }
    }

    function _available(key) {
        if (key === "wifi")
            return Core.net.available;
        return key !== "bt" || adapter !== null;
    }

    function _toggle(key) {
        switch (key) {
        case "wifi":
            Core.wifiRadio(!Core.net.wifi);
            break;
        case "bt":
            adapter.enabled = !adapter.enabled;
            break;
        case "dnd":
            Notifs.setDnd(!Notifs.dnd);
            break;
        case "night":
            // Según el ajuste y no según lo que está prendido: si falló, no queda trabado.
            Config.set("night", Config.c.night === 1 ? 0 : 1);
            break;
        case "awake":
            Ctl.awake = !Ctl.awake;
            break;
        default:
            Ctl.toggleRec();
        }
    }

    PwObjectTracker {
        objects: [control.sink, control.source].filter(n => n !== null)
    }

    Head {
        width: control.width
        title: I18n.t("Centro de control")

        Btn {
            objectName: "bloquear"
            square: true
            icon: "lock"
            // También cierra el panel.
            onClicked: Ctl.lock()
        }

        Btn {
            objectName: "ajustes"
            square: true
            icon: "tune"
            // Abre o cierra Ajustes en el monitor del panel; al abrirla, se cierra el panel.
            onClicked: Settings.toggle(Panels.shown.screen || Panels.focusedScreen())
        }
    }

    Grid {
        id: tiles
        width: control.width
        columns: 3
        spacing: .5 * control.em

        Repeater {
            model: K.TILES

            Tile {
                required property var modelData
                readonly property string key: modelData[0]

                objectName: key
                width: (tiles.width - 2 * tiles.spacing) / 3
                icon: modelData[1]
                text: I18n.t(modelData[2])
                checked: control._checked(key)
                enabled: control._available(key)
                opacity: enabled ? 1 : .4
                onClicked: control._toggle(key)
            }
        }
    }

    // El modo juego, a lo ancho debajo de los mosaicos (`gmTile` del prototipo).
    JuegoTile {
        objectName: "juego"
        width: control.width
    }

    // Los auriculares conectados que informan batería, como `hpCard` del prototipo: BlueZ da un
    // solo porcentaje (sin el de cada lado ni el del estuche).
    Rectangle {
        id: auris
        objectName: "auriculares"
        width: control.width
        height: aurisCol.implicitHeight + 1.4 * control.em
        visible: Auriculares.shown
        radius: 1.4 * control.em * Config.c.redondez / 100
        color: Theme.of(auris).s1

        IconCircle {
            id: aurisIco
            x: .9 * control.em
            y: .7 * control.em
            // Como los demás íconos del panel; solo con auriculares.
            icon: Auriculares.shown ? "headphones" : ""
        }

        Column {
            id: aurisCol
            x: .9 * control.em
            y: .7 * control.em
            width: parent.width - 1.8 * control.em
            spacing: .45 * control.em

            Column {
                x: aurisIco.width + .8 * control.em
                width: parent.width - x
                height: Math.max(implicitHeight, aurisIco.height)

                Label {
                    text: I18n.t("Auriculares")
                    weight: 700
                }

                Label {
                    text: I18n.t("Conectados por Bluetooth")
                    size: .86
                    dim: true
                }
            }

            Flow {
                width: parent.width
                spacing: .35 * control.em

                Repeater {
                    model: Auriculares.list

                    Rectangle {
                        id: pieza

                        required property var modelData
                        readonly property bool low: modelData.level <= A.LOW
                        readonly property color fg: low ? Theme.of(pieza).err : Theme.of(pieza).on

                        objectName: "bateria-auriculares"
                        width: piezaFila.implicitWidth + 1.25 * control.em
                        height: 2 * control.em
                        radius: control.em
                        color: Theme.of(pieza).s2

                        Row {
                            id: piezaFila
                            x: .55 * control.em
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: .4 * control.em

                            // La pila, llena hasta la batería.
                            Rectangle {
                                anchors.verticalCenter: parent.verticalCenter
                                width: .45 * control.em
                                height: control.em
                                radius: .2 * control.em
                                color: Theme.of(pieza).s3
                                clip: true

                                Rectangle {
                                    anchors.bottom: parent.bottom
                                    width: parent.width
                                    height: parent.height * pieza.modelData.level / 100
                                    color: pieza.low ? Theme.of(pieza).err : Theme.of(pieza).pri
                                }
                            }

                            Label {
                                objectName: "nivel"
                                anchors.verticalCenter: parent.verticalCenter
                                text: (Auriculares.list.length > 1 ? pieza.modelData.name + " " : "") + K.pct(pieza.modelData.level)
                                size: .86
                                weight: 650
                                color: pieza.fg
                                textFormat: Text.PlainText
                            }
                        }
                    }
                }
            }
        }
    }

    Volume {
        objectName: "volumen"
        width: control.width
        label: I18n.t("Volumen")
        icon: "volume_up"
        node: control.sink
    }

    Opt {
        objectName: "brillo"
        width: control.width
        visible: Core.brightness.available
        label: I18n.t("Brillo del monitor")
        valueText: K.pct(Core.brightness.percent)

        Slider {
            width: parent.width
            icon: "brightness_6"
            value: Core.brightness.percent
            onMoved: v => Core.setBrightness(v)
        }
    }

    Volume {
        objectName: "microfono"
        width: control.width
        visible: control.source !== null
        label: I18n.t("Micrófono")
        icon: "mic"
        node: control.source
    }

    // El volumen de una salida o de una entrada de audio.
    component Volume: Opt {
        id: vol

        property var node: null
        property string icon: ""
        readonly property bool ready: node !== null && node.audio !== null
        readonly property int percent: ready ? B.volPercent(node.audio.volume) : 0

        valueText: K.pct(percent)

        Slider {
            width: parent.width
            icon: K.sliderIcon(vol.icon, vol.ready && vol.node.audio.muted)
            value: Math.min(100, vol.percent)
            onMoved: v => {
                // Mover el volumen quita el silencio.
                if (vol.ready) {
                    vol.node.audio.muted = false;
                    vol.node.audio.volume = v / 100;
                }
            }
        }
    }
}
