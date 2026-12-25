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

// Fondos animados: videos cortos y GIF. Se mueven en bucle, sin sonido.
var ANIMATED = ['mp4', 'webm', 'mkv', 'gif'];

function _ext(path) {
    const m = /\.(\w+)$/.exec(path.replace(/^.*\//, ''));
    return m ? m[1].toLowerCase() : '';
}

function animated(path) {
    return ANIMATED.indexOf(_ext(path)) >= 0;
}

function isGif(path) {
    return _ext(path) === 'gif';
}

// Los bytes de `s` en UTF-8.
function _utf8(s) {
    const out = [];
    for (const ch of s) {
        const c = ch.codePointAt(0);
        if (c < 0x80)
            out.push(c);
        else if (c < 0x800)
            out.push(0xc0 | c >> 6, 0x80 | c & 63);
        else if (c < 0x10000)
            out.push(0xe0 | c >> 12, 0x80 | c >> 6 & 63, 0x80 | c & 63);
        else
            out.push(0xf0 | c >> 18, 0x80 | c >> 12 & 63, 0x80 | c >> 6 & 63, 0x80 | c & 63);
    }
    return out;
}

// FNV-1a de 64 bits de `s` (en UTF-8), en hexadecimal: la misma cuenta que `fnv64` del núcleo.
// Va en cuatro pedazos de 16 bits, de abajo hacia arriba.
function fnv64(s) {
    let l = [0x2325, 0x8422, 0x9ce4, 0xcbf2];
    for (const b of _utf8(s)) {
        l[0] ^= b;
        // Por el primo 2^40 + 0x1b3.
        const t = l.map(x => x * 0x1b3);
        t[2] += (l[0] & 0xff) << 8;
        t[3] += (l[0] >> 8) + ((l[1] & 0xff) << 8);
        for (let i = 0; i < 3; i++) {
            t[i + 1] += Math.floor(t[i] / 0x10000);
            t[i] %= 0x10000;
        }
        t[3] %= 0x10000;
        l = t;
    }
    return l.slice().reverse().map(x => ('000' + x.toString(16)).slice(-4)).join('');
}

// Dónde deja el núcleo la miniatura (el primer cuadro) de un fondo animado.
function thumbOf(home, path) {
    return home + '/.cache/smooty/thumbs/' + fnv64(path) + '.png';
}

// La imagen quieta de un fondo, para miniaturas y vistas: la misma imagen o la miniatura que
// mandó el núcleo (`thumbs`: ruta → miniatura). Sin miniatura, un GIF se ve en su primer cuadro
// y un video no tiene ('': va un ícono).
function stillOf(path, thumbs) {
    if (!animated(path))
        return path;
    return thumbs && thumbs[path] || (isGif(path) ? path : '');
}

// "Pausar los fondos animados" (`pausaAnimados`).
var PAUSA = [['completa', 'Con ventanas en pantalla completa'], ['ventana', 'Siempre que haya una ventana'], ['nunca', 'Nunca']];

// Si se mueve el fondo (`aWhy` del prototipo): 'fijo' si no es animado, 'calma' con movimiento
// reducido (queda el primer cuadro), 'fs' o 'win' en pausa por las ventanas del espacio, 'play'.
function motion(isAnimated, still, pausa, windows, fullscreen) {
    if (!isAnimated)
        return 'fijo';
    if (still)
        return 'calma';
    if (pausa === 'completa' && fullscreen)
        return 'fs';
    if (pausa === 'ventana' && windows)
        return 'win';
    return 'play';
}

// Los fondos creados con IA: el núcleo los guarda en la carpeta como `ia-<fecha>-<hora>-<n>.png`
// (por ejemplo `ia-20261225-101500-1.png`).
function byAi(path) {
    return /^ia-\d{8}-\d{6}-\d+\.png$/.test(path.replace(/^.*\//, ''));
}

// El nombre de una miniatura para leer (`nm` del prototipo): el del archivo y, si es animado o
// creado con IA, eso. `t` traduce (I18n.t).
function spoken(path, t) {
    const extra = animated(path) ? t('animado') : byAi(path) ? t('creado con IA') : '';
    return label(path) + (extra ? ', ' + extra : '');
}
