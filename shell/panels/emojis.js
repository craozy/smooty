.pragma library
.import "tools.js" as T

// El selector de emojis, como `EM` del prototipo. Los emojis, sus nombres y sus palabras salen
// de `shell/data/emojis.json` (lo arma `tools/emojis.mjs` con los datos de Unicode); los kaomoji
// son de Smooty.

// Las categorías, como `EMC` del prototipo: [clave, nombre, ícono]. Las del medio son las de
// `cats` en los datos; `kao` no tiene ícono (se ve «ツ»).
var CATS = [
    ['rec', 'Recientes', 'history'],
    ['caras', 'Caras', 'sentiment_satisfied'],
    ['gestos', 'Gestos', 'waving_hand'],
    ['cor', 'Corazones', 'favorite'],
    ['ani', 'Animales', 'pets'],
    ['com', 'Comida', 'restaurant'],
    ['via', 'Viajes', 'flight'],
    ['obj', 'Objetos', 'lightbulb'],
    ['sim', 'Símbolos', 'emoji_symbols'],
    ['ban', 'Banderas', 'flag'],
    ['kao', 'Kaomoji', '']
];

// Los kaomoji del prototipo: [kaomoji, nombre, palabras para buscar].
var KAO = [
    ['¯\\_(ツ)_/¯', 'Ni idea', 'no sé hombros'],
    ['(╯°□°)╯︵ ┻━┻', 'Dar vuelta la mesa', 'bronca enojo'],
    ['┬─┬ノ( º _ ºノ)', 'Acomodar la mesa', 'calma'],
    ['( ͡° ͜ʖ ͡°)', 'Pícaro', 'lenny'],
    ['(づ｡◕‿‿◕｡)づ', 'Abrazo', 'abrazar cariño'],
    ['ʕ•ᴥ•ʔ', 'Osito', 'oso tierno'],
    ['(ノ◕ヮ◕)ノ*:･ﾟ✧', 'Alegría', 'magia feliz'],
    ['ಠ_ಠ', 'Mirada fija', 'desaprobación'],
    ['(｡•́︿•̀｡)', 'Tristecito', 'triste'],
    ['(っ˘ڡ˘ς)', 'Rico', 'comida delicioso'],
    ['ᕦ(ò_óˇ)ᕤ', 'Fuerza', 'músculo vamos'],
    ['(－‸ლ)', 'Me tapo la cara', 'uf']
];

// Los tonos de piel, como `EMT` y `EMTC`: el modificador y el color del botón.
var TONOS = ['', '\u{1F3FB}', '\u{1F3FC}', '\u{1F3FD}', '\u{1F3FE}', '\u{1F3FF}'];
var TONO_COLOR = ['#ffc83d', '#f7dece', '#f3d2a2', '#d5ab88', '#af7e57', '#7c533e'];

// Los recientes antes de elegir ninguno, como el prototipo; se guardan hasta 24.
var DE_FABRICA = ['😂', '❤️', '👍', '🔥', '😅', '🙏', '✨', '🥲', '😎', '🎉', '🧉', '👀'];
var MAX_RECIENTES = 24;

// La grilla: 8 columnas; un kaomoji ocupa media fila.
var COLS = 8;
var KAO_SPAN = 4;

var ZWJ = '\u200D';

// El primer código de `p` con el tono `m` atrás; sin los selectores de variante (FE0F), como
// los escribe Unicode. A mano con los pares sustitutos: el motor de QML de Qt 6.4 recorre los
// textos de a unidades de UTF-16.
function _pegar(p, m) {
    const s = p.replace(/\uFE0F/g, ''), c = s.charCodeAt(0);
    const n = c >= 0xD800 && c <= 0xDBFF ? 2 : 1;
    return s.slice(0, n) + m + s.slice(n);
}

