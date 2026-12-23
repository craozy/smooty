.pragma library

// Configuración: valores por defecto y limpieza de config.json.
var DEF = {
    barra: 'islas', lugar: 'arriba', abrir: 'transforma', rebote: 50, velocidad: 100, redondez: 100,
    alto: 40, separacion: 8, opacidad: 86, blur: 'si', escala: 100, letra: 'Google Sans Flex',
    fuente: 'wallpaper', fondo: 0, fondoPropio: '', semilla: 0, estilo: 'vibrante', modo: 'oscuro', tema: 'jacaranda',
    calma: 'no',
    mods: { izq: ['run', 'tags', 'title'], cen: ['clock'], der: ['mus', 'tray', 'ctl', 'bell', 'set'] },
    fecha: 'si', segundos: 'no', formato: '24', tags: 'formas', cancion: 'si', volnum: 'si',
    espacios: 5,
    // Etapa 2: clima, notificaciones y luz cálida.
    city: '', tapas: 1, dnd: 0, tn: '5', hist: 1, crit: 1, night: 0, warm: 60
};

var MO_KEYS = ['run', 'tags', 'title', 'clock', 'mus', 'sys', 'wea', 'tray', 'lang', 'ctl', 'bell', 'set', 'pow'];
var ZONES = ['izq', 'cen', 'der'];

// Claves numéricas: [mínimo, máximo] de los controles de Ajustes.
var RANGES = {
    rebote: [0, 90], velocidad: [40, 200], redondez: [0, 150], alto: [30, 56],
    separacion: [2, 20], opacidad: [35, 100], escala: [80, 130], espacios: [1, 10],
    warm: [0, 100]
};

// Temas fijos: [nombre, tono, croma].
var TH = {
    grafito: ['Grafito', 270, 0.006],
    ceibo: ['Ceibo', 22, 0.15],
    rio: ['Río', 235, 0.12],
    yerba: ['Yerba', 138, 0.12],
    jacaranda: ['Jacarandá', 302, 0.14]
};

// Claves de texto libre (fondoPropio: ruta de una imagen propia, o vacío; city: ciudad del clima).
var STRINGS = ['fondoPropio', 'city'];

// Claves con opciones fijas.
var ENUMS = {
    barra: ['islas', 'continua'],
    lugar: ['arriba', 'abajo'],
    abrir: ['transforma', 'desprende'],
    blur: ['si', 'no'],
    letra: ['Google Sans Flex', 'Nunito', 'Rubik'],
    fuente: ['wallpaper', 'tema'],
    fondo: [0, 1, 2, 3],
    semilla: [0, 1, 2, 3],
    estilo: ['sobrio', 'vibrante', 'intenso'],
    modo: ['oscuro', 'claro'],
    tema: Object.keys(TH),
    calma: ['si', 'no'],
    fecha: ['si', 'no'],
    segundos: ['si', 'no'],
    formato: ['24', '12'],
    tags: ['formas', 'numeros'],
    cancion: ['si', 'no'],
    volnum: ['si', 'no'],
    tapas: [0, 1],
    dnd: [0, 1],
    tn: ['3', '5', '10'],
    hist: [0, 1],
    crit: [0, 1],
    night: [0, 1]
};

function copy(o) {
    return JSON.parse(JSON.stringify(o));
}

function isObject(o) {
    return o !== null && typeof o === 'object' && !Array.isArray(o);
}

// Módulos conocidos y sin repetir; si no queda ninguno, los de fábrica.
function cleanMods(raw) {
    const m = isObject(raw) ? raw : {}, seen = [], mods = {};
    for (const z of ZONES) {
        mods[z] = (Array.isArray(m[z]) ? m[z] : []).filter(k => {
            if (MO_KEYS.indexOf(k) < 0 || seen.indexOf(k) >= 0)
                return false;
            seen.push(k);
            return true;
        });
    }
    return seen.length ? mods : copy(DEF.mods);
}

// Acepta un objeto o el texto de config.json. Siempre devuelve un objeto nuevo.
function sanitize(raw) {
    if (typeof raw === 'string') {
        try {
            raw = JSON.parse(raw);
        } catch (e) {
            raw = null;
        }
    }
    const c = Object.assign(copy(DEF), isObject(raw) ? raw : {});
    for (const k in RANGES) {
        const [min, max] = RANGES[k], v = c[k];
        c[k] = typeof v === 'number' && isFinite(v) ? Math.min(max, Math.max(min, v)) : DEF[k];
    }
    // La cantidad de espacios y la luz cálida son enteras (el núcleo espera enteros).
    c.espacios = Math.round(c.espacios);
    c.warm = Math.round(c.warm);
    for (const k in ENUMS) {
        if (ENUMS[k].indexOf(c[k]) < 0)
            c[k] = DEF[k];
    }
    for (const k of STRINGS) {
        if (typeof c[k] !== 'string')
            c[k] = DEF[k];
    }
    c.mods = cleanMods(c.mods);
    return c;
}

// Lee el texto de config.json, con los cambios que todavía no se guardaron encima.
// Si no es un objeto JSON queda `roto` y sin `c`: así no se pisa todo con los valores
// por defecto.
function leer(text, cambios) {
    let raw;
    try {
        raw = JSON.parse(text);
    } catch (e) {
        return { roto: true, error: String(e) };
    }
    if (!isObject(raw))
        return { roto: true, error: 'no es un objeto JSON' };
    return { roto: false, c: sanitize(Object.assign(raw, cambios)) };
}
