import QtQuick
import "../core"
import "../core/config.js" as C
import "bar.js" as B

// Ajustes, en el estilo elegido: Ícono, Giro (un engranaje que gira al pasar el puntero) o
// Texto (el ícono y "Ajustes"). Al tocarla, la barra abre o cierra la ventana de Ajustes en
// su monitor (Bar.qml, `Settings.toggle`).
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    // Estilo; las vistas previas de Ajustes → Módulos lo fijan.
    property string look: Config.c.ajustes
    // Con muestra ({}) es una vista previa: no es un botón y el engranaje gira solo.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.ajustes, look)
    readonly property bool giro: style === "giro"
    // La vista previa va y vuelve cada 1,5 s, como `gir` del prototipo.
    property bool _vuelta: false
    // Ángulo del engranaje, en grados.
    readonly property real angle: giro ? girar.value : 0

    button: sample === null
    full: natural([icono.width, style === "texto" ? texto.implicitWidth : null])

    Island.Ease {
        id: girar
        kind: "sp"
        goal: isla.giro && (isla.hovered || isla._vuelta) ? 90 : 0
    }

    LazyIcon {
        id: icono
        objectName: "icono"
        text: isla.giro ? "settings" : "tune"
        rotation: isla.angle
    }

    Text {
        id: texto
        objectName: "texto"
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.style === "texto"
        text: I18n.t("Ajustes")
        color: isla.th.on
        font: isla.font()
    }

    Timer {
        objectName: "vuelta"
        interval: 1500
        repeat: true
        running: isla.sample !== null && isla.giro && !Motion.still && isla.visible
        onTriggered: isla._vuelta = !isla._vuelta
        onRunningChanged: isla._vuelta = false
    }
}
