import QtQuick
import "../core"
import "../core/juego.js" as J
import "../widgets" as W

// Ajustes → Energía, «Rendimiento y juegos» (`gmGrp` del prototipo): el perfil de energía de
// power-profiles-daemon y las opciones del modo juego.
W.Group {
    id: grupo

    // Sin Icon.qml (Qt < 6.7) las filas van sin ícono.
    property bool iconos: false

    readonly property var c: Config.c
    readonly property var power: Core.power
    readonly property var disponibles: power ? power.available : []
    readonly property string atajo: I18n.keys(J.atajo(Core.binds, c.atajos, "juego", "Super + G"))

    objectName: "mc-gm"
    title: I18n.t("Rendimiento y juegos")

    W.SetRow {
        objectName: "fila-perfil"
        label: I18n.t("Perfil de energía")
        // El aviso del núcleo (sin power-profiles-daemon o un cambio que no pudo hacer) va primero.
        desc: grupo.power && grupo.power.error ? I18n.msg(grupo.power.error)
            : ModoJuego.on && grupo.power && grupo.power.current === "performance" ? I18n.t("Lo puso el Modo juego")
            : I18n.t("Ahorro estira la batería; Rendimiento sube los relojes")
        icon: grupo.iconos ? "speed" : ""

        W.Seg {
            objectName: "perfil"
            options: I18n.opts(J.PERFILES)
            current: grupo.power ? grupo.power.current : ""
            disabled: J.PERFILES.map(p => p[0]).filter(p => grupo.disponibles.indexOf(p) < 0)
            onPicked: v => Core.setPowerProfile(v)
        }
    }

    W.SetRow {
        objectName: "fila-juego"
        label: I18n.t("Modo juego")
        desc: ModoJuego.on ? (ModoJuego.auto ? I18n.t("Encendido solo: hay un juego abierto") : I18n.t("Encendido")) : I18n.t("Apagado · {0}", grupo.atajo)
        icon: grupo.iconos ? "sports_esports" : ""

        W.Switch {
            objectName: "modoJuego"
            checked: ModoJuego.on
            onToggled: ModoJuego.toggle()
        }
    }

    W.SetRow {
        label: I18n.t("Encender solo al abrir un juego")
        desc: I18n.t("Con Steam o con cualquier juego en pantalla completa; se apaga al cerrarlo")

        W.Switch {
            objectName: "jAuto"
            checked: grupo.c.jAuto === "si"
            onToggled: Config.set("jAuto", grupo.c.jAuto === "si" ? "no" : "si")
        }
    }

    W.SetRow {
        label: I18n.t("Ocultar la barra en juegos de pantalla completa")
        desc: I18n.t("Con cualquier ventana en pantalla completa mientras está encendido; vuelve al salir")

        W.Switch {
            objectName: "jBarra"
            checked: grupo.c.jBarra === "si"
            onToggled: Config.set("jBarra", grupo.c.jBarra === "si" ? "no" : "si")
        }
    }

    // La nota de debajo, como `.rnote`.
    W.Label {
        width: grupo.width
        topPadding: .4 * Config.em
        leftPadding: .3 * Config.em
        text: I18n.t("Mientras está encendido: No molestar, los fondos animados en pausa, sin desenfoque ni animaciones en la shell, perfil Rendimiento y frecuencia variable siempre. Al apagarlo vuelve todo como estaba, salvo lo que hayas cambiado a mano.")
        size: .86
        dim: true
        wrapMode: Text.Wrap
    }
}
