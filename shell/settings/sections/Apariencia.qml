import QtQuick
import Quickshell
import "../../core"
import "../../core/config.js" as C
import "../../core/dirs.js" as D
import "../../core/gen.js" as G
import "../../widgets" as W
import "../keys.js" as K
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
    // La combinación del selector de fondos, o vacía.
    readonly property string atajo: {
        const r = K.current(Core.binds, c.atajos, I18n.t).find(x => x.id === "fondo");
        return r ? K.shown(r) : "";
    }
    property bool _mirando: false
    // La pestaña del fondo: `mis` (Mis fondos) o `web`.
    property string pestana: "mis"
    // Cuántos de los bajados en esta sesión ya se vieron en Mis fondos: los demás se cuentan en
    // la pestaña mientras se mira la Web.
    property int _vistos: 0
    readonly property int nuevos: pestana === "web" ? Math.max(0, Core.webNew.length - _vistos) : 0

    spacing: 1.4 * Config.em

    onCarpetaChanged: if (_mirando) Core.wallpaperDir(carpeta)
    onPestanaChanged: {
        if (pestana === "mis")
            _vistos = Core.webNew.length;
    }

    // "Fondos de la web" en la búsqueda de Ajustes lleva a la pestaña Web.
    function _salto() {
        if (Settings.jump === "mc-web")
            pestana = "web";
    }

    Component.onCompleted: {
        Core.watch("wallpapers");
        Core.wallpaperDir(carpeta);
        _mirando = true;
        _vistos = Core.webNew.length;
        _salto();
    }
    Component.onDestruction: Core.unwatch("wallpapers")

    Connections {
        target: Settings

        function onJumpChanged() {
            seccion._salto();
        }
    }

    Connections {
        target: Core

        function onWebNewChanged() {
            if (seccion.pestana === "mis")
                seccion._vistos = Core.webNew.length;
        }
    }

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
        title: I18n.t("Fondo")

        W.SetRow {
            objectName: "selector"
            label: I18n.t("Selector de fondos")
            desc: I18n.keys(seccion.atajo)

            W.Btn {
                kind: "t"
                icon: seccion.iconos ? "wallpaper" : ""
                text: I18n.t("Abrir")
                onClicked: Panels.toggle("fondos", Settings.screen)
            }
        }

        W.SetRow {
            objectName: "mc-web"
            full: true

            Pestanas {
                width: parent.width
                iconos: seccion.iconos
                options: [["mis", I18n.t("Mis fondos"), "photo_library", seccion.nuevos], ["web", I18n.t("Web"), "travel_explore", 0]]
                current: seccion.pestana
                onPicked: v => seccion.pestana = v
            }
        }

        W.SetRow {
            full: true
            visible: seccion.pestana === "mis"

            Thumbs {
                objectName: "miniaturas"
                width: parent.width
                iconos: seccion.iconos
            }
        }

        WebWalls {
            objectName: "web"
            width: parent.width
            visible: seccion.pestana === "web"
            iconos: seccion.iconos
        }

        W.SetRow {
            objectName: "carpeta"
            visible: seccion.pestana === "mis"
            label: I18n.t("Carpeta de fondos")
            desc: D.relHome(Core.wallpapers.dir, Config.home)
                + (seccion.sinSelector ? "\n" + I18n.t("Para cambiarla hace falta zenity o kdialog") : "")

            W.Btn {
                text: I18n.t("Abrir")
                onClicked: {
                    if (Core.wallpapers.dir !== "")
                        Quickshell.execDetached(["xdg-open", Core.wallpapers.dir]);
                }
            }

            W.Btn {
                text: I18n.t("Cambiar")
                enabled: !seccion.sinSelector
                opacity: enabled ? 1 : .45
                onClicked: chooser.pick("carpeta", Core.wallpapers.dir)
            }
        }

        W.SetRow {
            objectName: "otros"
            visible: seccion.pestana === "mis" && seccion.otros.length > 0
            icon: seccion.iconos ? "warning" : ""
            label: I18n.t("Hay otro programa de fondo corriendo: {0}", seccion.otros.join(", "))
            desc: I18n.t("Smooty pinta su propio fondo. Sacalo del arranque en tu archivo personal.")
        }
    }

    // Si no se pudieron calcular los colores (también los avisos de matugen).
    Fallo {
        fuente: "palette"
    }

    W.Group {
        width: parent.width
        title: I18n.t("Color")

        W.SetRow {
            label: I18n.t("Origen")

            W.Seg {
                options: [["wallpaper", I18n.t("Del fondo")], ["tema", I18n.t("Tema fijo")]]
                current: seccion.c.fuente
                onPicked: v => Config.set("fuente", v)
            }
        }

        W.SetRow {
            objectName: "motor"
            visible: seccion.delFondo
            label: I18n.t("Motor")
            desc: seccion.matugen ? "" : I18n.t("Hace falta instalar matugen")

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
            label: I18n.t("Color principal")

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
            label: I18n.t("Tema")

            W.Seg {
                options: Object.keys(C.TH).map(k => [k, I18n.t(C.TH[k][0])])
                current: seccion.c.tema
                onPicked: v => Config.set("tema", v)
            }
        }

        W.SetRow {
            label: I18n.t("Intensidad")

            W.Seg {
                options: [["sobrio", I18n.t("Sobria")], ["vibrante", I18n.t("Vibrante")], ["intenso", I18n.t("Intensa")]]
                current: seccion.c.estilo
                onPicked: v => Config.set("estilo", v)
            }
        }

        W.SetRow {
            label: I18n.t("Modo")

            W.Seg {
                options: [["oscuro", I18n.t("Oscuro")], ["claro", I18n.t("Claro")]]
                current: seccion.c.modo
                onPicked: v => Config.set("modo", v)
            }
        }
    }

    W.Group {
        width: parent.width
        title: I18n.t("Superficies")

        W.SetRow {
            full: true

            W.RangeOpt {
                label: I18n.t("Redondez")
                key: "redondez"
                max: 150
                unit: " %"
            }
        }

        W.SetRow {
            full: true

            W.RangeOpt {
                label: I18n.t("Opacidad")
                key: "opacidad"
                min: 35
                unit: " %"
            }
        }

        W.SetRow {
            objectName: "desenfoque"
            label: I18n.t("Desenfoque")
            desc: seccion.desenfoca ? "" : Core.compositor === "sway" ? I18n.t("Sway no desenfoca.") : I18n.t("Niri todavía no desenfoca las capas.")

            W.Seg {
                objectName: "seg-desenfoque"
                options: [["si", I18n.t("Sí")], ["no", I18n.t("No")]]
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
        title: I18n.t("Texto")

        W.SetRow {
            label: I18n.t("Letra")

            W.Seg {
                options: [["Google Sans Flex", "Google Sans"], ["Nunito", "Nunito"], ["Rubik", "Rubik"]]
                current: seccion.c.letra
                onPicked: v => Config.set("letra", v)
            }
        }

        W.SetRow {
            full: true

            W.RangeOpt {
                label: I18n.t("Tamaño general de la shell")
                key: "escala"
                min: 80
                max: 130
                unit: " %"
            }
        }
    }
}