// `e` con el tono `tono` (0 a 5). `t` dice dónde va, como en los datos: 0, no lleva; 1, después
// del primer código (👍🏽, 🧑🏽‍💻, 🏃🏽‍♀️‍➡️); 2, en la primera y en la última persona de una pareja
// (🧑🏽‍🤝‍🧑🏽, 👩🏽‍❤️‍👨🏽).
function conTono(e, t, tono) {
    if (!t || !tono || !TONOS[tono])
        return e;
    const partes = e.split(ZWJ), m = TONOS[tono];
    partes[0] = _pegar(partes[0], m);
    if (t === 2 && partes.length > 1)
        partes[partes.length - 1] = _pegar(partes[partes.length - 1], m);
    return partes.join(ZWJ);
}

// Para reconocer un emoji con o sin tono y con o sin FE0F.
function clave(s) {
    return String(s).replace(/\uD83C[\uDFFB-\uDFFF]|\uFE0F/g, '');
}

// Las palabras de un texto, sin mayúsculas ni tildes.
function palabras(s) {
    return T.nrm(String(s)).split(/[^a-z0-9]+/).filter(Boolean);
}

// El texto de los datos (ver tools/emojis.mjs) como {cats, items: [{e, c, t, n: {es, …},
// k: {es, …}}]}, con `c` la clave de su categoría, `n` el nombre y `k` las palabras para buscar;
// null si no se puede leer. Con `lang`, solo el castellano y ese idioma (para no tener los tres en
// memoria); sin él, todos.
function leer(text, lang) {
    let d;
    try {
        d = JSON.parse(text);
    } catch (err) {
        return null;
    }
    if (!d || !Array.isArray(d.e) || !Array.isArray(d.cats) || typeof d.c !== 'string' || typeof d.t !== 'string')
        return null;
    const langs = ['es', 'en', 'pt'].filter(l => (!lang || l === 'es' || l === lang) && Array.isArray(d[l]) && d[l].length === d.e.length);
    if (langs.indexOf('es') < 0)
        return null;
    const items = d.e.map((e, i) => {
        const n = {}, k = {};
        for (const l of langs) {
            const [nombre, extra] = String(d[l][i]).split('\t');
            n[l] = nombre;
            k[l] = nombre + ' ' + (extra || '');
        }
        return { e: e, c: d.cats[Number(d.c[i])] || '', t: Number(d.t[i]) || 0, n: n, k: k, _w: {} };
    });
    const porClave = {};
    for (const x of items)
        porClave[clave(x.e)] = x;
    return { cats: d.cats, items: items, porClave: porClave };
}

// Con mayúscula al principio, como los nombres del prototipo.
function _titulo(s) {
    return s ? s.charAt(0).toUpperCase() + s.slice(1) : s;
}

// El nombre de un emoji de los datos en `lang` (si no está, en castellano).
function nombre(x, lang) {
    return _titulo(x.n[lang] || x.n.es || '');
}

// Las palabras de un emoji en `lang`, una sola vez.
function _palabrasDe(x, lang) {
    if (!x._w[lang])
        x._w[lang] = palabras(x.k[lang] || '');
    return x._w[lang];
}

