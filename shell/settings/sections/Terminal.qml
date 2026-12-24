import QtQuick
import "../../core"
import "../../widgets" as W
import "../prompts.js" as P
import ".."

// Ajustes → Terminal: el estilo del prompt, y la letra y el tamaño de kitty.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    readonly property var c: Config.c
    readonly property bool starship: !!(Core.caps && Core.caps.starship)
    readonly property var letras: Core.caps && Core.caps.fonts ? Core.caps.fonts : []
    // El estilo en uso; vacío, el prompt de la persona.
    readonly property string estilo: c.temas.prompt === 1 ? c.promptEstilo : ""
    readonly property string familia: c.terLetra !== "" ? c.terLetra : P.FONT
    readonly property int tam: c.terTam > 0 ? c.terTam : P.SIZE
    // La letra va en el tema de kitty: apagado, no hay dónde ponerla.
    readonly property bool kitty: c.temas.kitty === 1
    readonly property string _error: {
        const fila = Core.themes.find(t => t.id === "prompt");
        return estilo !== "" && fila ? fila.msg : "";
    }

    function elegir(clave) {
        if (clave !== "")
            Config.set("promptEstilo", clave);
        Config.set("temas", Object.assign({}, c.temas, { prompt: clave !== "" ? 1 : 0 }));
    }

    spacing: 1.4 * Config.em

    W.Group {
        width: parent.width
        title: "Prompt"

        W.SetRow {
            objectName: "prompt-estado"
            label: "Estilo"
            desc: !seccion.starship ? "Para usar un prompt de Smooty hace falta instalar starship."
                : seccion._error !== "" ? seccion._error
                : "Se ve en las terminales que abras desde ahora."
            descColor: seccion.starship && seccion._error !== "" ? Theme.err : Theme.dim
        }

        W.SetRow {
            full: true
            visible: seccion.starship

            Column {
                width: parent.width
                spacing: .5 * Config.em

                Repeater {
                    model: [["", "El de mi shell"]].concat(P.STYLES)

                    PromptCard {
                        required property var modelData

                        objectName: "prompt-" + (modelData[0] || "ninguno")
                        prompt: modelData[0]
                        name: modelData[1]
                        family: seccion.familia
                        chosen: seccion.estilo === modelData[0]
                        onPicked: seccion.elegir(modelData[0])
                    }
                }
            }
        }

        ThemeRow {
            app: "prompt"
            question: true
            shown: seccion.starship
        }
    }

    W.Group {
        width: parent.width
        title: "Letra de kitty"

        ThemeRow {
            app: "kitty"
            name: "Usar los colores y la letra de Smooty"
        }

        ThemeRow {
            app: "kitty"
            question: true
        }

        W.SetRow {
            objectName: "fila-letra"
            visible: seccion.kitty
            label: "Tipo de letra"
            desc: seccion.c.terLetra === "" ? "La de tu kitty.conf o, si no elegiste ninguna, " + P.FONT + "." : ""

            W.Select {
                objectName: "letra"
                options: P.fontOptions(seccion.letras, seccion.c.terLetra)
                current: seccion.c.terLetra
                overlay: seccion.win && seccion.win.overlay ? seccion.win.overlay : null
                onPicked: f => Config.set("terLetra", f)
            }
        }

        W.SetRow {
            objectName: "fila-tam"
            visible: seccion.kitty
            label: "Tamaño"
            desc: seccion.c.terTam === 0 ? "El de tu kitty.conf o, si no elegiste ninguno, " + P.SIZE + "." : ""

            W.Btn {
                objectName: "tam-auto"
                visible: seccion.c.terTam !== 0
                text: "Automático"
                onClicked: Config.set("terTam", 0)
            }

            W.Btn {
                objectName: "tam-menos"
                square: true
                text: "−"
                onClicked: Config.set("terTam", P.step(seccion.c.terTam, -1))
            }

            W.Label {
                objectName: "tam"
                width: 2 * Config.em
                horizontalAlignment: Text.AlignHCenter
                text: seccion.c.terTam === 0 ? "–" : seccion.c.terTam
                weight: 700
                tabular: true
            }

            W.Btn {
                objectName: "tam-mas"
                square: true
                text: "+"
                onClicked: Config.set("terTam", P.step(seccion.c.terTam, 1))
            }
        }

        W.SetRow {
            full: true
            visible: seccion.kitty

            Text {
                objectName: "muestra"
                width: parent.width
                text: "const suma = (a, b) => a + b; // 0O 1lI {}[]"
                color: Theme.on
                elide: Text.ElideRight
                // Un punto de kitty son 96/72 píxeles.
                font: Qt.font({ family: seccion.familia, pixelSize: Math.round(seccion.tam * 96 / 72) })
            }
        }
    }
}
