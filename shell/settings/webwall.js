.pragma library

// Ajustes → Apariencia → Fondo, pestaña Web: las fuentes, las resoluciones y lo que se ve de
// cada búsqueda. Lo de cada fuente llega del núcleo como `Core.web[fuente]`
// ({id, page, items, more, error, loading}).

// [clave, nombre], en el orden en que se piden y se intercalan. Por ahora solo Wallhaven.
var SOURCES = [['wallhaven', 'Wallhaven']];

// [clave, ancho, alto, nombre]: al menos ese ancho y ese alto. De la más alta a la más baja.
var RES = [['4k', 3840, 2160, '4K'], ['1440p', 2560, 1440, '1440p'], ['1080p', 1920, 1080, '1080p']];

// Se busca después de dejar de escribir, en ms.
var WAIT = 350;

function res(key) {
    return RES.find(r => r[0] === key) || RES[RES.length - 1];
}

function label(key) {
    return res(key)[3];
}

// La resolución que le corresponde a un monitor de w × h: la más alta que entra, también girado.
function forMonitor(w, h) {
    const a = Math.max(w, h), b = Math.min(w, h);
    const r = RES.find(x => a >= x[1] && b >= x[2]);
    return r ? r[0] : RES[RES.length - 1][0];
}

// El tamaño del monitor `screen` (o del primero), como lo da el evento `display`; null si no se sabe.
function monitor(outputs, screen) {
    const o = outputs.find(x => x.name === screen) || outputs[0];
    return o && o.mode ? { w: o.mode.width, h: o.mode.height } : null;
}

// Lo que se le pide al núcleo, sin `cmd` ni `id` (los pone Core).
function request(query, sources, resKey, page) {
    const r = res(resKey);
    return {
        query: query.trim(),
        sources: SOURCES.map(s => s[0]).filter(s => sources.indexOf(s) >= 0),
        min_w: r[1],
        min_h: r[2],
        page: page
    };
}

function key(item) {
    return item.source + ':' + item.id;
}

function size(item) {
    return item.w + '×' + item.h;
}

// Los resultados de las fuentes prendidas, intercalados, sin repetidos y de la resolución pedida
// o más.
function items(web, sources, resKey) {
    const r = res(resKey);
    const lists = SOURCES.map(s => s[0]).filter(s => sources.indexOf(s) >= 0 && web[s])
        .map(s => web[s].items.filter(it => it.w >= r[1] && it.h >= r[2]));
    const out = [], seen = {};
    const n = lists.reduce((m, l) => Math.max(m, l.length), 0);
    for (let i = 0; i < n; i++) {
        for (const l of lists) {
            if (i < l.length && !seen[key(l[i])]) {
                seen[key(l[i])] = true;
                out.push(l[i]);
            }
        }
    }
    return out;
}

// Cómo va la búsqueda en las fuentes prendidas: `loading`, alguna busca la primera página;
// `loadingMore`, alguna la siguiente; `errors`, [[clave, nombre, mensaje]]; `failed`, fallaron
// todas; `more`, hay más para pedir.
function status(web, sources) {
    const on = SOURCES.filter(s => sources.indexOf(s[0]) >= 0 && web[s[0]]);
    const errors = on.filter(s => !web[s[0]].loading && web[s[0]].error).map(s => [s[0], s[1], web[s[0]].error]);
    return {
        loading: on.some(s => web[s[0]].loading && web[s[0]].page === 1),
        loadingMore: on.some(s => web[s[0]].loading && web[s[0]].page > 1),
        errors: errors,
        failed: on.length > 0 && errors.length === on.length,
        more: morePages(web, sources).length > 0
    };
}

// Lo que se pide al llegar cerca del final de los resultados: la página siguiente de cada fuente
// que tiene más, juntas las que van por la misma.
function morePages(web, sources) {
    const out = [];
    for (const [s] of SOURCES) {
        const w = web[s];
        if (sources.indexOf(s) < 0 || !w || w.loading || w.error || !w.more)
            continue;
        const g = out.find(x => x.page === w.page + 1);
        if (g)
            g.sources.push(s);
        else
            out.push({ page: w.page + 1, sources: [s] });
    }
    return out;
}

