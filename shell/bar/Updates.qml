import QtQuick
import "../core"
import "../core/config.js" as C
import "../core/actualiz.js" as U
import "bar.js" as B

// Actualizaciones: cuántas hay pendientes, en el estilo elegido: Ícono con número (una insignia
// al lado), Solo número (en una píldora llena; sin pendientes, el ícono) o Punto. Sin pendientes
// se esconde si así se eligió (salvo mientras actualiza o con su panel abierto). Mientras
// actualiza, el ícono sube y baja. El número salta cuando cambia.
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    // Estilo; las vistas previas de Ajustes → Módulos lo fijan.
    property string look: Config.c.actualiz
    // Datos de muestra {count, running}: con ellos no se lee nada y no es un botón.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.actualiz, look)
    readonly property int count: sample !== null ? sample.count : Actualizaciones.count
    readonly property bool running: sample !== null ? !!sample.running : Actualizaciones.running
    readonly property string cuenta: count > 0 ? String(count) : ""
    readonly property bool numero: style === "numero" && cuenta !== ""

    button: sample === null
    shown: sample !== null || !U.hidden(Config.c, count, running, Panels.current === "upd")
    gap: .4 * em
    full: numero ? .85 * em + pildora.width + .3 * em
        : natural([icono.width, style === "icono" && cuenta !== "" ? insignia.width : null])

    onCountChanged: {
        if (!Motion.still) {
            salto.jump(.9);
            salto.target = 1;
        }
    }

    Spring {
        id: salto
        kind: "fast"
        target: 1
    }

    // El ícono; mientras actualiza sube y baja, como `upb` del prototipo.
    Item {
        id: icono
        objectName: "icono"
        anchors.verticalCenter: parent.verticalCenter
        visible: !isla.numero
        width: visible ? 1.2 * isla.em : 0
        height: 1.2 * isla.em

        LazyIcon {
            id: glifo
            x: (parent.width - width) / 2
            text: "system_update_alt"
            transform: Translate {
                id: baja
            }
        }

        SequentialAnimation {
            objectName: "rebote"
            running: isla.running && !Motion.still && isla.visible
            loops: Animation.Infinite
            onRunningChanged: if (!running) baja.y = 0
            NumberAnimation { target: baja; property: "y"; to: .18 * isla.em; duration: 550; easing.type: Easing.InOutQuad }
            NumberAnimation { target: baja; property: "y"; to: 0; duration: 550; easing.type: Easing.InOutQuad }
        }

        // Punto: con el aro del color de fondo, como el de las notificaciones.
        Rectangle {
            objectName: "punto"
            visible: isla.style === "punto" && isla.cuenta !== ""
            x: icono.width / 2 + .22 * isla.em - 2
            y: icono.height / 2 - .72 * isla.em - 2
            width: .6 * isla.em + 4
            height: width
            radius: width / 2
            color: isla.th.surface
            scale: salto.value

            Rectangle {
                anchors.centerIn: parent
                width: .6 * isla.em
                height: width
                radius: width / 2
                color: isla.th.ter
            }
        }
    }

    // Ícono con número: la insignia, como `.upn`.
    Rectangle {
        id: insignia
        objectName: "insignia"
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.style === "icono" && isla.cuenta !== ""
        width: Math.max(height, cifra.implicitWidth + .7 * isla.em)
        height: 1.25 * isla.em
        radius: Math.min(height / 2, isla.em)
        color: isla.th.ter
        scale: salto.value

        Text {
            id: cifra
            objectName: "cifra"
            anchors.centerIn: parent
            text: isla.cuenta
            color: isla.th.onter
            font: isla.font(750, .8, true)
        }
    }

    // Solo número: en una píldora llena.
    Rectangle {
        id: pildora
        objectName: "numero"
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.numero
        height: isla.height - .6 * isla.em
        width: visible ? Math.max(height, cifraGrande.implicitWidth + 1.5 * isla.em) : 0
        radius: height / 2 * Math.min(1, Config.c.redondez / 100)
        color: isla.th.pri
        scale: salto.value

        Text {
            id: cifraGrande
            anchors.centerIn: parent
            text: isla.cuenta
            color: isla.th.onpri
            font: isla.font(750, .94, true)
        }
    }
}
