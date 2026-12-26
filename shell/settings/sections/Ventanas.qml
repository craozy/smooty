import QtQuick
import Quickshell
import "../../core"
import "../../core/core.js" as K
import "../../wallpapers"
import "../../widgets" as W
import "../../bar/islands.js" as I
import "../../panels/alttab.js" as A
import "../keys.js" as KS
import ".."

// Ajustes → Ventanas, como `VW.ventanas` del prototipo: el estilo de Alt + Tab (Vista previa,
// Íconos o Lista), «Solo este escritorio» y «Probar».
Column {
    id: seccion

    // La ventana de Ajustes (su capa `overlay`, para las listas).
    property var win

    readonly property real em: Config.em
    readonly property bool iconos: Ia.iconos
    // El fondo, quieto, detrás de las vistas previas.
    readonly property string tapiz: {
        const p = Config.leido ? Wallpapers.still(K.wallpaperPath(Config.c, Core.fondosDir, Config.home)) : "";
        return p ? "file://" + p.split("/").map(encodeURIComponent).join("/") : "";
    }
    // Las tres ventanas de las vistas previas: las primeras de verdad y, si faltan, una terminal,
    // un editor y una carpeta.
    readonly property var muestra: {
        DesktopEntries.applications.values;
        const l = AltTab.list.slice(0, 3).map(w => {
            const e = w.app ? DesktopEntries.heuristicLookup(w.app) : null;
            return I.appSymbol(e ? e.categories : null);
        });
        for (const d of ["terminal", "code", "folder"]) {
            if (l.length < 3)
                l.push(d);
        }
        return l;
    }
    // La combinación de Alt + Tab, como está en Ajustes → Atajos.
    readonly property string combinacion: {
        const r = KS.current(Core.binds, Config.c.atajos, null).find(x => x.id === "alttab");
        return I18n.keys(r ? r.keys : "Alt + Tab");
    }

    spacing: 1.4 * em

    Component {
        id: miniatura

        MiniAltTab {}
    }

    W.Group {
        objectName: "mc-altab"
        width: seccion.width
        title: I18n.t("Cambiar de ventana: Alt + Tab")

        // Los estilos, como `.pvs.atpv`.
        W.SetRow {
            objectName: "estilos"
            full: true

            Item {
                id: grilla

                readonly property real gap: .6 * seccion.em
                readonly property int cols: Math.max(1, Math.min(A.STYLES.length, Math.floor((width + gap) / (9.5 * seccion.em + gap))))
                readonly property real colWidth: (width - (cols - 1) * gap) / cols
                readonly property real rowHeight: tiles.count > 0 && tiles.itemAt(0) ? tiles.itemAt(0).implicitHeight : 0

                width: parent ? parent.width : 0
                height: Math.ceil(A.STYLES.length / cols) * (rowHeight + gap) - gap

                Repeater {
                    id: tiles
                    model: A.STYLES

                    StyleTile {
                        required property var modelData
                        required property int index

                        objectName: "tile-" + modelData[0]
                        x: (index % grilla.cols) * (grilla.colWidth + grilla.gap)
                        y: Math.floor(index / grilla.cols) * (grilla.rowHeight + grilla.gap)
                        width: grilla.colWidth
                        height: implicitHeight
                        boxH: 5.6 * seccion.em
                        module: miniatura
                        look: modelData[0]
                        name: I18n.t(modelData[1])
                        selected: Config.c.altab === modelData[0]
                        sample: seccion.muestra
                        wallpaper: seccion.tapiz
                        iconos: seccion.iconos
                        onPicked: Config.set("altab", modelData[0])
                    }
                }
            }
        }

        W.SetRow {
            label: I18n.t("Solo este escritorio")
            desc: I18n.t("Las ventanas de los otros escritorios no aparecen")

            W.Switch {
                objectName: "solo"
                checked: Config.c.atSolo === "si"
                onToggled: Config.set("atSolo", checked ? "no" : "si")
            }
        }

        W.SetRow {
            label: I18n.t("Probar")
            desc: I18n.t("También con {0} desde cualquier lado", seccion.combinacion)

            W.Btn {
                objectName: "probar"
                icon: seccion.iconos ? "tab" : ""
                text: I18n.t("Abrir")
                kind: "p"
                onClicked: AltTab.start(false, Settings.screen)
            }
        }
    }

    // `.rnote`: cómo se usa.
    Row {
        x: .3 * seccion.em
        width: seccion.width - 2 * x
        spacing: .5 * seccion.em

        Loader {
            active: seccion.iconos
            visible: active
            source: "../../bar/Icon.qml"
            onLoaded: {
                item.text = "info";
                item.color = Qt.binding(() => Theme.dim);
                item.size = Qt.binding(() => 1.1 * seccion.em);
            }
        }

        W.Label {
            objectName: "nota"
            width: parent.width - (seccion.iconos ? 1.6 * seccion.em : 0)
            text: I18n.t("Mantené Alt y tocá Tab: primero van las ventanas de este escritorio y después las de los otros, de la más reciente a la más vieja. Mayús + Tab vuelve, al soltar Alt vas a esa ventana y Esc cancela.")
            size: .86
            dim: true
            wrapMode: Text.Wrap
        }
    }
}
