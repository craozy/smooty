.pragma library
.import "en.js" as EN
.import "pt.js" as PT

// Los idiomas de la shell. Los textos están escritos en español en el código, y cada idioma
// tiene su diccionario: texto en español → traducción. Lo que falte se ve en español. Un texto
// con partes que cambian las lleva como {0}, {1}…
//
// Para sumar un idioma: su `<código>.js`, acá en `DICT` y `NAMES`, y en `lengua` de
// `config.js`. `i18n.test.mjs` revisa que no falte ningún texto.

var DICT = { en: EN.T, pt: PT.T };

// Cada idioma con su propio nombre, en el orden de Ajustes.
var NAMES = [['es', 'Español'], ['en', 'English'], ['pt', 'Português']];

// El idioma que corresponde a lo elegido (`auto` o un código) y al del sistema (`pt_BR.UTF-8`).
// Con un sistema en un idioma que no está, inglés.
function resolve(choice, locale) {
    const has = l => NAMES.some(n => n[0] === l);
    if (has(choice))
        return choice;
    const system = String(locale || '').slice(0, 2).toLowerCase();
    return has(system) ? system : 'en';
}

// `text` con los {0}, {1}… reemplazados por `args`.
function fill(text, args) {
    return text.replace(/\{(\d)\}/g, (all, i) => i < args.length ? String(args[i]) : all);
}

function find(lang, text) {
    const d = DICT[lang];
    return d && Object.prototype.hasOwnProperty.call(d, text) ? d[text] : null;
}

// `text` (en español) en `lang`.
function tr(lang, text, args) {
    const found = find(lang, text);
    return fill(found === null ? text : found, args || []);
}

// Sin idioma: el español. Lo usan las funciones que reciben un traductor y no se lo dieron.
function es(text, ...args) {
    return fill(text, args);
}

// Los textos con partes que cambian, como expresiones regulares: primero los más largos, que son
// los más precisos. Los que casi no tienen letras propias agarrarían cualquier cosa.
var _patterns = {};

function patterns(lang) {
    if (!_patterns[lang]) {
        const letters = k => k.replace(/\{\d\}/g, '').replace(/[^a-záéíóúñü]/gi, '').length;
        _patterns[lang] = Object.keys(DICT[lang] || {})
            .filter(k => k.indexOf('{0}') >= 0 && letters(k) >= 6)
            .sort((a, b) => letters(b) - letters(a))
            .map(k => ({
                re: new RegExp('^' + k.replace(/[.*+?^$()|[\]\\]/g, '\\$&').replace(/\{\d\}/g, '([\\s\\S]+?)') + '$'),
                // Qué {n} es cada grupo.
                order: (k.match(/\{\d\}/g) || []).map(m => Number(m[1])),
                to: DICT[lang][k],
                // Empieza con lo que cambia: eso no puede tragarse una oración de antes.
                lead: k[0] === '{',
                // Cuántas oraciones tiene.
                n: sentences(k, '.').length
            }));
    }
    return _patterns[lang];
}

// La traducción de `text` entero, si es un texto conocido o uno con partes que cambian (que
// también se traducen); null si no. `n`, si va, es cuántas oraciones tiene que tener el texto
// conocido.
function whole(lang, text, n) {
    const exact = find(lang, text);
    if (exact !== null)
        return n === undefined || sentences(text, '.').length === n ? exact : null;
    for (const p of patterns(lang)) {
        if (n !== undefined && p.n !== n)
            continue;
        const m = p.re.exec(text);
        if (!m || (p.lead && sentences(m[1], '.').length > 1))
            continue;
        const args = [];
        p.order.forEach((k, i) => args[k] = message(lang, m[i + 1]));
        return fill(p.to, args);
    }
    return null;
}

// Un mensaje que ya llega armado en español, como los del núcleo. Las partes que cambian (un
// error adentro de otro, por ejemplo) también se traducen, y si vienen varios mensajes juntos,
// cada uno. Lo que no se conoce queda como está.
function message(lang, text) {
    if (!text || !DICT[lang])
        return text;
    for (const joint of ['\n', '; ']) {
        if (find(lang, text) === null && text.indexOf(joint) >= 0)
            return text.split(joint).map(part => message(lang, part)).join(joint);
    }
    const w = whole(lang, text);
    if (w !== null)
        return w;
    // Las colas que agrega el núcleo ("O cambiá el motor…", "Para usar la nube…") se reconocen
    // aunque lo de antes no termine en punto (un error de la nube, por ejemplo).
    for (const re of TAILS) {
        const m = re.exec(text);
        if (m)
            return message(lang, m[1]) + ' ' + message(lang, m[2]);
    }
    // Varias oraciones unidas con espacios (como "Sin motor" del núcleo): de cada lugar, la tira
    // más larga de oraciones que sea un texto conocido (hay de dos oraciones), si no una sola.
    const parts = sentences(text, '.');
    if (parts.length > 1) {
        const out = [];
        for (let i = 0; i < parts.length;) {
            let j = parts.length;
            let t = null;
            for (; j > i + 1; j--) {
                t = whole(lang, parts.slice(i, j).join(' '), j - i);
                if (t !== null)
                    break;
            }
            out.push(t !== null ? t : message(lang, parts[i]));
            i = t !== null ? j : i + 1;
        }
        return out.join(' ');
    }
    // Una oración con un motivo después de los dos puntos.
    const colon = sentences(text, ':');
    if (colon.length > 1)
        return colon.map(part => message(lang, part)).join(' ');
    return text;
}

// Lo de antes (que no termina en punto) y la cola.
var TAILS = [
    /^(.*[^.]) (O cambiá el motor a Automático o (?:Nube|Local) en .+\.)$/,
    /^(.*[^.]) (Para usar la nube, apagá su privacidad en .+\.)$/
];

// `text` partido después de cada `mark` seguido de un espacio y una mayúscula o «; cada parte
// conserva su signo.
function sentences(text, mark) {
    const out = [];
    let from = 0;
    for (let i = 0; i + 2 < text.length; i++) {
        if (text[i] === mark && text[i + 1] === ' ' && /[A-ZÁÉÍÓÚÑ¿«]/.test(text[i + 2])) {
            out.push(text.slice(from, i + 1));
            from = i + 2;
        }
    }
    out.push(text.slice(from));
    return out;
}

// Una combinación de teclas (`Super + Mayús + Espacio`) para mostrar. En la configuración
// siempre van los nombres en español.
function keys(lang, combo) {
    return combo.split(' + ').map(k => tr(lang, k)).join(' + ');
}
