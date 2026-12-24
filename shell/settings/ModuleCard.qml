import QtQuick
import "../core"
import "../widgets" as W
import "../bar/bar.js" as B
import "editor.js" as E
import "settings.js" as S

// La tarjeta de un módulo en Ajustes → Módulos, como `#mc-<módulo>` del prototipo: un tile por
// estilo y, debajo, sus opciones (`S.OPTS`) y "No está en la barra" si no está.
W.Group {
    id: card

    // El módulo (clave de `MO`), la clave de la config de su estilo y los estilos [[valor, nombre]].
    property string key: ""
    property string cfg: ""
    property var styles: []
    // El componente de la barra para las vistas previas, sus datos de muestra y el fondo.
    property Component module: null
    property var sample: ({})
    property string wallpaper: ""
    // Si Icon.qml carga (Qt ≥ 6.7).
    property bool iconos: false

    readonly property var c: Config.c
    readonly property real em: Config.em
    // El estilo elegido; uno desconocido (o sin elegir), el de fábrica.
    readonly property string current: B.styleOf(styles.map(s => s[0]), c[cfg])
    readonly property bool inBar: E.zoneOf(c.mods, key) !== ""

    // Como `goCard`: la tarjeta a la que se llega se achica un poco y vuelve con el resorte.
    function pop() {
        realce.jump(.97);
        realce.target = 1;
    }

    // "Sumar": a la derecha de la barra, y se baja hasta la tarjeta.
    function add() {
        Config.set("mods", E.move(c.mods, key, "der"));
        Settings.jump = objectName;
    }

    function _pick(v) {
        if (c[cfg] !== v)
            Config.set(cfg, v);
    }

    objectName: "mc-" + key
    scale: realce.value
    Component.onCompleted: {
        if (Settings.jump === objectName)
            pop();
    }

    Connections {
        target: Settings

        function onJumpChanged() {
            if (Settings.jump === card.objectName)
                card.pop();
        }
    }

    Spring {
        id: realce
        target: 1
    }

    // Los tiles, como `.pvs`: columnas de 9,5 em o más que reparten el ancho.
    W.SetRow {
        objectName: "estilos"
        full: true

        Item {
            id: grilla

            readonly property real gap: .6 * card.em
            readonly property int cols: Math.max(1, Math.min(card.styles.length, Math.floor((width + gap) / (9.5 * card.em + gap))))
            readonly property real colWidth: (width - (cols - 1) * gap) / cols
            readonly property real rowHeight: tiles.count > 0 && tiles.itemAt(0) ? tiles.itemAt(0).implicitHeight : 0

            width: parent ? parent.width : 0
            height: Math.ceil(card.styles.length / cols) * (rowHeight + gap) - gap

            Repeater {
                id: tiles
                model: card.styles

                StyleTile {
                    required property var modelData
                    required property int index

                    objectName: "tile-" + modelData[0]
                    x: (index % grilla.cols) * (grilla.colWidth + grilla.gap)
                    y: Math.floor(index / grilla.cols) * (grilla.rowHeight + grilla.gap)
                    width: grilla.colWidth
                    height: implicitHeight
                    module: card.module
                    look: modelData[0]
                    name: I18n.t(modelData[1])
                    selected: card.current === modelData[0]
                    sample: card.sample
                    wallpaper: card.wallpaper
                    iconos: card.iconos
                    onPicked: card._pick(modelData[0])
                }
            }
        }
    }

    W.SetRow {
        objectName: "fila-sumar"
        visible: !card.inBar
        icon: card.iconos ? "visibility_off" : ""
        label: I18n.t("No está en la barra")
        desc: I18n.t("Se suma a la derecha; después lo movés en Barra")

        W.Btn {
            objectName: "sumar"
            kind: "p"
            text: I18n.t("Sumar")
            onClicked: card.add()
        }
    }

    Repeater {
        model: S.OPTS[card.key] || []

        W.SetRow {
            id: fila

            required property var modelData
            readonly property bool seg: modelData.options !== undefined

            objectName: "fila-" + modelData.key
            visible: S.optShown(modelData.key, card.current)
            label: I18n.t(modelData.label)
            desc: I18n.t(S.optDesc(modelData, card.current))

            W.Switch {
                objectName: fila.seg ? "" : "control"
                visible: !fila.seg
                checked: B.styleOf(["si", "no"], card.c[fila.modelData.key]) === "si"
                onToggled: Config.set(fila.modelData.key, checked ? "no" : "si")
            }

            W.Seg {
                objectName: fila.seg ? "control" : ""
                visible: fila.seg
                options: fila.seg ? I18n.opts(fila.modelData.options) : []
                current: card.c[fila.modelData.key]
                onPicked: v => Config.set(fila.modelData.key, v)
            }
        }
    }
}
