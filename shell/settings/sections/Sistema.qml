import QtQuick
import Quickshell
import "../../core"
import "../../widgets" as W
import "../../core/config.js" as C
import "../../core/core.js" as K
import "../../i18n/i18n.js" as L
import "../settings.js" as S

// Ajustes → Sistema: el equipo, lo que usa internet y la configuración de Smooty.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    readonly property var c: Config.c
    // Icon.qml pide Qt ≥ 6.7; con menos, las filas van sin íconos.
    readonly property bool iconos: Qt.createComponent("../../bar/Icon.qml").status === Component.Ready
    // Aparte, para que el campo se actualice solo si cambia la ciudad y no pise lo que se escribe.
    readonly property string ciudad: c.city
    // Lo que vuelve al estado inicial: la apariencia (también apaga la rotación de fondos) y la barra,
    // con los ajustes de sus módulos, Alt + Tab, los emojis y las opciones del modo juego (no la
    // lista de juegos ni la marca `gmPrev`: el modo juego se apaga antes y la borra él).
    readonly property var deFabrica: ["barra", "costados", "ncolor", "nancho", "lente", "lugar", "abrir", "rebote", "velocidad", "redondez", "alto",
        "separacion", "opacidad", "blur", "escala", "letra", "fuente", "fondo", "semilla", "estilo", "modo",
        "tema", "calma", "mods", "fecha", "segundos", "formato", "tags", "cancion", "volnum", "fondoPropio",
        "espacios", "reloj", "musica", "estado", "sistema", "bateria", "lanzador", "titulo", "clima", "avisos",
        "apagar", "bandeja", "idioma", "ajustes", "campana", "grupos", "divisor", "rotar", "cada", "orden",
        "porEspacio", "fondosEspacio", "pausaAnimados", "actualiz", "ocultarAct", "trafico", "unidad", "tempo", "auris",
        "revisar", "incAur", "foco", "corto", "largo", "ciclos", "pdnd", "altab", "atSolo", "emoAl", "emoTono",
        "jAuto", "jBarra"]

    function _restablecer() {
        // Antes, el modo juego devuelve lo suyo (como `ACT.reset` del prototipo).
        ModoJuego.set(false);
        // El fondo nuevo crece desde arriba al centro de cada monitor.
        for (let i = 0; i < Quickshell.screens.length; i++)
            Ctl.wallFrom(Quickshell.screens[i].name, Quickshell.screens[i].width / 2, 0);
        for (const k of deFabrica)
            Config.set(k, C.copy(C.DEF[k]));
    }

    spacing: 1.4 * Config.em

    W.Group {
        width: parent.width
        title: I18n.t("Equipo")

        W.SetRow {
            objectName: "equipo"
            icon: seccion.iconos ? "computer" : ""
            label: Core.caps ? Core.caps.os : "Linux"
            desc: Core.compositor ? I18n.t("{0}, sesión Wayland", K.sessionName(Core.compositor)) : I18n.t("Sesión Wayland")
        }

        W.SetRow {
            objectName: "smooty"
            icon: seccion.iconos ? "toolbar" : ""
            label: "Smooty"
            desc: I18n.t("Versión {0}", S.VERSION)
        }

        W.SetRow {
            objectName: "fila-idioma"
            icon: seccion.iconos ? "language" : ""
            label: I18n.t("Idioma")
            desc: I18n.t("El de la shell; las apps siguen con el del sistema")

            W.Seg {
                objectName: "idioma"
                options: [["auto", I18n.t("El del sistema")]].concat(L.NAMES)
                current: seccion.c.lengua
                onPicked: v => Config.set("lengua", v)
            }
        }
    }

    W.Group {
        width: parent.width
        title: I18n.t("Internet")

        W.SetRow {
            label: I18n.t("Ciudad del clima")
            desc: I18n.t("Vacía: no se consulta")

            W.TextBox {
                objectName: "ciudad"
                width: 12 * Config.em
                placeholder: I18n.t("Tu ciudad")
                text: seccion.ciudad
                onAccepted: text => Config.set("city", text.trim())
            }
        }

        W.SetRow {
            label: I18n.t("Tapas de discos")
            desc: I18n.t("Se bajan si el reproductor da una dirección web")

            W.Switch {
                objectName: "tapas"
                checked: seccion.c.tapas === 1
                onToggled: Config.set("tapas", checked ? 0 : 1)
            }
        }
    }

    W.Group {
        width: parent.width
        title: I18n.t("Configuración")

        W.SetRow {
            label: I18n.t("Copiar")
            desc: I18n.t("Para compartirla o pegarla en el chat")

            W.Btn {
                objectName: "copiar"
                kind: "p"
                text: copiado.running ? I18n.t("Copiado") : I18n.t("Copiar")
                onClicked: {
                    Quickshell.execDetached(["wl-copy", JSON.stringify(Config.c, null, 1)]);
                    copiado.restart();
                }

                Timer {
                    id: copiado
                    interval: 1500
                }
            }
        }

        W.SetRow {
            label: I18n.t("Restablecer")
            desc: I18n.t("Vuelve la apariencia y la barra al estado inicial")

            W.Btn {
                objectName: "restablecer"
                text: I18n.t("Restablecer")
                onClicked: seccion._restablecer()
            }
        }
    }
}