// Las fuentes a las que les falló la página siguiente (no la primera): eso se avisa al final de
// los resultados, con lo de antes a la vista.
function failedMore(web, sources) {
    return SOURCES.map(s => s[0]).filter(s => sources.indexOf(s) >= 0 && web[s] && !web[s].loading && web[s].error && web[s].page > 1);
}

// La resolución que sigue para abajo, o vacío si es la más baja.
function lower(resKey) {
    const i = RES.findIndex(r => r[0] === resKey);
    return i >= 0 && i < RES.length - 1 ? RES[i + 1][0] : '';
}

// Si ya está en la carpeta de fondos (`wallhaven-<id>.<ext>`), su ruta; si no, vacío. El
// núcleo lo dice en `have` al buscar; la lista de fondos (solo los más nuevos) lo ve si se bajó
// después.
function downloaded(files, item) {
    return item.have || inFolder(files, item);
}

// Su ruta si está en la lista de fondos (`files`); si no, vacío. Solo así se pone sin pedirlo:
// `have` es de cuando se buscó, y el archivo puede ya no estar.
function inFolder(files, item) {
    const name = item.source + '-' + item.id + '.';
    return files.find(f => f.slice(f.lastIndexOf('/') + 1).indexOf(name) === 0) || '';
}

// Columnas de la grilla, como `repeat(auto-fill, minmax(min(10rem, 40%), 1fr))` con .4rem entre
// columnas.
function columns(width, em) {
    const gap = .4 * em, min = Math.min(10 * em, .4 * width);
    return min > 0 ? Math.max(1, Math.floor((width + gap) / (min + gap))) : 1;
}

// Favoritos de la web (`favoritos` de la configuración): los marcados con el corazón, de
// cualquier búsqueda, para verlos y bajarlos después.

// Cuántos se guardan como mucho (como `cleanFavoritos` de config.js).
var FAV_MAX = 200;

function isFav(favs, item) {
    return favs.some(f => key(f) === key(item));
}

// Lo marca (primero en la lista, con lo que se buscó) o, si ya estaba, lo saca. Con la lista
// llena no lo marca: null (no se saca ninguno sin avisar).
function toggleFav(favs, item, query) {
    if (isFav(favs, item))
        return favs.filter(f => key(f) !== key(item));
    if (favs.length >= FAV_MAX)
        return null;
    return [{
        source: item.source, id: item.id, title: item.title || '', query: query.trim(),
        thumb: item.thumb, full: item.full, w: item.w, h: item.h, ext: item.ext
    }].concat(favs);
}

// Sin mayúsculas ni tildes.
function fold(s) {
    return s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').trim();
}

function _matching(favs, text) {
    const t = fold(text);
    return favs.filter(f => !t || [f.title, f.query, f.id].some(s => fold(s).indexOf(t) >= 0));
}

function _fits(item, resKey) {
    const r = res(resKey);
    return item.w >= r[1] && item.h >= r[2];
}

// Los que coinciden con `text` (en el nombre, en lo que se buscó o en el id) y son de la
// resolución pedida o más.
function favItems(favs, text, resKey) {
    return _matching(favs, text).filter(f => _fits(f, resKey));
}

// Cuántos coinciden con `text`, de cualquier resolución.
function favMatches(favs, text) {
    return _matching(favs, text).length;
}

// La primera resolución más baja que `resKey` en la que hay alguno que coincide, y cuántos:
// [clave, cuántos]; null si no hay.
function favLower(favs, text, resKey) {
    const all = _matching(favs, text), i = RES.findIndex(r => r[0] === resKey);
    const r = RES.slice(i + 1).find(x => all.some(f => _fits(f, x[0])));
    return r ? [r[0], all.filter(f => _fits(f, r[0])).length] : null;
}
