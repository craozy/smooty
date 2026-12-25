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
                to: DICT[lang][k]
            }));
    }
    return _patterns[lang];
}

// Un mensaje que ya llega armado en español, como los del núcleo. Las partes que cambian (un
// error adentro de otro, por ejemplo) también se traducen, y si vienen varios mensajes juntos,
// cada uno. Lo que no se conoce queda como está.
function message(lang, text) {
    if (!text || !DICT[lang])
        return text;
    const exact = find(lang, text);
    if (exact !== null)
        return exact;
    for (const joint of ['\n', '; ']) {
        if (text.indexOf(joint) >= 0)
            return text.split(joint).map(part => message(lang, part)).join(joint);
    }
    for (const p of patterns(lang)) {
        const m = p.re.exec(text);
        if (m) {
            const args = [];
            p.order.forEach((n, i) => args[n] = message(lang, m[i + 1]));
            return fill(p.to, args);
        }
    }
    // Varias oraciones unidas con espacios (como "Sin motor" del núcleo): primero por los puntos y
    // después por los dos puntos, cuando sigue una mayúscula o «.
    for (const mark of ['.', ':']) {
        const parts = sentences(text, mark);
        if (parts.length > 1)
            return parts.map(part => message(lang, part)).join(' ');
    }
    return text;
}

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
