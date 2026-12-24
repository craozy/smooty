import QtQuick
import Quickshell
import "../../core"
import "../../widgets" as W
import "../../panels/notifs.js" as N

// Ajustes → Notificaciones: cómo se muestran los avisos y qué apps quedan silenciadas.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    readonly property var c: Config.c
    // Icon.qml pide Qt ≥ 6.7; con menos, las filas van sin íconos.
    property bool iconos: Qt.createComponent("../../bar/Icon.qml").status === Component.Ready
    // Como texto: así las filas se rearman solo cuando cambian las apps, no con cada aviso ni
    // al silenciar una.
    readonly property string _apps: JSON.stringify(N.apps(Notifs.list, c.mudas))

    // El ícono del último aviso de la app que traiga uno.
    function _icono(app) {
        const nota = Notifs.list.find(n => n.app === app && n.icon !== "");
        return nota ? N.iconSource("", nota.icon, name => Quickshell.iconPath(name, true)) : "";
    }

    function _silenciar(app, muda) {
        const otras = c.mudas.filter(a => a !== app);
        Config.set("mudas", muda ? otras.concat([app]) : otras);
    }

    spacing: 1.4 * Config.em

    W.Group {
        width: parent.width
        title: I18n.t("Avisos")

        W.SetRow {
            label: I18n.t("No molestar")
            desc: I18n.t("Se guardan sin mostrarse")

            W.Switch {
                objectName: "dnd"
                checked: seccion.c.dnd === 1
                onToggled: Notifs.setDnd(!checked)
            }
        }

        W.SetRow {
            label: I18n.t("Duración en pantalla")

            W.Seg {
                objectName: "duracion"
                options: [["3", "3 s"], ["5", "5 s"], ["10", "10 s"]]
                current: seccion.c.tn
                onPicked: v => Config.set("tn", v)
            }
        }

        W.SetRow {
            label: I18n.t("Conservar el historial")
            desc: I18n.t("También después de reiniciar")

            W.Switch {
                objectName: "hist"
                checked: seccion.c.hist === 1
                onToggled: Config.set("hist", checked ? 0 : 1)
            }
        }

        W.SetRow {
            label: I18n.t("Mostrar los urgentes siempre")
            desc: I18n.t("Aun en juegos o con No molestar")

            W.Switch {
                objectName: "crit"
                checked: seccion.c.crit === 1
                onToggled: Config.set("crit", checked ? 0 : 1)
            }
        }
    }

    W.Group {
        width: parent.width
        title: I18n.t("Por app")

        W.Empty {
            objectName: "sin-apps"
            width: parent.width
            visible: seccion._apps === "[]"
            text: I18n.t("Todavía no llegó ningún aviso.")
        }

        Repeater {
            model: JSON.parse(seccion._apps)

            W.SetRow {
                id: fila

                required property string modelData

                objectName: "fila-app"
                label: modelData
                icon: seccion.iconos ? "notifications" : ""

                // El ícono de la app, encima del círculo de la fila; si no carga, queda el de avisos.
                W.IconCircle {
                    objectName: "icono-app"
                    parent: fila
                    x: fila.padX
                    y: (fila.height - height) / 2
                    visible: fila.icon !== "" && hasImage
                    fit: true
                    source: seccion._icono(fila.modelData)
                }

                W.Switch {
                    objectName: "interruptor-app"
                    checked: seccion.c.mudas.indexOf(fila.modelData) < 0
                    onToggled: seccion._silenciar(fila.modelData, checked)
                }
            }
        }
    }
}
