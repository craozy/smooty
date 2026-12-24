import QtQuick
import Quickshell
import "../../core"
import "../../core/config.js" as C
import "../../core/dirs.js" as D
import "../../core/gen.js" as G
import "../../widgets" as W
import ".."

// Ajustes → Apariencia: el fondo, los colores, las superficies y la letra.
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    readonly property var c: Config.c
    readonly property bool iconos: !!win && win.iconos === true
    readonly property bool delFondo: c.fuente === "wallpaper"
    readonly property bool matugen: !!Core.caps && Core.caps.matugen === true
    readonly property bool desenfoca: G.blurSupported(Core.compositor)
    readonly property var otros: (Core.caps && Core.caps.others) || []
    // Sin zenity ni kdialog no hay con qué elegir otra carpeta.
    readonly property bool sinSelector: !!Core.caps && !Core.caps.chooser
    readonly property string carpeta: c.carpeta
    property bool _mirando: false

    spacing: 1.4 * Config.em

    onCarpetaChanged: if (_mirando) Core.wallpaperDir(carpeta)

    Component.onCompleted: {
        Core.watch("wallpapers");
        Core.wallpaperDir(carpeta);
        _mirando = true;
    }
    Component.onDestruction: Core.unwatch("wallpapers")

    Chooser {
        id: chooser
        onChosen: path => Config.set("carpeta", path)
    }

    // Si no se pudo leer o crear la carpeta de fondos.
    Fallo {
        fuente: "wallpapers"
    }

    W.Group {
        objectName: "fondo"
        width: parent.width
        title: "Fondo"

        W.SetRow {
            full: true

            Thumbs {
                objectName: "miniaturas"
                width: parent.width
                iconos: seccion.iconos
            }
        }

        W.SetRow {
            objectName: "carpeta"
            label: "Carpeta de fondos"
            desc: D.relHome(Core.wallpapers.dir, Config.home)
                + (seccion.sinSelector ? "\nPara cambiarla hace falta zenity o kdialog" : "")

            W.Btn {
                text: "Abrir"
                onClicked: {
                    if (Core.wallpapers.dir !== "")
                        Quickshell.execDetached(["xdg-open", Core.wallpapers.dir]);
                }
            }

            W.Btn {
                text: "Cambiar"
                enabled: !seccion.sinSelector
                opacity: enabled ? 1 : .45
                onClicked: chooser.pick("carpeta", Core.wallpapers.dir)
            }
        }

        W.SetRow {
            objectName: "otros"
            visible: seccion.otros.length > 0
            icon: seccion.iconos ? "warning" : ""
            label: "Hay otro programa de fondo corriendo: " + seccion.otros.join(", ")
            desc: "Smooty pinta su propio fondo. Sacalo del arranque en tu archivo personal."
        }
    }

    // Si no se pudieron calcular los colores (también los avisos de matugen).
    Fallo {
        fuente: "palette"
    }

    W.Group {
        width: parent.width
        title: "Color"

        W.SetRow {
            label: "Origen"

            W.Seg {
                options: [["wallpaper", "Del fondo"], ["tema", "Tema fijo"]]
                current: seccion.c.fuente
                onPicked: v => Config.set("fuente", v)
            }
        }

        W.SetRow {
            objectName: "motor"
            visible: seccion.delFondo
            label: "Motor"
            desc: seccion.matugen ? "" : "Hace falta instalar matugen"

            W.Seg {
                objectName: "seg-motor"
                options: [["smooty", "Smooty"], ["matugen", "Matugen"]]
                current: seccion.c.motor
                // Sin matugen no hay qué elegir, salvo para volver a Smooty.
                enabled: seccion.matugen || seccion.c.motor === "matugen"
                opacity: enabled ? 1 : .45
                // Se atenúa entero: si no, se ven las piezas encimadas de cada botón.
                layer.enabled: !enabled
                onPicked: v => {
                    if (v !== "matugen" || seccion.matugen)
                        Config.set("motor", v);
                }
            }
        }

        W.SetRow {
            objectName: "color-principal"
            // Con matugen el color lo elige él.
            visible: seccion.delFondo && seccion.c.motor === "smooty"
            label: "Color principal"

            Swatches {
                objectName: "muestras"
                seeds: Core.seeds
                current: seccion.c.semilla < Core.seeds.length ? seccion.c.semilla : 0
                onPicked: i => Config.set("semilla", i)
            }
        }

        W.SetRow {
            objectName: "temas"
            visible: !seccion.delFondo
            label: "Tema"

            W.Seg {
                options: Object.keys(C.TH).map(k => [k, C.TH[k][0]])
                current: seccion.c.tema
                onPicked: v => Config.set("tema", v)
            }
        }

        W.SetRow {
            label: "Intensidad"

            W.Seg {
                options: [["sobrio", "Sobria"], ["vibrante", "Vibrante"], ["intenso", "Intensa"]]
                current: seccion.c.estilo
                onPicked: v => Config.set("estilo", v)
            }
        }

        W.SetRow {
            label: "Modo"

            W.Seg {
                options: [["oscuro", "Oscuro"], ["claro", "Claro"]]
                current: seccion.c.modo
                onPicked: v => Config.set("modo", v)
            }
        }
    }

    W.Group {
        width: parent.width
        title: "Superficies"

        W.SetRow {
            full: true

            W.RangeOpt {
                label: "Redondez"
                key: "redondez"
                max: 150
                unit: " %"
            }
        }

        W.SetRow {
            full: true

            W.RangeOpt {
                label: "Opacidad"
                key: "opacidad"
                min: 35
                unit: " %"
            }
        }

        W.SetRow {
            objectName: "desenfoque"
            label: "Desenfoque"
            desc: seccion.desenfoca ? "" : Core.compositor === "sway" ? "Sway no desenfoca." : "Niri todavía no desenfoca las capas."

            W.Seg {
                objectName: "seg-desenfoque"
                options: [["si", "Sí"], ["no", "No"]]
                current: seccion.c.blur
                enabled: seccion.desenfoca
                opacity: enabled ? 1 : .45
                                layer.enabled: !enabled
                onPicked: v => Config.set("blur", v)
            }
        }
    }

    W.Group {
        width: parent.width
        title: "Texto"

        W.SetRow {
            label: "Letra"

            W.Seg {
                options: [["Google Sans Flex", "Google Sans"], ["Nunito", "Nunito"], ["Rubik", "Rubik"]]
                current: seccion.c.letra
                onPicked: v => Config.set("letra", v)
            }
        }

        W.SetRow {
            full: true

            W.RangeOpt {
                label: "Tamaño general de la shell"
                key: "escala"
                min: 80
                max: 130
                unit: " %"
            }
        }
    }
}
