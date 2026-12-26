import QtQuick
import "../core"
import "../core/juego.js" as J
import "../panels"
import "../widgets" as W

// Ajustes → Atajos, «Selector de emojis» (`mc-emo` del prototipo): escribir o copiar lo elegido,
// el tono de piel, los recientes y probarlo.
W.Group {
    id: grupo

    readonly property var c: Config.c
    readonly property var recientes: Emojis.recientes
    // La combinación de Super + ., como está en Ajustes → Atajos.
    readonly property string combo: I18n.keys(J.atajo(Core.binds, c.atajos, "emojis", "Super + ."))

    objectName: "mc-emo"
    title: I18n.t("Selector de emojis")

    W.SetRow {
        label: I18n.t("Al elegir un emoji")
        desc: I18n.t("Escribir lo pone en el campo donde estabas; si no hay ninguno, se copia")

        W.Seg {
            objectName: "emoAl"
            options: I18n.opts([["escribir", "Escribir"], ["copiar", "Copiar"]])
            current: grupo.c.emoAl
            onPicked: v => Config.set("emoAl", v)
        }
    }

    W.SetRow {
        label: I18n.t("Tono de piel")
        desc: I18n.t("Para manos y gestos")

        TonosPiel {}
    }

    W.SetRow {
        objectName: "fila-recientes"
        label: I18n.t("Recientes")
        desc: grupo.recientes.length > 0 ? I18n.t("{0} emojis: {1}", grupo.recientes.length, grupo.recientes.slice(0, 8).join(" ")) : I18n.t("Vacío")
        textFormat: Text.PlainText

        W.Btn {
            objectName: "borrarRecientes"
            enabled: grupo.recientes.length > 0
            opacity: enabled ? 1 : .45
            text: I18n.t("Borrar")
            onClicked: Emojis.borrarRecientes()
        }
    }

    W.SetRow {
        objectName: "fila-probar"
        label: I18n.t("Probar")
        desc: I18n.t("{0} desde cualquier campo de texto", grupo.combo)

        W.Btn {
            objectName: "abrirEmojis"
            kind: "p"
            icon: "add_reaction"
            text: I18n.t("Abrir")
            onClicked: Panels.toggle("emoji", Settings.screen)
        }
    }
}
