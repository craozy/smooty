import QtQuick
import "../core"
import "../core/config.js" as C
import "bar.js" as B

// El idioma del teclado, en el estilo elegido: Texto, Con ícono (el teclado y el código) o
// Píldora (el código en una píldora llena). Solo se ve si el compositor lo informa; el clic
// pasa al siguiente.
Island {
    id: isla

    readonly property var th: Theme.of(isla)

    // Estilo; las vistas previas de Ajustes → Módulos lo fijan.
    property string look: Config.c.idioma
    // Datos de muestra {text}: con ellos no se lee el teclado y no es un botón.
    property var sample: null

    readonly property string style: B.styleOf(C.ENUMS.idioma, look)
    readonly property bool pildora: style === "pildora"
    readonly property string codigo: sample !== null ? sample.text : Core.keyboard ? Core.keyboard.short : ""

    button: sample === null
    shown: sample !== null || Core.keyboard !== null
    pad: pildora ? .3 * em : .85 * em
    gap: .35 * em
    full: natural([style === "icono" ? teclado.width : null, caja.width])
    onActivated: Core.switchLayout()

    // Con ícono: el teclado. Se carga aparte para que no sume nada en los otros estilos.
    Loader {
        id: teclado
        anchors.verticalCenter: parent.verticalCenter
        active: isla.style === "icono"
        visible: active

        sourceComponent: LazyIcon {
            objectName: "icono"
            text: "keyboard"
        }
    }

    // El código; en Píldora, sobre un fondo lleno.
    Item {
        id: caja
        anchors.verticalCenter: parent.verticalCenter
        width: texto.implicitWidth + (isla.pildora ? 1.5 * isla.em : 0)
        height: isla.pildora ? isla.height - .6 * isla.em : texto.implicitHeight

        Rectangle {
            objectName: "pildora"
            anchors.fill: parent
            visible: isla.pildora
            radius: height / 2 * Math.min(1, Config.c.redondez / 100)
            color: isla.th.pric
        }

        Text {
            id: texto
            objectName: "codigo"
            anchors.centerIn: parent
            text: isla.codigo
            color: isla.pildora ? isla.th.onpric : isla.th.on
            font: isla.font(isla.pildora ? 750 : 600)
        }
    }
}
