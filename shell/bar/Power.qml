import QtQuick
import "../core"
import "../core/config.js" as C
import "bar.js" as B

// Apagar: abre el panel con bloquear, suspender, reiniciar y apagar. En el estilo elegido:
// Ícono, Acento (sobre el color de error) o Texto (el ícono y "Apagar").
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    // Estilo; las vistas previas de Ajustes → Módulos lo fijan.
    property string look: Config.c.apagar
    // Con muestra ({}) es una vista previa: no es un botón.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.apagar, look)
    readonly property bool acento: style === "acento"
    // El texto sobre el color de error, como en el prototipo.
    readonly property color _sobreError: "#2b0805"

    button: sample === null
    full: natural([icono.width, style === "texto" ? texto.implicitWidth : null])
    // En Acento el fondo es el de error, también en la barra continua o en una isla compartida.
    tint: acento ? isla.th.err : !islas || grouped ? "transparent" : isla.th.glass

    LazyIcon {
        id: icono
        objectName: "icono"
        text: "power_settings_new"
        onLoaded: item.color = Qt.binding(() => isla.acento ? isla._sobreError : isla.th.on)
    }

    Text {
        id: texto
        objectName: "texto"
        anchors.verticalCenter: parent.verticalCenter
        visible: isla.style === "texto"
        text: I18n.t("Apagar")
        color: isla.th.on
        font: isla.font()
    }
}
