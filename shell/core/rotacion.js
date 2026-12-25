.pragma library
.import "../i18n/i18n.js" as I

// La rotación automática de fondos (`rNext` y `rTxt` del prototipo): qué fondo sigue, cuándo y
// lo que dicen sus textos. Lo usa Rotacion.qml; Apariencia y el selector, para mostrarla.

// "Cada": [valor de `cada`, texto], y en minutos.
var CADA = [['15', '15 min'], ['30', '30 min'], ['60', '1 h'], ['180', '3 h'], ['dia', 'Una vez por día']];
var MINUTOS = { '15': 15, '30': 30, '60': 60, '180': 180, dia: 1440 };
var ORDEN = [['azar', 'Al azar'], ['orden', 'En orden']];

// Cuándo toca el próximo cambio, en ms: "Una vez por día" son 24 h desde el último.
function dueAt(c) {
    return c.rotado + MINUTOS[c.cada] * 60000;
}

// Lo que la rotación recorre, como Mis fondos: los incluidos en Smooty (`names`, en `dir`) y
// después los de la carpeta (`files`), sin repetir.
function pool(names, dir, files) {
    return names.map(n => dir + n + '.jpg').concat(files).filter((p, i, a) => a.indexOf(p) === i);
}

// Lo que cambia en la configuración para poner `path` (de `pool`) a la hora `now`.
function changes(path, names, dir, now) {
    const i = names.findIndex(n => dir + n + '.jpg' === path);
    return i >= 0 ? { fondo: i, fondoPropio: '', semilla: 0, rotado: now } : { fondoPropio: path, semilla: 0, rotado: now };
}

// Cuántos recorre: 0 hasta que el núcleo dice qué hay en la carpeta (`Core.wallpapers`).
function count(names, dir, wallpapers) {
    return wallpapers.dir === '' ? 0 : pool(names, dir, wallpapers.files).length;
}

// Ya toca cambiar: prendida, con al menos dos fondos y pasada la hora.
function dueNow(c, now, count) {
    return c.rotar === 'si' && count >= 2 && dueAt(c) <= now;
}

// Una copia de `list` mezclada con `rand` (como Math.random).
function shuffle(list, rand) {
    const out = list.slice();
    for (let i = out.length - 1; i > 0; i--) {
        const j = Math.floor(rand() * (i + 1));
        const x = out[i];
        out[i] = out[j];
        out[j] = x;
    }
    return out;
}

function without(bag, path) {
    return bag.filter(p => p !== path);
}

// El mazo `bag` con los fondos nuevos de la carpeta (los de `now` que no estaban en `before`)
// metidos en lugares al azar. Vacío sigue vacío: se rearma con todos.
function grow(bag, before, now, rand) {
    if (bag.length === 0)
        return [];
    const out = bag.slice();
    for (const p of now) {
        if (before.indexOf(p) < 0 && out.indexOf(p) < 0)
            out.splice(Math.floor(rand() * (out.length + 1)), 0, p);
    }
    return out;
}

// El fondo que sigue a `current` entre `files` (los de `pool`), y el mazo que queda. En orden,
// el siguiente de la lista, dando la vuelta. Al azar, el primero del mazo: sin repetir hasta
// mostrarlos todos y nunca el actual. Con menos de dos fondos, ninguno (`path` vacío).
function next(files, current, orden, bag, rand) {
    if (files.length < 2)
        return { path: '', bag: [] };
    if (orden === 'orden')
        return { path: files[(files.indexOf(current) + 1) % files.length], bag: [] };
    let left = bag.filter(p => p !== current && files.indexOf(p) >= 0);
    if (left.length === 0)
        left = shuffle(files.filter(p => p !== current), rand);
    return { path: left[0], bag: left.slice(1) };
}

// Prenderla o apagarla, y cambiar "Cada", empiezan la cuenta de nuevo.
function toggle(c, now) {
    return { rotar: c.rotar === 'si' ? 'no' : 'si', rotado: now };
}

function every(cada, now) {
    return { cada: cada, rotado: now };
}

// Lo que dice el botón del encabezado del fondo.
function chip(c, t) {
    const tr = t || I.es;
    if (c.rotar !== 'si')
        return tr('Rotación');
    if (c.cada === 'dia')
        return tr('Una vez por día');
    return tr('Cada {0}', tr(CADA.find(x => x[0] === c.cada)[1]));
}

function two(n) {
    return (n < 10 ? '0' : '') + n;
}

// La hora de `d` como el reloj de la barra, sin segundos.
function clock(d, formato, tr) {
    let h = d.getHours(), suf = '';
    if (formato === '12') {
        suf = ' ' + tr(h < 12 ? 'a. m.' : 'p. m.');
        h = h % 12 || 12;
    }
    return two(h) + ':' + two(d.getMinutes()) + suf;
}

// La línea de estado: `count` fondos para recorrer; `locked`, la sesión está bloqueada.
function status(c, now, count, locked, t) {
    const tr = t || I.es;
    if (c.rotar !== 'si')
        return tr('Apagada.');
    if (count < 2)
        return tr('Hacen falta al menos dos fondos en tu carpeta.');
    const due = dueAt(c);
    if (locked && dueNow(c, now, count))
        return tr('Toca cambiar: cambia apenas desbloquees.');
    if (c.cada === 'dia') {
        const d = new Date(due), hoy = new Date(now);
        const time = clock(d, c.formato, tr);
        const text = d.toDateString() === hoy.toDateString() ? tr('Próximo cambio hoy a las {0}.', time) : tr('Próximo cambio mañana a las {0}.', time);
        // "p. m." ya termina con punto.
        return text.replace(/\.\.$/, '.');
    }
    const m = Math.max(1, Math.ceil((due - now) / 60000));
    const h = Math.floor(m / 60);
    const left = m < 60 ? tr('{0} min', m) : m % 60 ? tr('{0} h {1} min', h, m % 60) : tr('{0} h', h);
    return tr('Próximo cambio en {0}.', left);
}

// De dónde salen los fondos y cuándo no cambia.
function note(count, t) {
    const tr = t || I.es;
    const rest = tr('Los que bajes de Wallhaven se suman solos. Mientras la pantalla está bloqueada no cambia, y elegir uno a mano reinicia la cuenta.');
    return count < 2 ? rest : tr('Usa tus {0} fondos.', count) + ' ' + rest;
}
