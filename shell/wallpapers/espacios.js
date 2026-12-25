.pragma library

// Un fondo distinto por escritorio (`porEspacio`): qué fondo tiene cada espacio. En
// `fondosEspacio` cada espacio (su número en la barra) lleva un fondo de fábrica por su nombre
// (`names`, en la carpeta `dir`) o la ruta de una imagen. El fondo de la configuración
// (`fondo`/`fondoPropio`) es siempre el del espacio en el que estás: de él salen los colores.

// El número del espacio activo de un monitor (como lo da el evento `workspaces`); 0 si no se sabe.
function active(output) {
    const w = output && output.workspaces ? output.workspaces.find(x => x.active) : null;
    return w ? w.index : 0;
}

// El del monitor con el foco.
function focused(outputs) {
    return active(outputs.find(o => o.focused));
}

// Cómo se guarda `path`: los de fábrica por su nombre, así siguen andando si se mueve la carpeta.
function entry(path, names, dir) {
    const i = names.findIndex(n => dir + n + '.jpg' === path);
    return i >= 0 ? names[i] : path;
}

// La ruta de lo guardado, con `~/` como la carpeta `home`.
function path(e, names, dir, home) {
    if (names.indexOf(e) >= 0)
        return dir + e + '.jpg';
    return e.indexOf('~/') === 0 ? home + e.slice(1) : e;
}

// Lo que cambia en la configuración para que `e` sea el fondo de ahora.
function changes(e, names) {
    const i = names.indexOf(e);
    return i >= 0 ? { fondo: i, fondoPropio: '', semilla: 0 } : { fondoPropio: e, semilla: 0 };
}

// El fondo que muestra el espacio `ws`: el suyo, si está prendido y tiene; si no, `actual`.
function wallOf(c, ws, actual, names, dir, home) {
    const e = c.porEspacio === 'si' && ws > 0 ? c.fondosEspacio[String(ws)] : '';
    return e ? path(e, names, dir, home) : actual;
}

// Una copia de `map` con `e` para el espacio `ws`.
function assign(map, ws, e) {
    const out = Object.assign({}, map);
    out[String(ws)] = e;
    return out;
}

// Al prenderlo: los espacios 1 a `n` que no tienen fondo reciben uno de `pool` (la lista de Mis
// fondos), siguiendo desde el de ahora (`actual`, el del espacio `cur`), y `cur` se queda con el
// de ahora. Sin saber el espacio, cuenta como el 1.
function turnOn(map, pool, actual, cur, n, names, dir) {
    const at = cur > 0 ? cur : 1, k = Math.max(0, pool.indexOf(actual)), out = Object.assign({}, map);
    for (let t = 1; t <= n; t++) {
        if (!out[String(t)] && pool.length)
            out[String(t)] = entry(pool[((k + t - at) % pool.length + pool.length) % pool.length], names, dir);
    }
    out[String(at)] = entry(actual, names, dir);
    return out;
}

// Los espacios de la barra (1 a `n`) que tienen el fondo `p`, en orden.
function spacesOf(map, p, n, names, dir, home) {
    const out = [];
    for (let t = 1; t <= n; t++) {
        const e = map[String(t)];
        if (e && path(e, names, dir, home) === p)
            out.push(t);
    }
    return out;
}
