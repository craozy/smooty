.pragma library
.import "../i18n/i18n.js" as I
.import "../widgets/widgets.js" as W
.import "ia.js" as A

// Las funciones de la IA fuera del asistente, como el prototipo: las acciones del portapapeles
// (`CBA`), el resumen de avisos (`sumH`), la paleta por descripción (`palDo`), los fondos
// creados (`gRun`) y el dictado (`dWave`). Acá está lo que se le pide al modelo y cómo se lee
// lo que contesta; quien lo manda es IaExtras.

function tr0(t) {
    return t || I.es;
}

// Un texto de una línea, sin caracteres de control, de hasta `max` letras; si no, null.
function shortText(v, max) {
    if (typeof v !== 'string')
        return null;
    const s = v.trim();
    return s && s.length <= max && !/[\u0000-\u001f\u007f]/.test(s) ? s : null;
}

// Lo que contestó el modelo, sin el bloque de código ni las comillas que lo envuelven.
function clean(text) {
    let s = String(text || '').trim();
    const fence = s.match(/^```[a-z]*\s*([\s\S]*?)\s*```$/);
    if (fence)
        s = fence[1].trim();
    const pares = { '"': '"', '«': '»', '“': '”', "'": "'" };
    const a = s[0], b = s[s.length - 1];
    if (s.length > 1 && pares[a] === b && s.slice(1, -1).indexOf(b) < 0)
        s = s.slice(1, -1).trim();
    return s;
}

// El primer objeto JSON de `text` (con o sin bloque de código, con texto antes); si no, null.
function jsonObject(text) {
    const s = clean(text), i = s.indexOf('{'), j = s.lastIndexOf('}');
    if (i < 0 || j < i)
        return null;
    try {
        const o = JSON.parse(s.slice(i, j + 1));
        return o && typeof o === 'object' && !Array.isArray(o) ? o : null;
    } catch (e) {
        return null;
    }
}

// ---------- portapapeles ----------

// Las acciones: [clave, botón, lo que dice al terminar, ícono].
var CLIP = [
    ['tr', 'Traducir', 'Traducido', 'translate'],
    ['re', 'Resumir', 'Resumido', 'short_text'],
    ['co', 'Corregir', 'Corregido', 'spellcheck'],
    ['fo', 'Más formal', 'Más formal', 'work']
];

// Traducir va y viene entre el idioma de la shell y el castellano; en una shell en castellano,
// con el inglés. Un texto en otro idioma va al de la shell.
var TRADUCIR = {
    es: 'Si el texto está en castellano, traducilo al inglés; si está en otro idioma, traducilo al castellano.',
    en: 'Si el texto está en inglés, traducilo al castellano; si está en otro idioma, traducilo al inglés.',
    pt: 'Si el texto está en portugués, traducilo al castellano; si está en otro idioma, traducilo al portugués.'
};

var CLIP_ORDEN = {
    tr: TRADUCIR.es,
    re: 'Resumí el texto en una o dos oraciones, en el mismo idioma.',
    co: 'Corregí la ortografía, la puntuación y la gramática del texto, sin cambiar lo que dice ni el idioma.',
    fo: 'Reescribí el texto con un tono más formal, en el mismo idioma.'
};

var CLIP_SISTEMA = ' Devolvé solo el texto resultante, sin comillas, sin explicaciones y sin nada antes ni después. ' +
    'Si es un comando, un enlace o un número, devolvelo igual.';

// Lo más largo que se manda.
var CLIP_MAX = 8000;

// Una entrada del portapapeles ({kind, text}) que se puede traducir, resumir…: texto que no sea
// un color copiado.
function clipable(item) {
    if (!item || item.kind === 'image' || typeof item.text !== 'string')
        return false;
    const s = item.text.trim();
    return s !== '' && !/^#[0-9a-f]{6}$/i.test(s);
}

// El pedido de la acción `k` sobre `text` con la shell en `lang`: {system, messages}.
function clipAsk(k, text, lang) {
    const orden = k === 'tr' ? TRADUCIR[lang] || TRADUCIR.es : CLIP_ORDEN[k];
    return { system: orden + CLIP_SISTEMA, messages: [{ role: 'user', text: String(text).slice(0, CLIP_MAX) }] };
}

function clipDone(k, t) {
    const a = CLIP.find(x => x[0] === k);
    return a ? tr0(t)(a[2]) : '';
}

// ---------- resumen de avisos ----------

// Con cuántos avisos aparece, y cuántos se mandan como mucho.
var RESUMEN_MIN = 3;
var RESUMEN_MAX = 20;
// Lo más largo de cada aviso.
var NOTA_MAX = 280;

var RESUMEN_SISTEMA = 'Resumí estos avisos del escritorio en castellano rioplatense, en dos oraciones como mucho y en ' +
    'texto plano, lo más nuevo primero. Si alguno espera respuesta, decilo. No inventes nada que no esté en los avisos.';

var IDIOMA = { en: ' Respondé en inglés.', pt: ' Respondé en portugués.' };

function summarizable(list) {
    return list.length >= RESUMEN_MIN;
}

// Sin marcado y en una línea.
function plainLine(s) {
    return String(s || '').replace(/<[^>]*>/g, '').replace(/\s+/g, ' ').trim();
}

// Una línea por aviso (de Notifs.list, el más nuevo primero), numerada.
function noteLine(n, i) {
    const title = plainLine(n.title), body = plainLine(n.body).slice(0, NOTA_MAX);
    const app = plainLine(n.app);
    return (i + 1) + '. ' + (app && app !== title ? app + ': ' : '') + title + (body ? ' — ' + body : '') +
        (n.reply ? ' (espera respuesta)' : '');
}

