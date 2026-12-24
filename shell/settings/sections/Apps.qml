import QtQuick
import Quickshell
import "../../core"
import "../../core/apps.js" as A
import "../../widgets" as W
import ".."

// Ajustes → Apps: las apps predeterminadas, los colores de la shell en otras apps y las
// plantillas propias.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas, y si hay `iconos`).
    property var win

    readonly property bool iconos: !!(win && win.iconos)
    // Cómo está Zen según el núcleo: `sin_zen`, `flatpak`, `listo`, `falta_cargador` o `nada`.
    readonly property string zen: Core.zen.state
    // La plantilla elegida que todavía no se sumó.
    property string nueva: ""

    function basename(path) {
        return path.slice(path.lastIndexOf("/") + 1);
    }

    // La elegida queda en Smooty y, si hay un estándar, también en el sistema.
    function usar(role, id) {
        Config.set(role, id);
        for (const command of A.mimeCommands(role, id))
            Quickshell.execDetached(command);
    }

    function sumar(salida) {
        const out = salida.trim();
        if (nueva === "" || out === "")
            return;
        // Dos plantillas no escriben el mismo archivo: la nueva reemplaza a la anterior.
        const rest = Config.c.plantillas.filter(p => p.salida !== out);
        Config.set("plantillas", rest.concat({ entrada: nueva, salida: out }));
        nueva = "";
    }

    // Con Zen prendido, el núcleo puede encontrar recién ahora un flatpak: hay que prepararlo.
    onZenChanged: {
        if (zen === "flatpak" && navegadorZen.on)
            Core.zenInstall("");
    }

    spacing: 1.4 * Config.em

    W.Group {
        width: parent.width
        title: I18n.t("Predeterminadas")

        Repeater {
            model: [["nav", I18n.t("Navegador")], ["ter", I18n.t("Terminal")], ["arc", I18n.t("Archivos")], ["ed", I18n.t("Editor")]]

            W.SetRow {
                id: fila

                required property var modelData
                readonly property string role: modelData[0]
                readonly property var chosen: A.chosen(DesktopEntries.applications.values, Config.c, role)
                readonly property var options: {
                    const list = A.candidates(DesktopEntries.applications.values, role).map(a => [a.id, a.name]);
                    // La elegida puede no ser de la categoría: igual se muestra.
                    if (chosen && !list.some(o => o[0] === chosen.id))
                        list.unshift([chosen.id, chosen.name]);
                    return list;
                }

                objectName: "fila-" + role
                label: modelData[1]
                desc: options.length === 0 ? I18n.t("No hay ninguna instalada") : ""

                W.Select {
                    objectName: "app-" + fila.role
                    visible: fila.options.length > 0
                    options: fila.options
                    current: fila.chosen ? fila.chosen.id : ""
                    overlay: seccion.win && seccion.win.overlay ? seccion.win.overlay : null
                    onPicked: id => seccion.usar(fila.role, id)
                }
            }
        }
    }

    W.Group {
        width: parent.width
        title: I18n.t("Usar los colores de la shell en")

        ThemeRow {
            app: "kitty"
            name: I18n.t("Terminal")
        }

        ThemeRow {
            app: "gtk"
            name: I18n.t("Apps GTK")
        }

        ThemeRow {
            app: "qt"
            name: I18n.t("Apps Qt")
        }

        ThemeRow {
            app: "bordes"
            name: I18n.t("Bordes de ventanas")
        }

        ThemeRow {
            id: neovim
            app: "nvim"
            name: I18n.t("Neovim")
            shown: !!(Core.caps && Core.caps.nvim)
            error: on ? Core.nvim.msg : ""
            onToggled: value => {
                if (value)
                    Core.nvimInstall(false);
            }
        }

        W.SetRow {
            objectName: "nvim-preguntar"
            visible: neovim.shown && neovim.on && Core.nvim.state === "preguntar"
            desc: I18n.t("Ya tenés una configuración de Neovim. Smooty guarda una copia y pone la suya.")

            W.Btn {
                objectName: "reemplazar"
                kind: "p"
                text: I18n.t("Reemplazar")
                onClicked: Core.nvimInstall(true)
            }

            W.Btn {
                objectName: "cancelar"
                text: I18n.t("Cancelar")
                onClicked: Config.set("temas", Object.assign({}, Config.c.temas, { nvim: 0 }))
            }
        }

        ThemeRow {
            id: navegadorZen
            app: "zen"
            name: I18n.t("Zen Browser")
            // También si el núcleo encontró su perfil después de arrancar.
            shown: !!(Core.caps && Core.caps.zen) || ["", "sin_zen"].indexOf(seccion.zen) < 0
            error: on ? Core.zen.msg : ""
            note: !on ? ""
                : seccion.zen === "flatpak" ? I18n.t("Zen está instalado como flatpak: los colores se aplican al reabrirlo.")
                : seccion.zen === "sin_zen" ? I18n.t("Zen todavía no tiene perfil: Smooty lo prepara solo apenas lo abras.")
                : ""
            // En flatpak no hace falta `sudo`: se prepara el perfil sin pedir nada.
            onToggled: value => {
                if (value && seccion.zen === "flatpak")
                    Core.zenInstall("");
            }
        }

        W.SetRow {
            objectName: "zen-instalar"
            visible: navegadorZen.shown && navegadorZen.on && ["", "nada", "falta_cargador"].indexOf(seccion.zen) >= 0
            desc: seccion.zen === "falta_cargador"
                ? I18n.t("Falta el cargador en la carpeta de Zen (no estaba o una actualización lo borró). Smooty lo pone con tu contraseña.")
                : I18n.t("Para cambiar los colores sin reiniciar, Smooty instala fx-autoconfig en la carpeta de Zen y pide tu contraseña. Ese cargador corre cualquier script de la carpeta chrome/JS de tu perfil con acceso total al navegador.")

            // La contraseña solo está en el campo, y va al núcleo nada más que con el botón.
            W.TextBox {
                id: clave
                objectName: "clave"
                password: true
                placeholder: I18n.t("Contraseña")
                onVisibleChanged: if (!visible) text = ""
            }

            W.Btn {
                objectName: "instalar"
                kind: "p"
                text: seccion.zen === "falta_cargador" ? I18n.t("Instalar de nuevo") : I18n.t("Instalar")
                onClicked: {
                    if (clave.text === "")
                        return;
                    Core.zenInstall(clave.text);
                    clave.text = "";
                }
            }
        }
    }

    W.Group {
        width: parent.width
        title: I18n.t("Plantillas propias")

        Repeater {
            model: Config.c.plantillas

            W.SetRow {
                id: puesta

                required property var modelData
                required property int index
                readonly property var info: Core.themes.find(t => t.id === "propia:" + modelData.salida) || null
                readonly property string error: info ? info.msg : ""

                objectName: "plantilla"
                icon: seccion.iconos ? "description" : ""
                label: seccion.basename(modelData.entrada)
                desc: error !== "" ? modelData.salida + "\n" + I18n.msg(error) : modelData.salida
                descColor: error !== "" ? Theme.err : Theme.dim

                W.Btn {
                    objectName: "borrar"
                    square: true
                    icon: seccion.iconos ? "delete" : ""
                    onClicked: Config.set("plantillas", Config.c.plantillas.filter((p, i) => i !== puesta.index))
                }
            }
        }

        W.SetRow {
            visible: Config.c.plantillas.length < 20
            label: I18n.t("Sumar una plantilla propia")
            desc: selector.tool === "" ? I18n.t("Hace falta zenity o kdialog")
                : seccion.nueva !== "" ? seccion.basename(seccion.nueva) : ""

            W.Btn {
                objectName: "elegir"
                visible: selector.tool !== ""
                text: I18n.t("Elegir archivo")
                onClicked: selector.pick("archivo")
            }
        }

        W.SetRow {
            objectName: "plantilla-salida"
            visible: seccion.nueva !== ""

            W.TextBox {
                id: salida
                objectName: "salida"
                placeholder: I18n.t("Dónde va el resultado")
                onVisibleChanged: if (!visible) text = ""
            }

            W.Btn {
                objectName: "sumar"
                kind: "p"
                text: I18n.t("Sumar")
                onClicked: seccion.sumar(salida.text)
            }
        }
    }

    Chooser {
        id: selector
        objectName: "selector"
        onChosen: path => seccion.nueva = path
    }
}
