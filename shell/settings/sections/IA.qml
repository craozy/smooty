import QtQuick
import Quickshell
import "../../core"
import "../../widgets" as W
import "../../panels" as P
import "../../core/ia.js" as A
import "../keys.js" as K

// Ajustes → Inteligencia artificial, como `iaView()` del prototipo: el motor y qué va a cada uno,
// el local (Ollama y Whisper), la nube (proveedor, clave y modelo), la privacidad y las
// funciones. La clave de API va directo al llavero del sistema por el núcleo: acá solo se ve si
// hay una y cómo termina.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    readonly property var ia: Config.c.ia
    readonly property var st: Core.ai
    readonly property bool iconos: Ia.iconos
    readonly property var prov: A.PROV[ia.proveedor] || A.PROV.anthropic
    // La clave del proveedor elegido: lo último que dijo el núcleo de ella o, si no dijo nada en
    // esta sesión, lo que dice el estado de la nube.
    readonly property var clave: {
        const k = Core.aiKeys[ia.proveedor];
        if (k)
            return k;
        // Una nube con error no cuenta: puede ser la clave.
        const hay = st.provider === ia.proveedor && st.cloud === "ok";
        return { saved: hay, last4: "", error: "" };
    }
    // Las combinaciones de Atajos, para las funciones que nombran la suya.
    readonly property var atajos: K.current(Core.binds, Config.c.atajos)
    readonly property var modelo: A.LM.find(m => m[0] === ia.modeloLocal) || null
    // Se ven los comandos para instalar Ollama.
    property bool instalar: false

    function setIa(cambios) {
        Config.set("ia", Object.assign({}, ia, cambios));
    }

    function setFuncion(k, v) {
        const f = Object.assign({}, ia.funciones);
        f[k] = v;
        setIa({ funciones: f });
    }

    // Lo que dice la última prueba del motor `e`, o `nada` si no se probó.
    function prueba(e, nada) {
        const t = Core.aiTests[e];
        if (!t)
            return nada;
        if (t.busy)
            return I18n.t("Probando…");
        return t.ok ? I18n.t("Respondió en {0} ms", t.ms) : I18n.msg(t.error);
    }

    function guardarClave() {
        const k = campoClave.text.trim();
        // El campo se vacía siempre: la clave no queda a la vista ni en memoria del campo.
        campoClave.text = "";
        if (k !== "")
            Core.aiKey(ia.proveedor, k);
    }

    spacing: 1.4 * Config.em
    Component.onCompleted: Core.aiStatus()

    // ---------- motor ----------

    W.Group {
        objectName: "mc-iamotor"
        width: parent.width
        title: I18n.t("Motor")

        W.SetRow {
            label: I18n.t("Quién responde")
            desc: A.motorDesc(seccion.ia.motor, seccion.prov[0], I18n.t)

            W.Seg {
                objectName: "motor"
                options: I18n.opts(A.MOTORES)
                current: seccion.ia.motor
                onPicked: v => seccion.setIa({ motor: v })
            }
        }

        W.SetRow {
            label: I18n.t("Así queda repartido")

            Column {
                objectName: "reparto"
                width: 22 * Config.em
                spacing: .35 * Config.em

                Repeater {
                    model: A.ROUTE

                    Item {
                        id: ruta

                        required property var modelData

                        objectName: "ruta"
                        readonly property string engine: A.engine(modelData[2], seccion.ia, seccion.st)
                        width: parent.width
                        height: Math.max(chip.height, nombre.implicitHeight)

                        W.Label {
                            id: nombre
                            width: chip.x - .6 * Config.em
                            anchors.verticalCenter: parent.verticalCenter
                            text: I18n.t(ruta.modelData[1])
                            size: .9
                            wrapMode: Text.Wrap
                        }

                        P.EngineChip {
                            id: chip
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            engine: ruta.engine
                        }
                    }
                }
            }
        }
    }

    // ---------- local ----------

    W.Group {
        objectName: "mc-ialocal"
        width: parent.width
        title: I18n.t("Local")

        W.SetRow {
            objectName: "ollama"
            label: "Ollama"
            icon: seccion.iconos ? (seccion.st.ollama === "ok" ? "check_circle" : "error") : ""
            desc: seccion.st.ollama === "ok" ? I18n.t("Conectado. Corre en tu equipo, sin internet")
                : seccion.st.ollama === "sin_ollama" ? I18n.t("No está instalado")
                : seccion.st.ollama === "apagado" ? I18n.t("Está instalado pero no está corriendo")
                : I18n.t("Buscando Ollama…")

            W.Btn {
                objectName: "instalar"
                visible: seccion.st.ollama === "sin_ollama" || seccion.st.ollama === "apagado"
                kind: "p"
                icon: seccion.iconos ? "download" : ""
                text: seccion.st.ollama === "apagado" ? I18n.t("Prender") : I18n.t("Instalar")
                onClicked: seccion.instalar = !seccion.instalar
            }
        }

        W.SetRow {
            objectName: "comandos"
            visible: seccion.instalar && seccion.st.ollama !== "ok"
            label: I18n.t("Abrí una terminal y pegá esto")
            desc: copiado.running ? I18n.t("Copiado") : ""

            Column {
                width: 22 * Config.em
                spacing: .5 * Config.em

                Rectangle {
                    width: parent.width
                    height: cmds.implicitHeight + Config.em
                    radius: .6 * Config.em
                    color: Theme.of(seccion).s3

                    Text {
                        id: cmds
                        objectName: "texto-comandos"
                        x: .6 * Config.em
                        width: parent.width - 1.2 * Config.em
                        anchors.verticalCenter: parent.verticalCenter
                        text: A.ollamaCommands(seccion.ia.modeloLocal, seccion.st.ollama)
                        color: Theme.of(seccion).on
                        font.family: "monospace"
                        font.pixelSize: Math.round(.86 * Config.em)
                        wrapMode: Text.WrapAnywhere
                    }
                }

                Row {
                    spacing: .4 * Config.em

                    W.Btn {
                        objectName: "copiar"
                        icon: seccion.iconos ? "content_copy" : ""
                        text: I18n.t("Copiar")
                        onClicked: {
                            Quickshell.execDetached(["wl-copy", "--", cmds.text]);
                            copiado.restart();
                        }

                        Timer {
                            id: copiado
                            interval: 1500
                        }
                    }

                    W.Btn {
                        objectName: "ya-instalado"
                        kind: "t"
                        icon: seccion.iconos ? "refresh" : ""
                        text: I18n.t("Ya lo instalé")
                        onClicked: Core.aiStatus()
                    }
                }
            }
        }

        W.SetRow {
            label: I18n.t("Modelo")
            desc: seccion.modelo ? I18n.t("Ocupa {0} y usa unos {1} de memoria de video, o de RAM si no hay placa", seccion.modelo[2], seccion.modelo[3])
                : I18n.t("Uno que ya bajaste con Ollama")

            W.Select {
                objectName: "modelo-local"
                options: A.LM.map(m => [m[0], m[0]]).concat(seccion.st.models.filter(m => !A.LM.some(x => x[0] === m)).map(m => [m, m]))
                current: seccion.ia.modeloLocal
                overlay: seccion.win && seccion.win.overlay ? seccion.win.overlay : null
                onPicked: v => seccion.setIa({ modeloLocal: v })
            }
        }

        W.SetRow {
            label: I18n.t("Probar")
            desc: seccion.prueba("local", I18n.t("Le hace una pregunta corta y mide cuánto tarda"))

            W.Btn {
                objectName: "probar-local"
                enabled: seccion.st.ollama === "ok"
                opacity: enabled ? 1 : .45
                icon: seccion.iconos ? "play_arrow" : ""
                text: I18n.t("Probar")
                onClicked: Core.aiTest("local")
            }
        }

        W.SetRow {
            label: I18n.t("Whisper (dictado)")
            desc: I18n.t("Pasa tu voz a texto. Siempre local: el audio no sale del equipo")
            icon: seccion.iconos ? "mic" : ""

            W.Seg {
                objectName: "whisper"
                options: I18n.opts(A.WHISPER)
                current: seccion.ia.whisper
                onPicked: v => seccion.setIa({ whisper: v })
            }
        }
    }

    // ---------- nube ----------

    W.Group {
        objectName: "mc-ianube"
        width: parent.width
        title: I18n.t("Nube")

        W.SetRow {
            label: I18n.t("Proveedor")

            W.Select {
                objectName: "proveedor"
                options: A.PROVIDERS.map(p => [p, A.PROV[p][0]])
                current: seccion.ia.proveedor
                overlay: seccion.win && seccion.win.overlay ? seccion.win.overlay : null
                onPicked: p => seccion.setIa({ proveedor: p, modeloNube: "" })
            }
        }

        W.SetRow {
            objectName: "fila-clave"
            label: I18n.t("Clave de API")
            // Si hay clave lo dice `ai_key` (no el estado de la nube); un error del llavero va aparte.
            desc: (seccion.clave.saved ? (seccion.clave.last4 ? I18n.t("Guardada en el llavero · •••• {0}", seccion.clave.last4) : I18n.t("Guardada en el llavero"))
                : I18n.t("Sin guardar. Se guarda en el llavero del sistema, nunca en texto plano."))
                + (seccion.clave.error ? "\n" + I18n.msg(seccion.clave.error) : "")
            descColor: seccion.clave.error && !seccion.clave.saved ? Theme.of(seccion).err : Theme.of(seccion).dim

            W.TextBox {
                id: campoClave
                objectName: "clave"
                width: 14 * Config.em
                password: true
                placeholder: seccion.clave.saved ? I18n.t("•••••••••••• guardada") : seccion.prov[1]
                // Solo Enter guarda; dejar el campo, no.
                onEntered: seccion.guardarClave()
            }

            W.Btn {
                objectName: "guardar-clave"
                kind: "p"
                text: I18n.t("Guardar")
                onClicked: seccion.guardarClave()
            }

            W.Btn {
                objectName: "borrar-clave"
                visible: seccion.clave.saved
                text: I18n.t("Borrar")
                onClicked: Core.aiKey(seccion.ia.proveedor, "")
            }
        }

        W.SetRow {
            label: I18n.t("Modelo")

            W.Select {
                objectName: "modelo-nube"
                options: seccion.prov[2].map(m => [m[0], I18n.t(m[1])])
                current: A.cloudModel(seccion.ia)
                overlay: seccion.win && seccion.win.overlay ? seccion.win.overlay : null
                onPicked: v => seccion.setIa({ modeloNube: A.storedModel(seccion.ia.proveedor, v) })
            }
        }

        W.SetRow {
            label: I18n.t("Probar")
            desc: seccion.prueba("nube", I18n.t("Manda «Hola» y mide la respuesta"))

            W.Btn {
                objectName: "probar-nube"
                icon: seccion.iconos ? "play_arrow" : ""
                text: I18n.t("Probar")
                onClicked: Core.aiTest("nube")
            }
        }
    }

    // ---------- privacidad ----------

    W.Group {
        objectName: "mc-iapriv"
        width: parent.width
        title: I18n.t("Nunca mandar a la nube")

        Repeater {
            model: A.PRIV

            W.SetRow {
                id: priv

                required property var modelData

                label: I18n.t(modelData[1])
                desc: I18n.t(modelData[2])
                icon: seccion.iconos ? modelData[3] : ""

                W.Switch {
                    objectName: priv.modelData[0]
                    checked: seccion.ia[priv.modelData[0]] === 1
                    onToggled: seccion.setIa({ [priv.modelData[0]]: checked ? 0 : 1 })
                }
            }
        }

        Column {
            width: parent.width
            spacing: .4 * Config.em
            topPadding: .4 * Config.em
            leftPadding: .3 * Config.em

            W.Label {
                width: parent.width - .3 * Config.em
                text: I18n.t("Local ve todo lo que le pidas, pero nada sale de tu equipo.")
                size: .86
                dim: true
                wrapMode: Text.Wrap
            }

            W.Label {
                width: parent.width - .3 * Config.em
                text: I18n.t("Nube recibe solo el texto de tu pedido y lo que adjuntes a propósito; nunca lo marcado arriba.")
                size: .86
                dim: true
                wrapMode: Text.Wrap
            }

            Row {
                spacing: .45 * Config.em

                W.Label {
                    anchors.verticalCenter: parent.verticalCenter
                    text: I18n.t("Cada respuesta lleva la etiqueta del motor que la dio:")
                    size: .86
                    dim: true
                }

                P.EngineChip {
                    engine: "local"
                }

                P.EngineChip {
                    engine: "nube"
                }
            }
        }
    }

    // ---------- funciones ----------

    W.Group {
        objectName: "mc-iafun"
        width: parent.width
        title: I18n.t("Funciones")

        Repeater {
            model: A.FUNCS

            W.SetRow {
                id: fun

                required property var modelData

                // `?` está en el prompt de Smooty: sin él, la ayuda en la terminal no aparece.
                readonly property bool sinPrompt: modelData[0] === "terminal" && Config.c.temas.prompt !== 1

                label: I18n.t(modelData[1])
                desc: A.funcDesc(modelData, seccion.atajos, I18n.t, I18n.keys)
                icon: seccion.iconos ? modelData[3] : ""

                W.Label {
                    objectName: "falta-prompt"
                    visible: fun.sinPrompt
                    text: I18n.t("Necesita un prompt de Smooty")
                    color: Theme.err
                    size: .86
                    weight: 650
                }

                W.Btn {
                    objectName: "ir-terminal"
                    visible: fun.sinPrompt
                    kind: "t"
                    text: I18n.t("Terminal")
                    onClicked: Settings.open("terminal", Settings.screen)
                }

                W.Switch {
                    objectName: "f-" + fun.modelData[0]
                    checked: seccion.ia.funciones[fun.modelData[0]] === 1
                    onToggled: seccion.setFuncion(fun.modelData[0], checked ? 0 : 1)
                }
            }
        }
    }
}
