import QtQuick
import "../core"
import "../core/ia.js" as A
import "../core/iaf.js" as F
import "../panels" as P
import "../widgets" as W
import "webwall.js" as WW

// Ajustes → Apariencia → Fondo, pestaña Crear, como `gGen` del prototipo: una descripción, la
// resolución y "Generar" → cuatro opciones que el núcleo ya guardó en la carpeta de fondos;
// tocar una la pone de fondo con el círculo. Solo en la nube, con un proveedor que cree imágenes
// (OpenAI o Google Gemini); si no, dice por qué.
Column {
    id: crear

    // Icon.qml pide Qt ≥ 6.7: sin él, va sin íconos.
    property bool iconos: false
    // El monitor donde se elige.
    property string screen: Settings.screen
    // La resolución elegida; vacía, la del monitor.
    property string elegida: ""

    readonly property real em: Config.em
    readonly property var ia: Config.c.ia
    readonly property var g: IaExtras.crear
    readonly property bool generando: g.state === "generando"
    readonly property string engine: A.engine("gen", ia, Core.ai)
    readonly property string porQueNo: F.genWhy(ia, Core.ai, I18n.t)
    readonly property var mon: WW.monitor(Core.display.outputs, screen)
    readonly property string res: elegida || (mon ? WW.forMonitor(mon.w, mon.h) : WW.RES[WW.RES.length - 1][0])
    readonly property string actual: Config.c.fondoPropio

    spacing: .6 * em

    function generar() {
        const q = campo.text.trim();
        if (q === "") {
            campo.forceActiveFocus();
            return;
        }
        const r = WW.res(res);
        IaExtras.crearFondos(q, r[1], r[2]);
    }

    // Pone de fondo la opción `path`, creciendo desde donde se tocó.
    function usar(path, punto) {
        Ctl.wallFrom(screen, punto.x, punto.y);
        Config.set("fondoPropio", path);
        Config.set("semilla", 0);
    }

    W.Group {
        width: crear.width

        W.SetRow {
            full: true

            Column {
                width: parent.width
                spacing: .4 * crear.em

                W.Label {
                    leftPadding: .3 * crear.em
                    text: I18n.t("Describí el fondo")
                    weight: 700
                }

                W.Field {
                    id: campo
                    objectName: "campo-crear"
                    width: parent.width
                    h: 2.9
                    pad: 1
                    textSize: 1
                    icon: crear.iconos ? "auto_awesome" : ""
                    placeholder: I18n.t("un bosque con neblina violeta")
                    onAccepted: crear.generar()
                }
            }
        }

        W.SetRow {
            label: I18n.t("Resolución")
            desc: crear.mon ? I18n.t("Tu monitor es de {0}", crear.mon.w + " × " + crear.mon.h) : ""

            W.Seg {
                objectName: "seg-res-crear"
                options: WW.RES.map(r => [r[0], r[3]])
                current: crear.res
                onPicked: v => crear.elegida = v
            }
        }

        W.SetRow {
            objectName: "fila-generar"
            label: I18n.t("Generar")
            desc: crear.engine === "nube" ? I18n.t("Se pinta en la nube con {0}, en {1}", A.providerName(crear.ia.proveedor), WW.label(crear.res)) : I18n.t("No hay ningún motor disponible")

            P.EngineChip {
                objectName: "chip-crear"
                engine: crear.engine
            }

            W.Btn {
                objectName: "generar"
                kind: "p"
                enabled: !crear.generando && crear.engine !== "none"
                opacity: enabled ? 1 : .45
                icon: crear.iconos ? "auto_awesome" : ""
                text: crear.g.state === "listo" ? I18n.t("Generar otras") : I18n.t("Generar")
                onClicked: crear.generar()
            }
        }

        // Por qué no se puede, mientras pinta, las cuatro opciones o el error.
        W.SetRow {
            full: true
            visible: crear.porQueNo !== "" || crear.g.state !== ""

            Column {
                width: parent.width
                spacing: .6 * crear.em

                W.Label {
                    objectName: "por-que-no"
                    width: parent.width
                    visible: crear.porQueNo !== "" && crear.g.state !== "generando"
                    text: crear.porQueNo
                    wrapMode: Text.Wrap
                    weight: 650
                }

                // Pintando: la barra va y viene (el proveedor no dice cuánto falta).
                Column {
                    width: parent.width
                    visible: crear.generando
                    spacing: .4 * crear.em

                    Item {
                        width: parent.width
                        height: cancelar.height

                        W.Label {
                            objectName: "creando"
                            anchors.verticalCenter: parent.verticalCenter
                            text: I18n.t("Pintando…")
                            weight: 650
                        }

                        W.Btn {
                            id: cancelar
                            objectName: "cancelar-crear"
                            anchors.right: parent.right
                            kind: "t"
                            text: I18n.t("Cancelar")
                            onClicked: IaExtras.crearCancelar()
                        }
                    }

                    Rectangle {
                        width: parent.width
                        height: .5 * crear.em
                        radius: height / 2
                        color: Theme.s2
                        clip: true

                        Rectangle {
                            id: barrita
                            width: parent.width / 3
                            height: parent.height
                            radius: height / 2
                            color: Theme.pri

                            SequentialAnimation on x {
                                running: crear.generando && crear.visible && !Motion.still
                                loops: Animation.Infinite
                                NumberAnimation { from: -barrita.width; to: barrita.parent.width; duration: 1400; easing.type: Easing.InOutQuad }
                            }
                        }
                    }
                }

                W.Label {
                    objectName: "error-crear"
                    width: parent.width
                    visible: crear.g.state === "error"
                    text: crear.g.error
                    color: Theme.err
                    wrapMode: Text.Wrap
                }

                Column {
                    width: parent.width
                    visible: crear.g.state === "listo"
                    spacing: .5 * crear.em

                    Row {
                        spacing: .5 * crear.em

                        W.Label {
                            objectName: "opciones-titulo"
                            anchors.verticalCenter: parent.verticalCenter
                            text: F.genTitle(crear.g.paths.length, crear.g.q, I18n.t)
                            textFormat: Text.PlainText
                            weight: 650
                        }

                        P.EngineChip {
                            anchors.verticalCenter: parent.verticalCenter
                            engine: "nube"
                        }
                    }

                    Grid {
                        id: grilla
                        columns: 2
                        spacing: .5 * crear.em
                        width: parent.width

                        Repeater {
                            model: crear.g.paths

                            Rectangle {
                                id: opcion

                                required property string modelData
                                required property int index
                                readonly property bool on: crear.actual === modelData

                                objectName: "opcion-" + index
                                width: (grilla.width - grilla.spacing) / 2
                                height: width * 9 / 16
                                radius: crear.em * Config.c.redondez / 100
                                color: Theme.s2
                                clip: true

                                Image {
                                    anchors.fill: parent
                                    source: "file://" + opcion.modelData.split("/").map(encodeURIComponent).join("/")
                                    sourceSize.width: 640
                                    fillMode: Image.PreserveAspectCrop
                                    asynchronous: true
                                }

                                // La que está puesta, con anillo.
                                Rectangle {
                                    anchors.fill: parent
                                    visible: opcion.on
                                    radius: parent.radius
                                    color: "transparent"
                                    border.width: 4
                                    border.color: Theme.pri
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: m => crear.usar(opcion.modelData, opcion.mapToItem(null, m.x, m.y))
                                }
                            }
                        }
                    }

                    W.Label {
                        width: parent.width
                        text: I18n.t("Tocá una para usarla. Queda guardada en Mis fondos.")
                        dim: true
                        size: .86
                        wrapMode: Text.Wrap
                    }
                }
            }
        }
    }

    // `.rnote`
    W.Label {
        x: .3 * crear.em
        width: crear.width - 2 * x
        text: I18n.t("Crear fondos usa la nube, con OpenAI o Google Gemini. El motor local no crea imágenes.")
        dim: true
        size: .86
        wrapMode: Text.Wrap
    }
}
