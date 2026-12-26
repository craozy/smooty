import QtQuick
import "../core"

// Una línea de texto con teclas, como los pies del prototipo (`<kbd>Tab</kbd> siguiente · …`):
// centrada y partida en renglones si no entra. `tokens` = [['k', tecla] o ['t', texto]], en
// castellano: acá se traducen.
Item {
    id: linea

    property var tokens: []
    property real size: .86

    readonly property real em: Config.em

    implicitHeight: _alto

    property real _alto: 0

    // Cada pieza a su lugar: de izquierda a derecha y, si no entra, al renglón siguiente; cada
    // renglón, centrado.
    function acomodar() {
        const gap = .3 * em, items = [];
        for (let i = 0; i < piezas.count; i++) {
            const it = piezas.itemAt(i);
            if (it)
                items.push(it);
        }
        const rows = [[]];
        let used = 0;
        for (const it of items) {
            const w = it.implicitWidth;
            if (rows[rows.length - 1].length > 0 && used + gap + w > width) {
                rows.push([]);
                used = 0;
            }
            used += (rows[rows.length - 1].length > 0 ? gap : 0) + w;
            rows[rows.length - 1].push(it);
        }
        let y = 0;
        for (const row of rows) {
            const total = row.reduce((a, it) => a + it.implicitWidth, 0) + gap * Math.max(0, row.length - 1);
            const h = row.reduce((a, it) => Math.max(a, it.implicitHeight), 0);
            let x = Math.max(0, (width - total) / 2);
            for (const it of row) {
                it.x = x;
                it.y = y + (h - it.implicitHeight) / 2;
                x += it.implicitWidth + gap;
            }
            y += h + .25 * em;
        }
        _alto = Math.max(0, y - .25 * em);
    }

    onWidthChanged: Qt.callLater(acomodar)
    onTokensChanged: Qt.callLater(acomodar)

    Repeater {
        id: piezas
        model: linea.tokens

        Loader {
            id: pieza

            required property var modelData

            width: implicitWidth
            height: implicitHeight
            sourceComponent: pieza.modelData[0] === "k" ? tecla : texto
            onImplicitWidthChanged: Qt.callLater(linea.acomodar)

            Component {
                id: tecla

                Kbd {
                    text: I18n.keys(pieza.modelData[1])
                    size: .72
                }
            }

            Component {
                id: texto

                Label {
                    text: I18n.t(pieza.modelData[1])
                    size: linea.size
                    dim: true
                }
            }
        }
    }
}
