.pragma library

// Cuentas del selector de fondos: qué imágenes hay, cómo se llaman, de qué color son y dónde
// va cada una en la tira.

// De dónde salen: todos, los que trae Smooty o los de la carpeta.
var FROM = [['todos', 'Todos'], ['incl', 'Incluidos'], ['mios', 'Mi carpeta']];

// Los grupos de color: el tono del centro y el nombre.
var HU = [[20, 'Rojos y rosas'], [70, 'Dorados'], [140, 'Verdes'], [205, 'Turquesas'], [265, 'Azules'], [320, 'Violetas']];

// Con menos croma es un gris: no entra en ningún grupo.
var GRAY = .02;

// Los fondos, en orden: los incluidos (`names`, en `dir`) y las imágenes de la persona (`files`).
// `now` es el que está puesto: si es una imagen de otra carpeta, va primera entre las suyas.
function list(names, dir, files, now) {
    const own = files.slice();
    const all = names.map((n, i) => ({ path: dir + n + '.jpg', own: false, index: i }));
    if (now && own.indexOf(now) < 0 && !all.some(e => e.path === now))
        own.unshift(now);
    return all.concat(own.map(p => ({ path: p, own: true, index: -1 })));
}

// El nombre para mostrar: sin la extensión, con espacios y la primera en mayúscula.
function label(path) {
    const n = path.replace(/^.*\//, '').replace(/(.)\.\w+$/, '$1').replace(/-/g, ' ');
    return n.charAt(0).toUpperCase() + n.slice(1);
}

// El grupo de color de unas semillas `[[tono, croma], …]`, o -1.
function hueOf(seeds) {
    if (!seeds || !seeds.length || seeds[0][1] < GRAY)
        return -1;
    let best = -1, near = Infinity;
    HU.forEach((g, i) => {
        const d = Math.abs(g[0] - seeds[0][0]) % 360;
        const e = Math.min(d, 360 - d);
        if (e < near) {
            near = e;
            best = i;
        }
    });
    return best;
}

// Los grupos que tienen algún fondo; `seeds` es {ruta: semillas}.
function hues(all, seeds) {
    return HU.map((_, i) => i).filter(i => all.some(e => hueOf(seeds[e.path]) === i));
}

// Los fondos de `from` y, si `hue` no es -1, de ese grupo de color.
function filter(all, from, hue, seeds) {
    return all.filter(e => (from === 'todos' || (from === 'mios') === e.own) && (hue < 0 || hueOf(seeds[e.path]) === hue));
}

function find(shown, path) {
    return shown.findIndex(e => e.path === path);
}

// La ruta que queda `d` lugares más allá de `path`, sin pasarse de las puntas.
function step(shown, path, d) {
    if (!shown.length)
        return '';
    return shown[Math.max(0, Math.min(shown.length - 1, Math.max(0, find(shown, path)) + d))].path;
}

// Otro cualquiera; `r` va de 0 a 1. Vacío si no hay otro.
function other(shown, path, r) {
    const l = shown.filter(e => e.path !== path);
    return l.length ? l[Math.min(l.length - 1, Math.floor(r * l.length))].path : '';
}

// Lo que cambia en la configuración al poner el fondo `e` con el color `seed`.
function choice(e, seed) {
    return e.own ? { fondoPropio: e.path, semilla: seed } : { fondo: e.index, fondoPropio: '', semilla: seed };
}

// Cuánto se corre la tira de `n` fondos para que el `k`, abierto a `big`, quede en el medio de
// un ancho `W` sin dejar huecos en las puntas. Los demás miden `slat`, con `gap` en el medio.
function offset(W, n, k, slat, gap, big) {
    const all = (n - 1) * (slat + gap) + big;
    if (all < W)
        return (W - all) / 2;
    return Math.max(W - all, Math.min(0, (W - big) / 2 - k * (slat + gap)));
}

// Columnas de la cuadrícula en un ancho `W`, de `min` como mucho de angostas.
function columns(W, min, gap) {
    return Math.max(1, Math.floor((W + gap) / (min + gap)));
}
