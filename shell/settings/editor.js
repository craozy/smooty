.pragma library
.import "../core/config.js" as C

// Cuentas del editor de la barra: `mods` es {izq, cen, der}. Ninguna cambia el que recibe.

// En qué zona está la isla `m`; '' si no está en la barra.
function zoneOf(mods, m) {
    return C.ZONES.find(z => mods[z].indexOf(m) >= 0) || '';
}

// Las islas sin usar, en el orden de `MO_KEYS`.
function free(mods) {
    return C.MO_KEYS.filter(m => zoneOf(mods, m) === '');
}

// `mvMod`: lleva `m` a la zona `z` en el lugar `i` (sin `i`, al final). Con `z` '' la saca.
function move(mods, m, z, i) {
    const next = {};
    for (const k of C.ZONES)
        next[k] = mods[k].filter(x => x !== m);
    if (z)
        next[z].splice(i === undefined ? next[z].length : i, 0, m);
    return next;
}

// "Orden": corre `m` `d` lugares dentro de su zona, sin salirse.
function step(mods, m, d) {
    const z = zoneOf(mods, m);
    if (!z)
        return move(mods, m, '');
    const i = mods[z].indexOf(m);
    return move(mods, m, z, Math.min(mods[z].length - 1, Math.max(0, i + d)));
}

// La barra no puede quedar vacía.
function valid(mods) {
    return C.ZONES.some(z => mods[z].length > 0);
}

// Dónde insertar con el puntero en `y`: antes del primero cuyo centro está más abajo.
function insertIndex(centers, y) {
    const i = centers.findIndex(c => c > y);
    return i < 0 ? centers.length : i;
}
