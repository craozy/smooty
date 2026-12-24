import QtQuick
import "../core"
import "../core/groups.js" as G
import "bar.js" as B

// Las islas compartidas, como `#isl` del prototipo: un fondo por grupo de módulos vecinos,
// debajo de las islas (que no tienen fondo propio), del tamaño de sus módulos a la vista. Sus
// bordes siguen a los módulos con el resorte; uno nuevo crece desde su primer módulo. Solo
// con la barra en Islas.
Item {
    id: shared

    readonly property var th: Theme.of(shared)

    // Lo asigna Bar: el `fit()` de la barra, {hidden, x, w, order}.
    property var lay: ({ hidden: [], x: {}, w: {}, order: [] })

    // Los grupos que se ven: solo con la barra en Islas.
    readonly property var grupos: Config.c.barra === "islas" ? Config.c.grupos : []
    // Sale solo de `lay`: los grupos llegan con `fit()`, junto con los lugares.
    readonly property var info: B.shared(lay)

    // El grupo de un módulo, para `fit()`; -1 si no tiene.
    function g(key) {
        return G.groupOf(grupos, key);
    }

    // Comparte isla: no lleva fondo propio.
    function grouped(key) {
        return info.grouped.indexOf(key) >= 0;
    }

    // Dónde está en su isla compartida: 'solo', 'first', 'middle' o 'last'.
    function edge(key) {
        return info.edge[key] || "solo";
    }

    // Cada fondo sigue al tramo nuevo con el que comparte más módulos, como `isl()`; los que no
    // siguen a ninguno se van y los tramos sin fondo estrenan uno.
    function _sync() {
        const viejos = [], usado = [], nuevos = [];
        for (let i = 0; i < islas.count; i++) {
            viejos.push(JSON.parse(islas.get(i).keys));
            usado.push(false);
        }
        for (const r of info.runs) {
            let mejor = -1, n = 0;
            viejos.forEach((v, j) => {
                const c = usado[j] ? 0 : r.keys.filter(k => v.indexOf(k) >= 0).length;
                if (c > n) {
                    n = c;
                    mejor = j;
                }
            });
            if (mejor < 0) {
                nuevos.push(r);
                continue;
            }
            usado[mejor] = true;
            islas.set(mejor, { keys: JSON.stringify(r.keys), izq: r.x, der: r.x + r.w });
        }
        for (let j = viejos.length - 1; j >= 0; j--) {
            if (!usado[j])
                islas.remove(j);
        }
        for (const r of nuevos) {
            islas.append({ keys: JSON.stringify(r.keys), izq: r.x, der: r.x + r.w0 });
            islas.setProperty(islas.count - 1, "der", r.x + r.w);
        }
    }

    onInfoChanged: _sync()
    Component.onCompleted: _sync()

    ListModel {
        id: islas
    }

    Repeater {
        model: islas

        Rectangle {
            id: fondo

            required property real izq
            required property real der

            objectName: "compartida"
            x: borde.value
            width: Math.max(0, fin.value - borde.value)
            height: shared.height
            radius: height / 2 * Math.min(1, Config.c.redondez / 100)
            color: shared.th.glass

            Spring {
                id: borde
                target: fondo.izq
            }

            Spring {
                id: fin
                target: fondo.der
            }
        }
    }
}
