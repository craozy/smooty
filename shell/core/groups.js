.pragma library

// Módulos agrupados: `grupos` es una lista de listas de claves de módulos vecinos de una misma
// zona que comparten isla, como `C.grupos` del prototipo. `mods` es {izq, cen, der}.

var ZONES = ['izq', 'cen', 'der'];

function zone(mods, z) {
    const a = mods !== null && typeof mods === 'object' ? mods[z] : null;
    return Array.isArray(a) ? a : [];
}

// Rehace los grupos desde el orden de las zonas, como `gnorm()` del prototipo: quedan solo los
// tramos de vecinos de una misma zona, de al menos dos. Un módulo nombrado en dos grupos queda
// en el primero; lo que no está en las zonas se descarta. Siempre devuelve una lista nueva.
function normalize(grupos, mods) {
    const de = new Map();
    (Array.isArray(grupos) ? grupos : []).forEach((g, i) => {
        if (!Array.isArray(g))
            return;
        for (const k of g) {
            if (typeof k === 'string' && !de.has(k))
                de.set(k, i);
        }
    });
    const out = [];
    for (const z of ZONES) {
        let tramo = [], actual = -1;
        for (const k of zone(mods, z)) {
            const g = de.has(k) ? de.get(k) : -1;
            if (g >= 0 && g === actual) {
                tramo.push(k);
                continue;
            }
            if (tramo.length > 1)
                out.push(tramo);
            tramo = [k];
            actual = g;
        }
        if (tramo.length > 1)
            out.push(tramo);
    }
    return out;
}

// En qué grupo está `key`; -1 si en ninguno.
function groupOf(grupos, key) {
    return (Array.isArray(grupos) ? grupos : []).findIndex(g => Array.isArray(g) && g.indexOf(key) >= 0);
}

// Son vecinos en una misma zona.
function neighbours(mods, a, b) {
    return ZONES.some(z => {
        const l = zone(mods, z), i = l.indexOf(a), j = l.indexOf(b);
        return i >= 0 && j >= 0 && Math.abs(i - j) === 1;
    });
}

// Une `a` con su vecino `b` de la misma zona, fundiendo sus grupos, como `gJoin()` del prototipo.
function join(grupos, mods, a, b) {
    const G = normalize(grupos, mods);
    if (!neighbours(mods, a, b))
        return G;
    const x = groupOf(G, a), y = groupOf(G, b);
    if (x >= 0 && y >= 0 && x !== y) {
        G[x] = G[x].concat(G[y]);
        G.splice(y, 1);
    } else if (x >= 0) {
        G[x].push(b);
    } else if (y >= 0) {
        G[y].push(a);
    } else {
        G.push([a, b]);
    }
    return normalize(G, mods);
}

// Corta entre los vecinos `a` y `b` de un mismo grupo, como `gSplit()` del prototipo; un pedazo
// de uno solo sale del grupo.
function split(grupos, mods, a, b) {
    const G = normalize(grupos, mods), x = groupOf(G, a);
    if (x < 0 || x !== groupOf(G, b))
        return G;
    const g = G[x], i = g.indexOf(a), j = g.indexOf(b);
    if (Math.abs(i - j) !== 1)
        return G;
    const corte = Math.max(i, j);
    G.splice(x, 1, g.slice(0, corte), g.slice(corte));
    return normalize(G, mods);
}
