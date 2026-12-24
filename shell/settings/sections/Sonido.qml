import QtQuick
import Quickshell
import Quickshell.Services.Pipewire
import "../../core"
import ".."
import "../../widgets" as W
import "../../panels/ctl.js" as K
import "../sound.js" as S

// Ajustes → Sonido: salidas, volumen por app, entradas y reducción de ruido.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    readonly property var c: Config.c
    readonly property var nodos: Pipewire.nodes.values
    readonly property var salidas: S.outputs(nodos)
    readonly property var entradas: S.inputs(nodos)
    readonly property var flujos: S.streams(nodos)
    readonly property var sink: Pipewire.defaultAudioSink
    readonly property var source: Pipewire.defaultAudioSource
    readonly property int maximo: S.maxVolume(c.mas)

    // Icon.qml pide Qt ≥ 6.7: con un Qt más viejo (el de los tests) la sección va sin íconos.
    readonly property bool iconos: Qt.createComponent("../../bar/Icon.qml").status === Component.Ready

    spacing: 1.4 * Config.em

    // Sin esto Pipewire no informa el volumen ni las propiedades de los nodos.
    PwObjectTracker {
        objects: seccion.salidas.concat(seccion.entradas, seccion.flujos)
    }

    // Una salida o una entrada, con el botón para elegirla.
    // Las listas van en un ScriptModel: con la lista suelta, el Repeater rehace todas las filas
    // cuando aparece o se va un nodo, y corta un arrastre.

    component Dispositivo: W.SetRow {
        id: fila

        property var node: null
        property bool enUso: false
        property bool entrada: false
        readonly property var info: S.device(node, entrada, I18n.t)

        signal elegido

        label: info.label
        desc: info.desc
        icon: seccion.iconos ? info.icon : ""

        W.Btn {
            objectName: "usar"
            text: fila.enUso ? I18n.t("En uso") : I18n.t("Usar")
            kind: fila.enUso ? "p" : ""
            onClicked: fila.elegido()
        }
    }

    // El volumen de un nodo, de 0 al máximo.
    component Volumen: W.Opt {
        id: vol

        property var node: null
        property string icon: ""
        readonly property bool ready: node !== null && node.audio !== null
        readonly property int percent: ready ? S.toPercent(node.audio.volume) : 0

        valueText: K.pct(percent)

        W.Slider {
            objectName: "barra"
            width: vol.width
            icon: seccion.iconos ? K.sliderIcon(vol.icon, vol.ready && vol.node.audio.muted) : ""
            value: Math.min(100, vol.percent * 100 / seccion.maximo)
            onMoved: v => {
                // Mover el volumen quita el silencio.
                if (vol.ready) {
                    vol.node.audio.muted = false;
                    vol.node.audio.volume = S.toVolume(Math.round(v * seccion.maximo / 100));
                }
            }
        }
    }

    W.Group {
        objectName: "salida"
        width: parent.width
        title: I18n.t("Salida")

        Repeater {
            model: ScriptModel {
                values: seccion.salidas
            }

            Dispositivo {
                required property var modelData

                objectName: "salida-fila"
                node: modelData
                enUso: seccion.sink === modelData
                onElegido: Pipewire.preferredDefaultAudioSink = modelData
            }
        }

        W.SetRow {
            objectName: "general"
            visible: seccion.sink !== null
            full: true

            Volumen {
                objectName: "general-opt"
                width: parent.width
                label: I18n.t("Volumen general")
                icon: "volume_up"
                node: seccion.sink
            }
        }

        W.SetRow {
            label: I18n.t("Permitir más de 100 %")
            desc: I18n.t("Puede distorsionar")

            W.Switch {
                objectName: "mas"
                checked: seccion.c.mas === 1
                onToggled: Config.set("mas", seccion.c.mas === 1 ? 0 : 1)
            }
        }
    }

    W.Group {
        objectName: "apps"
        width: parent.width
        title: I18n.t("Volumen por app")

        Repeater {
            model: ScriptModel {
                values: seccion.flujos
            }

            W.SetRow {
                id: app

                required property var modelData

                objectName: "app-fila"
                full: true

                Volumen {
                    objectName: "app"
                    width: parent.width
                    label: S.streamLabel(app.modelData, seccion.flujos)
                    icon: "music_note"
                    node: app.modelData
                }
            }
        }

        W.Empty {
            objectName: "sin-apps"
            width: parent.width
            visible: seccion.flujos.length === 0
            text: I18n.t("Ninguna app está sonando.")
        }
    }

    // Si la reducción de ruido no se pudo prender o apagar.
    Fallo {
        fuente: "ruido"
    }

    W.Group {
        objectName: "entrada"
        width: parent.width
        title: I18n.t("Entrada")

        Repeater {
            model: ScriptModel {
                values: seccion.entradas
            }

            Dispositivo {
                required property var modelData

                objectName: "entrada-fila"
                entrada: true
                node: modelData
                enUso: seccion.source === modelData
                onElegido: Pipewire.preferredDefaultAudioSource = modelData
            }
        }

        W.SetRow {
            objectName: "nivel"
            visible: seccion.source !== null
            full: true

            Volumen {
                width: parent.width
                label: I18n.t("Nivel")
                icon: "mic"
                node: seccion.source
            }
        }

        W.SetRow {
            objectName: "ruido-fila"
            label: I18n.t("Reducción de ruido")
            desc: Core.ruido.available ? "" : I18n.t("Hace falta noise-suppression-for-voice")

            W.Switch {
                objectName: "ruido"
                enabled: Core.ruido.available
                checked: seccion.c.ruido === 1
                onToggled: Config.set("ruido", seccion.c.ruido === 1 ? 0 : 1)
            }
        }
    }
}
