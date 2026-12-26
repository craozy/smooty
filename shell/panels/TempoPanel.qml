import QtQuick
import QtQuick.Shapes
import "../core"
import "../widgets"
import "../settings" as S
import "../bar/bar.js" as B
import "../core/tempo.js" as T

// El panel del temporizador, como `timP` del prototipo: pestañas Pomodoro (el anillo ondulado, los
// ciclos, Reiniciar, Iniciar o Pausar y Saltar) y Temporizador (1 · 5 · 10 · 15 · 30 min o mm:ss a
// mano, Cancelar, Iniciar o Pausar y +1 min). Lo que corre está en `Tempo`: sigue con el panel
// cerrado.
Column {
    id: root

    objectName: "temporizador"

    readonly property var th: Theme.of(root)
    readonly property real em: Config.em
    readonly property var c: Config.c
    // Icon.qml pide Qt ≥ 6.7: con un Qt más viejo (el de los tests) va sin íconos.
    readonly property bool iconos: Qt.createComponent("../bar/Icon.qml").status === Component.Ready

    // Lo asigna PanelItem.
    property var panel: null
    // Lo escrito a mano no se entiende.
    property bool err: false

    readonly property bool pomo: Temporizador.tab === "pomo"
    readonly property var po: Temporizador.pomo
    readonly property var tm: Temporizador.timer
    // El temporizador ya empezó (corre o está en pausa).
    readonly property bool va: tm.tot > 0
    // Lo que muestra el anillo: lo que falta y el total.
    readonly property real resta: pomo ? po.left : va ? tm.left : tm.set
    readonly property real total: pomo ? po.tot : va ? tm.tot : tm.set
    readonly property real progress: total > 0 ? resta / total : 1

    // Lo escrito: con Enter empieza; si no se entiende, lo dice.
    function escrito(texto, enter) {
        const v = T.parse(texto);
        if (v) {
            err = false;
            Temporizador.timerSet(v);
            if (enter)
                Temporizador.timerGo();
        } else if (enter) {
            err = true;
        }
    }

    spacing: .9 * em
    Component.onCompleted: forceActiveFocus()

    Head {
        width: root.width
        title: I18n.t("Temporizador")

        Btn {
            objectName: "ajustes-modulo"
            square: true
            icon: root.iconos ? "tune" : ""
            onClicked: {
                Settings.open("modulos", Panels.shown.screen);
                Settings.jump = "mc-tim";
            }
        }
    }

    S.Pestanas {
        objectName: "pestanas"
        width: root.width
        iconos: root.iconos
        options: [["pomo", I18n.t("Pomodoro"), "timer", 0], ["tim", I18n.t("Temporizador"), "hourglass_top", 0]]
        current: Temporizador.tab
        onPicked: v => {
            Temporizador.tab = v;
            root.err = false;
        }
    }

    // El anillo ondulado, como `.tmbig`: lo que falta adentro.
    Item {
        id: anillo
        objectName: "anillo"
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(15 * root.em, .8 * root.width)
        height: width

        Shape {
            width: 100
            height: 100
            scale: anillo.width / 100
            transformOrigin: Item.TopLeft
            layer.enabled: true
            layer.samples: 4

            ShapePath {
                fillColor: "transparent"
                strokeColor: root.th.s2
                strokeWidth: 3.5

                PathAngleArc {
                    centerX: 50
                    centerY: 50
                    radiusX: 43.5
                    radiusY: 43.5
                    startAngle: 0
                    sweepAngle: 360
                }
            }

            ShapePath {
                fillColor: "transparent"
                strokeColor: root.progress < .003 ? "transparent" : root.pomo && root.po.ph !== "foco" ? root.th.ter : root.th.pri
                strokeWidth: 5
                capStyle: ShapePath.RoundCap
                joinStyle: ShapePath.RoundJoin

                PathSvg {
                    path: T.wave(root.progress)
                }
            }
        }

        Column {
            anchors.centerIn: parent
            spacing: .25 * root.em

            Label {
                objectName: "falta"
                anchors.horizontalCenter: parent.horizontalCenter
                text: B.mmss(Math.ceil(root.resta))
                size: 3.1
                weight: 800
                tabular: true
            }

            Label {
                objectName: "etapa"
                anchors.horizontalCenter: parent.horizontalCenter
                width: Math.min(implicitWidth, 11 * root.em)
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                text: root.pomo ? T.label(root.po, root.c, I18n.t) : root.va ? (root.tm.run ? I18n.t("Falta") : I18n.t("En pausa")) : I18n.t("Elegí cuánto")
                size: .88
                dim: true
            }
        }
    }

    // ---------- Pomodoro ----------

    // Los ciclos: los hechos llenos y el de ahora más grande.
    Row {
        objectName: "ciclos"
        anchors.horizontalCenter: parent.horizontalCenter
        visible: root.pomo
        spacing: .4 * root.em

        Repeater {
            model: T.dots(root.po, root.c)

            Rectangle {
                required property string modelData

                objectName: "ciclo-" + (modelData || "no")
                width: .6 * root.em
                height: width
                radius: width / 2
                color: modelData !== "" ? root.th.pri : root.th.s3
                scale: modelData === "at" ? 1.35 : 1
            }
        }
    }

    Controles {
        width: root.width
        visible: root.pomo
        izq: "restart_alt"
        izqName: "reiniciar"
        corre: root.po.run
        principal: root.po.run ? I18n.t("Pausar") : root.po.left < root.po.tot ? I18n.t("Seguir") : I18n.t("Iniciar")
        der: "skip_next"
        derName: "saltar"
        onIzquierda: Temporizador.pomoReset()
        onMedio: Temporizador.pomoGo()
        onDerecha: Temporizador.pomoSkip()
    }

    Label {
        objectName: "despues"
        width: root.width
        visible: root.pomo
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        text: T.after(root.po, root.c, I18n.t) + (root.c.pdnd === "si" ? "\n" + I18n.t("No molestar se activa mientras te concentrás") : "")
        size: .86
        dim: true
    }

    // ---------- Temporizador ----------

    Row {
        id: atajos
        width: root.width
        visible: !root.pomo && !root.va
        spacing: .3 * root.em

        Repeater {
            model: [1, 5, 10, 15, 30]

            Rectangle {
                id: chip

                required property int modelData
                readonly property bool sel: root.tm.set === modelData * 60

                objectName: "atajo-" + modelData
                width: (atajos.width - 4 * atajos.spacing) / 5
                height: 2.75 * root.em
                radius: 1.375 * root.em * Math.min(1, Config.c.redondez / 100)
                color: sel ? root.th.pric : tocar.containsMouse ? root.th.s2 : "transparent"
                border.width: sel ? 0 : 1.5
                border.color: root.th.s3

                Label {
                    anchors.centerIn: parent
                    text: I18n.t("{0} min", chip.modelData)
                    weight: 600
                    size: .9
                    color: chip.sel ? root.th.onpric : root.th.on
                }

                MouseArea {
                    id: tocar
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        root.err = false;
                        campo.text = "";
                        Temporizador.timerSet(chip.modelData * 60);
                    }
                }
            }
        }
    }

    Field {
        id: campo
        objectName: "otro"
        width: root.width
        visible: !root.pomo && !root.va
        h: 2.75
        icon: root.iconos ? "edit" : ""
        placeholder: I18n.t("Otro: mm:ss")
        bad: root.err
        onTextChanged: root.escrito(text, false)
        onAccepted: root.escrito(campo.text, true)
    }

    Label {
        objectName: "otro-mal"
        visible: !root.pomo && !root.va && root.err
        text: I18n.t("Escribilo como 7:30 o 45.")
        color: root.th.err
        size: .86
    }

    Controles {
        width: root.width
        visible: !root.pomo
        izq: "close"
        izqName: "cancelar"
        izqOn: root.va
        corre: root.tm.run
        principal: root.tm.run ? I18n.t("Pausar") : root.va ? I18n.t("Seguir") : I18n.t("Iniciar")
        der: "add"
        derName: "mas"
        onIzquierda: Temporizador.timerCancel()
        onMedio: Temporizador.timerGo()
        onDerecha: Temporizador.timerPlus()
    }

    // Los tres botones, como `.tmk`: dos cuadrados a los costados y el principal en el medio.
    component Controles: Item {
        id: ctl

        property string izq
        property string izqName
        property bool izqOn: true
        property bool corre
        property string principal
        property string der
        property string derName
        readonly property real em: Config.em
        readonly property bool iconos: Qt.createComponent("../bar/Icon.qml").status === Component.Ready

        signal izquierda
        signal medio
        signal derecha

        height: 3.4 * em

        Btn {
            objectName: ctl.izqName
            width: 3.6 * ctl.em
            height: parent.height
            icon: ctl.iconos ? ctl.izq : ""
            enabled: ctl.izqOn
            opacity: enabled ? 1 : .38
            onClicked: ctl.izquierda()
        }

        Btn {
            objectName: "principal"
            x: 4 * ctl.em
            width: parent.width - 8 * ctl.em
            height: parent.height
            kind: "p"
            icon: ctl.iconos ? (ctl.corre ? "pause" : "play_arrow") : ""
            text: ctl.principal
            onClicked: ctl.medio()
        }

        Btn {
            objectName: ctl.derName
            anchors.right: parent.right
            width: 3.6 * ctl.em
            height: parent.height
            icon: ctl.iconos ? ctl.der : ""
            onClicked: ctl.derecha()
        }
    }
}