// Lo que se ve en la grilla: [{e (con el tono), n (nombre), kao}]. Con algo buscado, los que
// tienen todas las palabras buscadas (como comienzo de alguna de las suyas) en castellano o en
// `lang`, primero los que empiezan con lo buscado; si no, la categoría `cat`. `tr` traduce los
// nombres de los kaomoji (I18n.t).
function lista(datos, cat, q, lang, recientes, tono, tr) {
    const t = tr || (s => s);
    const items = datos ? datos.items : [];
    const emo = x => ({ e: conTono(x.e, x.t, tono), n: nombre(x, lang), kao: false });
    const kao = k => ({ e: k[0], n: t(k[1]), kao: true });
    const busca = palabras(q || '');
    if (busca.length) {
        const langs = lang && lang !== 'es' ? ['es', lang] : ['es'];
        const tiene = ws => busca.every(a => ws.some(b => b.indexOf(a) === 0));
        const todo = T.nrm(String(q).trim());
        const r = [];
        for (const x of items) {
            if (langs.some(l => tiene(_palabrasDe(x, l))))
                r.push(emo(x));
        }
        for (const k of KAO) {
            if (tiene(palabras(k[1] + ' ' + k[2] + ' ' + t(k[1]))))
                r.push(kao(k));
        }
        // Estable: los que empiezan con lo buscado, primero.
        const empieza = r.map(x => T.nrm(x.n).indexOf(todo) === 0 ? 0 : 1);
        return r.map((x, i) => [x, i]).sort((a, b) => empieza[a[1]] - empieza[b[1]] || a[1] - b[1]).map(p => p[0]);
    }
    if (cat === 'rec') {
        return (recientes || []).map(s => {
            const k = KAO.find(z => z[0] === s);
            if (k)
                return kao(k);
            const x = datos ? datos.porClave[clave(s)] : null;
            return { e: s, n: x ? nombre(x, lang) : t('Reciente'), kao: false };
        });
    }
    if (cat === 'kao')
        return KAO.map(kao);
    return items.filter(x => x.c === cat).map(emo);
}

// Las filas de la grilla: [[índices]]. Un kaomoji ocupa media fila.
function filas(L) {
    const out = [];
    let fila = [], col = 0;
    L.forEach((x, i) => {
        const span = x.kao ? KAO_SPAN : 1;
        if (col + span > COLS) {
            out.push(fila);
            fila = [];
            col = 0;
        }
        fila.push(i);
        col += span;
    });
    if (fila.length)
        out.push(fila);
    return out;
}

// La fila de `i` en `rows`; -1 si no está.
function filaDe(rows, i) {
    return rows.findIndex(r => r.indexOf(i) >= 0);
}

// El centro de `i` en su fila, en columnas.
function _centro(L, fila, i) {
    let col = 0;
    for (const j of fila) {
        const span = L[j].kao ? KAO_SPAN : 1;
        if (j === i)
            return col + span / 2;
        col += span;
    }
    return 0;
}

// Arriba (-1) o abajo (1): la celda más cercana de la fila de al lado, como `emVert`. En el borde
// se queda donde está.
function vertical(L, rows, sel, d) {
    const r = filaDe(rows, sel), destino = rows[r + d];
    if (r < 0 || !destino)
        return sel;
    const x = _centro(L, rows[r], sel);
    let mejor = destino[0], dist = Infinity;
    for (const j of destino) {
        const dx = Math.abs(_centro(L, destino, j) - x);
        if (dx < dist) {
            dist = dx;
            mejor = j;
        }
    }
    return mejor;
}

// La categoría siguiente (1) o anterior (-1), dando la vuelta.
function otraCat(cat, d) {
    const i = CATS.findIndex(c => c[0] === cat), n = CATS.length;
    return CATS[((i + d) % n + n) % n][0];
}

// Lo elegido va primero en los recientes, sin repetir y hasta 24.
function sumarReciente(rec, s) {
    return [s].concat((rec || []).filter(r => r !== s)).slice(0, MAX_RECIENTES);
}

// Los recientes guardados: textos cortos, sin repetir, hasta 24.
function limpiarRecientes(raw) {
    return (Array.isArray(raw) ? raw : [])
        .filter((x, i, a) => typeof x === 'string' && x !== '' && x.length < 40 && a.indexOf(x) === i)
        .slice(0, MAX_RECIENTES);
}

// Lo que se guarda en ~/.config/smooty/emojis.json, y lo que se lee de ahí (sin archivo o roto,
// los de fábrica).
function guardar(rec) {
    return JSON.stringify({ recientes: rec }, null, 1);
}

function leerRecientes(text) {
    try {
        const d = JSON.parse(text);
        if (d && Array.isArray(d.recientes))
            return limpiarRecientes(d.recientes);
    } catch (err) {
    }
    return DE_FABRICA.slice();
}