// El pedido del resumen, en el idioma `lang` de la shell.
function summaryAsk(list, lang) {
    return {
        system: RESUMEN_SISTEMA + (IDIOMA[lang] || ''),
        messages: [{ role: 'user', text: list.slice(0, RESUMEN_MAX).map(noteLine).join('\n') }]
    };
}

// Cambia cuando cambian los avisos que se resumen, también si uno se actualiza.
function summaryKey(list) {
    return JSON.stringify(list.slice(0, RESUMEN_MAX).map(n => [n.key, n.app, n.title, n.body, !!n.reply]));
}

// ---------- paleta por descripción ----------

var PALETA_SISTEMA = 'Armá una paleta de colores para la descripción. Respondé solo con un objeto JSON, sin nada más: ' +
    '{"nombre":"<dos o tres palabras en {idioma}>","tono":<0 a 360, el tono OKLCH>,"croma":<0.01 a 0.2, la saturación OKLCH>,' +
    '"estilo":"sobrio"|"vibrante"|"intenso","modo":"claro"|"oscuro"|null}. "modo" va null si la descripción no lo pide.';

var ESTILOS = ['sobrio', 'vibrante', 'intenso'];

// El nombre de la paleta viene en el idioma `lang` de la shell.
function paletteAsk(desc, lang) {
    const idioma = { en: 'inglés', pt: 'portugués' }[lang] || 'castellano';
    return { system: PALETA_SISTEMA.replace('{idioma}', idioma), messages: [{ role: 'user', text: String(desc).slice(0, 500) }] };
}

// La paleta que contestó el modelo ({name, h, c, estilo, modo}), revisada; null si no sirve.
function parsePalette(text) {
    const o = jsonObject(text);
    if (!o || typeof o.tono !== 'number' || !isFinite(o.tono) || typeof o.croma !== 'number' || !isFinite(o.croma))
        return null;
    return {
        name: shortText(o.nombre, 40) || 'Tu paleta',
        h: ((Math.round(o.tono) % 360) + 360) % 360,
        c: Math.round(Math.min(.2, Math.max(.006, o.croma)) * 1000) / 1000,
        estilo: ESTILOS.indexOf(o.estilo) >= 0 ? o.estilo : 'vibrante',
        modo: o.modo === 'claro' || o.modo === 'oscuro' ? o.modo : ''
    };
}

// Lo que cambia en la configuración para usar la paleta `p`, como `palDo`: un tema fijo propio.
function paletteChanges(p, c) {
    return { fuente: 'tema', tema: 'ia', estilo: p.estilo, modo: p.modo || c.modo, iaPal: [p.name, p.h, p.c] };
}

// Lo que hay que volver a poner para deshacerlo.
function paletteBefore(c) {
    return { fuente: c.fuente, tema: c.tema, estilo: c.estilo, modo: c.modo, iaPal: JSON.parse(JSON.stringify(c.iaPal)) };
}

// Cinco muestras de claro a oscuro, como `palSw`.
function swatches(h, c) {
    return [[.85, 1], [.74, 1], [.62, .8], [.48, .6], [.32, .45]]
        .map(x => W.oklch(x[0], Math.min(.18, Math.max(.012, c) * x[1] * 1.1), h));
}

// ---------- fondos creados ----------

// Por qué no se pueden crear fondos (`st` es el último `ai_status`); vacío si se puede.
function genWhy(ia, st, t) {
    const tr = tr0(t), s = st || {}, p = A.providerName(ia.proveedor);
    if (ia.motor === 'local')
        return tr('Con el motor local no se crean fondos: elegí Nube o Automático en Ajustes → Inteligencia artificial.');
    if (s.cloud === 'sin_clave' || !s.cloud)
        return tr('Falta la clave de {0}. Guardala en Ajustes → Inteligencia artificial.', p);
    if (s.cloud !== 'ok')
        return tr('{0} no responde: revisá la clave y la conexión en Ajustes → Inteligencia artificial.', p);
    if (!s.images)
        return tr('{0} no crea imágenes: elegí OpenAI o Google Gemini en Ajustes → Inteligencia artificial.', p);
    return '';
}

// Lo que se le pide al proveedor.
function genPrompt(q) {
    return 'Fondo de pantalla para un escritorio, apaisado, sin texto, sin letras y sin marcas de agua: ' + String(q).trim();
}

// El título de las opciones que llegaron (`n`, normalmente cuatro).
function genTitle(n, q, t) {
    const tr = tr0(t);
    if (n === 4)
        return tr('Cuatro opciones para «{0}»', q);
    return n === 1 ? tr('Una opción para «{0}»', q) : tr('{0} opciones para «{1}»', n, q);
}

// ---------- dictado ----------

// Las barras de la onda, como `#dwv`.
var BARS = 18;

// Los últimos niveles (0 a 1) con `v` al final.
function pushLevel(levels, v) {
    const x = typeof v === 'number' && isFinite(v) ? Math.min(1, Math.max(0, v)) : 0;
    return levels.concat([x]).slice(-BARS);
}

// Lo dictado en una línea y sin caracteres de control (wtype los teclearía: Enter, Esc…).
function dictText(text) {
    return String(text || '').replace(/[\u0000-\u001f\u007f]+/g, ' ').replace(/ {2,}/g, ' ').trim();
}

// Escribe lo dictado donde está el foco, sin pasar por un shell. El texto va por la entrada
// (`wtype -` lee de ahí), nunca en los argumentos: se verían en /proc/<pid>/cmdline.
var TYPE = ['wtype', '-'];

// Copia lo que le llega por la entrada, como texto (sin el tipo, wl-copy lo adivina).
var COPY = ['wl-copy', '--type', 'text/plain'];

// ---------- captura ----------

var SHOT_Q = '¿Qué se ve en esta captura?';
