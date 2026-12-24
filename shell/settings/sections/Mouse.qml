import QtQuick
import "../../core"
import "../../widgets" as W

// Ajustes → Mouse: el cursor de Smooty (Bibata Modern con los colores del tema), otro de los
// instalados, o el que ya hubiera.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    readonly property var c: Config.c
    readonly property bool propio: c.cursor === "smooty"
    readonly property bool instalado: c.cursor === "tema"
    readonly property var temas: Core.cursor.themes

    function elegir(modo) {
        // Sin uno elegido, el primero: así se ve algo enseguida.
        if (modo === "tema" && c.curTema === "" && temas.length > 0)
            Config.set("curTema", temas[0]);
        Config.set("cursor", modo);
    }

    spacing: 1.4 * Config.em

    W.Group {
        width: parent.width
        title: I18n.t("Cursor")

        W.SetRow {
            objectName: "fila-cursor"
            label: I18n.t("Cursor")
            desc: Core.cursor.msg !== "" ? I18n.msg(Core.cursor.msg)
                : seccion.propio && Core.cursor.busy ? I18n.t("Dibujando el cursor…")
                : seccion.propio ? I18n.t("Bibata Modern con los colores del tema. La primera vez baja los dibujos de GitHub.")
                : ""
            descColor: Core.cursor.msg !== "" ? Theme.err : Theme.dim

            W.Seg {
                objectName: "seg-cursor"
                options: [["sistema", I18n.t("El de siempre")], ["smooty", "Smooty"], ["tema", I18n.t("Otro instalado")]]
                current: seccion.c.cursor
                disabled: seccion.temas.length > 0 || seccion.instalado ? [] : ["tema"]
                onPicked: v => seccion.elegir(v)
            }
        }

        W.SetRow {
            objectName: "fila-tema"
            visible: seccion.instalado
            label: I18n.t("Tema")

            W.Select {
                objectName: "cur-tema"
                options: {
                    const list = seccion.temas.map(t => [t, t]);
                    // El elegido puede no estar más: igual se muestra.
                    if (seccion.c.curTema !== "" && seccion.temas.indexOf(seccion.c.curTema) < 0)
                        list.unshift([seccion.c.curTema, seccion.c.curTema]);
                    return list;
                }
                current: seccion.c.curTema
                overlay: seccion.win && seccion.win.overlay ? seccion.win.overlay : null
                onPicked: t => Config.set("curTema", t)
            }
        }

        W.SetRow {
            objectName: "fila-color"
            visible: seccion.propio
            label: I18n.t("Color")
            desc: I18n.t("Oscuro y Claro no cambian con el modo; Acento usa el color principal.")

            W.Seg {
                objectName: "seg-color"
                options: [["oscuro", I18n.t("Oscuro")], ["claro", I18n.t("Claro")], ["acento", I18n.t("Acento")]]
                current: seccion.c.curColor
                onPicked: v => Config.set("curColor", v)
            }
        }

        W.SetRow {
            objectName: "fila-sombra"
            visible: seccion.propio
            label: I18n.t("Sombra")

            W.Switch {
                objectName: "cur-sombra"
                checked: seccion.c.curSombra === 1
                onToggled: Config.set("curSombra", seccion.c.curSombra === 1 ? 0 : 1)
            }
        }

        W.SetRow {
            objectName: "fila-tamano"
            full: true
            visible: seccion.c.cursor !== "sistema"

            W.RangeOpt {
                label: I18n.t("Tamaño")
                key: "curTam"
                min: 16
                max: 64
                unit: " px"
            }
        }

        W.SetRow {
            objectName: "fila-muestra"
            full: true
            visible: seccion.propio && Core.cursor.preview !== "" && !Core.cursor.busy

            Row {
                spacing: 1.4 * Config.em

                Repeater {
                    model: ["left_ptr", "hand2", "xterm", "wait", "crossed_circle", "bd_double_arrow"]

                    Image {
                        required property string modelData

                        width: 3 * Config.em
                        height: width
                        sourceSize: Qt.size(96, 96)
                        // La carpeta cambia de nombre con los colores: la imagen se vuelve a leer.
                        source: Core.cursor.preview !== "" ? "file://" + Core.cursor.preview.split("/").map(encodeURIComponent).join("/") + "/" + modelData + ".png" : ""
                    }
                }
            }
        }
    }
}
