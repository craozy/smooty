.pragma library
.import "groups.js" as G

// Configuración: valores por defecto y limpieza de config.json.
var DEF = {
    barra: 'islas', costados: 'pestanas', ncolor: 'negro', nancho: 280, lente: 'no', lugar: 'arriba', abrir: 'transforma', rebote: 50, velocidad: 100, redondez: 100,
    alto: 40, separacion: 8, opacidad: 86, blur: 'si', escala: 100, letra: 'Google Sans Flex',
    fuente: 'wallpaper', fondo: 0, fondoPropio: '', semilla: 0, estilo: 'vibrante', modo: 'oscuro', tema: 'jacaranda',
    // La paleta que armó la IA con una descripción (el tema `ia`): [nombre, tono, croma]; vacía, ninguna.
    iaPal: [],
    calma: 'no',
    // Rotación automática de fondos: prendida, cada cuántos minutos ('dia': una vez por día), en
    // qué orden y la hora del último cambio (ms desde 1970; 0: ninguno).
    rotar: 'no', cada: '60', orden: 'azar', rotado: 0,
    // Un fondo distinto por escritorio: espacio → fondo de fábrica por su nombre o ruta de una
    // imagen. Y los fondos de la web marcados con el corazón.
    porEspacio: 'no', fondosEspacio: {}, favoritos: [],
    // Cuándo se pausan los fondos animados: con una ventana en pantalla completa, con cualquier
    // ventana en el espacio o nunca.
    pausaAnimados: 'completa',
    mods: { izq: ['run', 'tags', 'title'], cen: ['clock'], der: ['ia', 'mus', 'tray', 'upd', 'ctl', 'bell', 'set'] },
    // Marcas de que la barra ya tiene el asistente y las actualizaciones (ver `leer`).
    iaMig: 1, t3Mig: 1,
    // Módulos vecinos que comparten isla (ver groups.js) y la línea entre ellos.
    grupos: [], divisor: 'si',
    fecha: 'si', segundos: 'no', formato: '24', tags: 'formas', cancion: 'si', volnum: 'si',
    espacios: 5,
    // Estilo de cada módulo de la barra (Ajustes → Módulos).
    reloj: 'clasico', musica: 'clasico', estado: 'iconos', sistema: 'texto', bateria: 'si',
    lanzador: 'icono', titulo: 'texto', clima: 'clasico', avisos: 'insignia', apagar: 'icono',
    bandeja: 'iconos', idioma: 'texto', ajustes: 'icono',
    // La campanita de las notificaciones se mece cuando llega un aviso.
    campana: 'si',
    // Tanda 3. Actualizaciones: el estilo, si se esconde sin pendientes, cada cuántas horas se
    // revisa (lo lee el núcleo) y si se incluye AUR. Velocidad de internet: el estilo y la unidad.
    // Temporizador: el estilo, los minutos de concentración y de los descansos, los ciclos antes
    // del largo y No molestar mientras te concentrás. Auriculares: cómo se ven en el estado.
    actualiz: 'icono', ocultarAct: 'si', revisar: '6', incAur: 'si',
    trafico: 'ambos', unidad: 'mb',
    tempo: 'anillo', foco: 25, corto: 5, largo: 15, ciclos: 4, pdnd: 'si',
    // No molestar como estaba antes de la concentración que lo prendió (0 o 1); -1: nada que
    // devolver. Se guarda por si la shell se cierra en medio (ver Temporizador).
    pdndAntes: -1,
    auris: 'ambos',
    // Tanda 4. Alt + Tab: el estilo y si muestra solo las ventanas de este escritorio.
    altab: 'vista', atSolo: 'no',
    // Tanda 4. Emojis: escribir o copiar lo elegido y el tono de piel (0, el amarillo; 1 a 5, de
    // claro a oscuro). Modo juego: prenderse solo con un juego en pantalla completa, esconder la
    // barra con uno, las apps que cuentan como juego (app id, además de Steam y gamescope) y la
    // marca con lo de antes mientras está prendido (null: apagado; ver juego.js).
    emoAl: 'escribir', emoTono: 0,
    jAuto: 'no', jBarra: 'si', juegos: [], gmPrev: null,
    // Etapa 2: clima, notificaciones y luz cálida.
    city: '', tapas: 1, dnd: 0, tn: '5', hist: 1, crit: 1, night: 0, warm: 60,
    // Etapa 4: Ajustes.
    motor: 'smooty', carpeta: '', hor: 'manual', mas: 0, ruido: 0, mudas: [],
    lk: '10', so: '12', su: 'nunca',
    nav: '', ter: '', arc: '', ed: '',
    // `sinLinea` ya no tiene efecto (la línea de importación la agrega el núcleo solo): se
    // conserva para no perder lo que tenga un config.json viejo.
    temas: { kitty: 1, gtk: 1, qt: 0, bordes: 1, nvim: 0, zen: 1, prompt: 0 }, sinLinea: [], plantillas: [],
    // Marca de que este config.json ya tiene Zen prendido de fábrica (ver `sanitize`).
    zenDef: 1,
    // Terminal: vacía o 0, lo que diga kitty.conf.
    promptEstilo: 'pildoras', terLetra: '', terTam: 0,
    // Mouse: de fábrica no se toca el cursor.
    cursor: 'sistema', curTema: '', curColor: 'oscuro', curSombra: 1, curTam: 24,
    atajos: {}, teclado: '', generar: '', pantallas: {},
    ses: '', dmw: 1, dmu: 1,
    // El idioma de la shell; `idioma` es el estilo del módulo del teclado.
    lengua: 'auto',
    // Inteligencia artificial: los motores, la privacidad y las funciones. Las claves de API van
    // al llavero del sistema, nunca acá. `modeloNube` vacío: el de fábrica del núcleo.
    ia: {
        motor: 'auto', modeloLocal: 'llama3.2:3b', proveedor: 'anthropic', modeloNube: '',
        privCaptura: 1, privClip: 1, privAvisos: 1, whisper: 'base',
        funciones: { asistente: 1, lanzador: 1, captura: 1, clip: 1, dictado: 1, avisos: 1, crear: 1, paleta: 1, terminal: 1 }
    }
};

// Los proveedores de la nube.
var PROVEEDORES = ['anthropic', 'openai', 'gemini', 'openrouter'];

// Tiempos de Energía: [valor, texto], como `min` del prototipo.
var MIN = [['nunca', 'Nunca'], ['1', '1 minuto'], ['5', '5 minutos'], ['10', '10 minutos'], ['12', '12 minutos'], ['20', '20 minutos'], ['30', '30 minutos'], ['60', '1 hora']];
var MINUTOS = MIN.map(m => m[0]);

var MO_KEYS = ['ia', 'upd', 'net', 'tim', 'run', 'tags', 'title', 'clock', 'mus', 'sys', 'wea', 'tray', 'lang', 'ctl', 'bell', 'set', 'pow'];
var ZONES = ['izq', 'cen', 'der'];

// Claves numéricas: [mínimo, máximo] de los controles de Ajustes.
var RANGES = {
    rebote: [0, 90], velocidad: [40, 200], redondez: [0, 150], alto: [30, 56],
    separacion: [2, 20], opacidad: [35, 100], escala: [80, 130], espacios: [1, 10],
    nancho: [160, 420], warm: [0, 100], terTam: [0, 24], curTam: [16, 64],
    foco: [5, 60], corto: [1, 15], largo: [5, 30], ciclos: [2, 8],
    emoTono: [0, 5]
};

// Temas fijos: [nombre, tono, croma].
var TH = {
    grafito: ['Grafito', 270, 0.006],
    ceibo: ['Ceibo', 22, 0.15],
    rio: ['Río', 235, 0.12],
    yerba: ['Yerba', 138, 0.12],
    jacaranda: ['Jacarandá', 302, 0.14]
};

// Claves de texto libre (fondoPropio: ruta de una imagen propia, o vacío; city: ciudad del clima;
// carpeta: la de fondos, vacía = la de fábrica; nav, ter, arc, ed: apps predeterminadas;
// terLetra: la letra de kitty; curTema: el tema de cursor instalado que se eligió; teclado: distribución XKB; ses: sesión de la pantalla de inicio, vacía = la del compositor).
var STRINGS = ['fondoPropio', 'city', 'carpeta', 'nav', 'ter', 'arc', 'ed', 'teclado', 'ses', 'terLetra', 'curTema'];

// Claves con una hora (ms desde 1970, enteros): lo que no es un número de 0 en adelante es 0.
var TIMES = ['rotado'];

// Claves con opciones fijas.
var ENUMS = {
    zenDef: [1],
    iaMig: [1],
    t3Mig: [1],
    barra: ['islas', 'continua', 'notch'],
    // El notch: lo de los costados, su color y si lleva la cámara y el parlante dibujados.
    costados: ['pestanas', 'sueltos'],
    ncolor: ['negro', 'tema'],
    lente: ['no', 'si'],
    divisor: ['si', 'no'],
    lugar: ['arriba', 'abajo'],
    abrir: ['transforma', 'desprende'],
    blur: ['si', 'no'],
    letra: ['Google Sans Flex', 'Nunito', 'Rubik'],
    fuente: ['wallpaper', 'tema'],
    fondo: [0, 1, 2, 3],
    semilla: [0, 1, 2, 3],
    estilo: ['sobrio', 'vibrante', 'intenso'],
    modo: ['oscuro', 'claro'],
    tema: Object.keys(TH).concat(['ia']),
    calma: ['si', 'no'],
    rotar: ['no', 'si'],
    cada: ['15', '30', '60', '180', 'dia'],
    orden: ['azar', 'orden'],
    porEspacio: ['no', 'si'],
    pausaAnimados: ['completa', 'ventana', 'nunca'],
    fecha: ['si', 'no'],
    segundos: ['si', 'no'],
    formato: ['24', '12'],
    tags: ['formas', 'pildoras', 'numeros', 'rastro'],
    reloj: ['clasico', 'pildora', 'insignia'],
    musica: ['clasico', 'mini', 'ambiente'],
    estado: ['iconos', 'texto', 'anillo'],
    sistema: ['texto', 'anillo', 'onda'],
    bateria: ['si', 'no'],
    lanzador: ['icono', 'texto', 'puntos'],
    titulo: ['texto', 'icono', 'pildora'],
    clima: ['clasico', 'pildora', 'detalle'],
    avisos: ['insignia', 'punto', 'contador'],
    apagar: ['icono', 'acento', 'texto'],
    bandeja: ['iconos', 'recuadros', 'plegada'],
    idioma: ['texto', 'icono', 'pildora'],
    ajustes: ['icono', 'giro', 'texto'],
    campana: ['si', 'no'],
    actualiz: ['icono', 'numero', 'punto'],
    ocultarAct: ['si', 'no'],
    revisar: ['1', '6', '24'],
    incAur: ['si', 'no'],
    trafico: ['ambos', 'bajada', 'grafico'],
    unidad: ['mb', 'mbit'],
    tempo: ['anillo', 'texto', 'pildora'],
    pdnd: ['si', 'no'],
    pdndAntes: [-1, 0, 1],
    auris: ['ambos', 'icono', 'ocultar'],
    altab: ['vista', 'iconos', 'lista'],
    atSolo: ['no', 'si'],
    emoAl: ['escribir', 'copiar'],
    jAuto: ['si', 'no'],
    jBarra: ['si', 'no'],
    cancion: ['si', 'no'],
    volnum: ['si', 'no'],
    tapas: [0, 1],
    dnd: [0, 1],
    tn: ['3', '5', '10'],
    hist: [0, 1],
    crit: [0, 1],
    night: [0, 1],
    motor: ['smooty', 'matugen'],
    hor: ['manual', 'sol'],
    mas: [0, 1],
    ruido: [0, 1],
    lk: MINUTOS,
    so: MINUTOS,
    su: MINUTOS,
    promptEstilo: ['pildoras', 'simple', 'bloques', 'corchetes', 'minimo'],
    cursor: ['sistema', 'smooty', 'tema'],
    curColor: ['oscuro', 'claro', 'acento'],
    curSombra: [0, 1],
    generar: ['', 'si', 'no'],
    dmw: [0, 1],
    dmu: [0, 1],
    lengua: ['auto', 'es', 'en', 'pt']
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

function isText(v) {
    return typeof v === 'string' && v !== '';
}

// Textos no vacíos y sin repetir.
function cleanNames(raw) {
    return (Array.isArray(raw) ? raw : []).filter((v, i, a) => isText(v) && a.indexOf(v) === i);
}

// Las apps de Temas para otras apps, 0 o 1; las que falten, de fábrica.
function cleanTemas(raw) {
    const t = isObject(raw) ? raw : {}, out = {};
    for (const k in DEF.temas)
        out[k] = t[k] === 0 || t[k] === 1 ? t[k] : DEF.temas[k];
    return out;
}

// Atajos cambiados: id de la acción → combinación, de hasta 60 letras.
function cleanAtajos(raw) {
    const out = {};
    if (!isObject(raw))
        return out;
    for (const k of Object.keys(raw)) {
        if (typeof raw[k] === 'string' && raw[k].length <= 60)
            out[k] = raw[k];
    }
    return out;
}

function isScreen(p) {
    return isObject(p) && Number.isInteger(p.w) && p.w > 0 && Number.isInteger(p.h) && p.h > 0 &&
        typeof p.hz === 'number' && isFinite(p.hz) && p.hz > 0 &&
        typeof p.escala === 'number' && p.escala >= 50 && p.escala <= 300 &&
        [0, 90, 180, 270].indexOf(p.rot) >= 0 && ['no', 'juego', 'si'].indexOf(p.vrr) >= 0;
}

// Pantallas guardadas: monitor → {w, h, hz, escala, rot, vrr}.
function cleanPantallas(raw) {
    const out = {};
    if (!isObject(raw))
        return out;
    for (const k of Object.keys(raw)) {
        const p = raw[k];
        if (isScreen(p))
            out[k] = { w: p.w, h: p.h, hz: p.hz, escala: p.escala, rot: p.rot, vrr: p.vrr };
    }
    return out;
}

// Plantillas propias: hasta 20 {entrada, salida}.
function cleanPlantillas(raw) {
    return (Array.isArray(raw) ? raw : [])
        .filter(p => isObject(p) && isText(p.entrada) && isText(p.salida))
        .slice(0, 20)
        .map(p => ({ entrada: p.entrada, salida: p.salida }));
}

// Un nombre de modelo: sin espacios, de hasta 100 letras.
function isModel(v) {
    return typeof v === 'string' && /^[^\s\u0000-\u001f]{1,100}$/.test(v);
}

// La configuración de la IA, clave por clave; lo que no sirve, de fábrica. Lo que no es de la
// lista (una clave de API, por ejemplo) no se guarda.
function cleanIa(raw) {
    const r = isObject(raw) ? raw : {}, d = DEF.ia, f = isObject(r.funciones) ? r.funciones : {};
    const bit = (v, def) => v === 0 || v === 1 ? v : def;
    const proveedor = PROVEEDORES.indexOf(r.proveedor) >= 0 ? r.proveedor : d.proveedor;
    const out = {
        motor: ['auto', 'local', 'nube'].indexOf(r.motor) >= 0 ? r.motor : d.motor,
        modeloLocal: isModel(r.modeloLocal) ? r.modeloLocal : d.modeloLocal,
        proveedor: proveedor,
        modeloNube: isModel(r.modeloNube) ? r.modeloNube : '',
        privCaptura: bit(r.privCaptura, d.privCaptura),
        privClip: bit(r.privClip, d.privClip),
        privAvisos: bit(r.privAvisos, d.privAvisos),
        whisper: ['base', 'small'].indexOf(r.whisper) >= 0 ? r.whisper : d.whisper,
        funciones: {}
    };
    for (const k in d.funciones)
        out.funciones[k] = bit(f[k], d.funciones[k]);
    return out;
}

// La paleta de la IA: [nombre, tono de 0 a 360, croma de 0 a 0,2]; si no, ninguna.
function cleanIaPal(raw) {
    const ok = Array.isArray(raw) && raw.length === 3 && typeof raw[0] === 'string' && raw[0].trim() !== '' &&
        raw[0].length <= 40 && typeof raw[1] === 'number' && raw[1] >= 0 && raw[1] <= 360 &&
        typeof raw[2] === 'number' && raw[2] >= 0 && raw[2] <= .2;
    return ok ? raw.slice() : [];
}

// El fondo de cada espacio: claves de 1 a 99 y rutas o nombres no vacíos.
function cleanFondosEspacio(raw) {
    const out = {};
    if (!isObject(raw))
        return out;
    for (const k of Object.keys(raw)) {
        if (/^[1-9][0-9]?$/.test(k) && isText(raw[k]) && raw[k].length <= 4096)
            out[k] = raw[k];
    }
    return out;
}

function isHttps(v) {
    return typeof v === 'string' && v.length <= 2048 && v.indexOf('https://') === 0;
}

function isFav(f) {
    return isObject(f) && isText(f.source) && /^[a-z]+$/.test(f.source) && isText(f.id) && /^[A-Za-z0-9_-]{1,64}$/.test(f.id) &&
        isText(f.thumb) && f.thumb.length <= 2048 && isHttps(f.full) && Number.isInteger(f.w) && f.w > 0 && Number.isInteger(f.h) && f.h > 0 &&
        ['jpg', 'png', 'webp'].indexOf(f.ext) >= 0;
}

function shortText(v) {
    return typeof v === 'string' ? v.slice(0, 200) : '';
}

// Favoritos de la web: hasta 200 resultados, sin repetir, con lo que hace falta para verlos y
// bajarlos (y el título y lo que se buscó, para filtrarlos). Se bajan solo de https.
function cleanFavoritos(raw) {
    const out = [], seen = {};
    for (const f of Array.isArray(raw) ? raw : []) {
        if (out.length >= 200 || !isFav(f) || seen[f.source + ':' + f.id])
            continue;
        seen[f.source + ':' + f.id] = true;
        out.push({ source: f.source, id: f.id, title: shortText(f.title), query: shortText(f.query), thumb: f.thumb, full: f.full, w: f.w, h: f.h, ext: f.ext });
    }
    return out;
}

// La marca del modo juego (ver juego.js): lo de antes, clave por clave; lo que no sirve no se
// guarda. null: el modo juego está apagado.
function cleanGmPrev(raw) {
    if (!isObject(raw))
        return null;
    const out = { auto: raw.auto === 1 ? 1 : 0 };
    if (raw.dnd === 0 || raw.dnd === 1)
        out.dnd = raw.dnd;
    for (const k of ['blur', 'calma']) {
        if (raw[k] === 'si' || raw[k] === 'no')
            out[k] = raw[k];
    }
    if (['power-saver', 'balanced', 'performance'].indexOf(raw.perfil) >= 0)
        out.perfil = raw.perfil;
    if (isObject(raw.vrr)) {
        const vrr = {};
        for (const k of Object.keys(raw.vrr)) {
            if (k !== '' && ['no', 'juego', 'si'].indexOf(raw.vrr[k]) >= 0)
                vrr[k] = raw.vrr[k];
        }
        out.vrr = vrr;
    }
    return out;
}

// Claves compuestas → su limpieza. Lo inválido se descarta.
var COMPOUND = {
    mudas: cleanNames,
    sinLinea: cleanNames,
    temas: cleanTemas,
    atajos: cleanAtajos,
    pantallas: cleanPantallas,
    plantillas: cleanPlantillas,
    ia: cleanIa,
    iaPal: cleanIaPal,
    fondosEspacio: cleanFondosEspacio,
    favoritos: cleanFavoritos,
    juegos: cleanNames,
    gmPrev: cleanGmPrev
};

// Acepta un objeto o el texto de config.json. Siempre devuelve un objeto nuevo.
function sanitize(raw) {
    if (typeof raw === 'string') {
        try {
            raw = JSON.parse(raw);
        } catch (e) {
            raw = null;
        }
    }
    // Un config.json de antes de que Zen viniera prendido: se prende una vez.
    const zenOld = isObject(raw) && raw.zenDef !== 1;
    const c = Object.assign(copy(DEF), isObject(raw) ? raw : {});
    for (const k in RANGES) {
        const [min, max] = RANGES[k], v = c[k];
        c[k] = typeof v === 'number' && isFinite(v) ? Math.min(max, Math.max(min, v)) : DEF[k];
    }
    // La cantidad de espacios y la luz cálida son enteras (el núcleo espera enteros).
    c.espacios = Math.round(c.espacios);
    c.warm = Math.round(c.warm);
    c.curTam = Math.round(c.curTam);
    // Los minutos y los ciclos del Pomodoro, también.
    for (const k of ['foco', 'corto', 'largo', 'ciclos'])
        c[k] = Math.round(c[k]);
    // El tono de piel es uno de los seis.
    c.emoTono = Math.round(c.emoTono);
    // El tamaño de la terminal también; 0 es sin elegir, y con menos de 7 no se lee.
    c.terTam = c.terTam > 0 ? Math.max(7, Math.round(c.terTam)) : 0;
    for (const k in ENUMS) {
        if (ENUMS[k].indexOf(c[k]) < 0)
            c[k] = DEF[k];
    }
    for (const k of STRINGS) {
        if (typeof c[k] !== 'string')
            c[k] = DEF[k];
    }
    for (const k of TIMES)
        c[k] = typeof c[k] === 'number' && isFinite(c[k]) && c[k] >= 0 ? Math.round(c[k]) : DEF[k];
    for (const k in COMPOUND)
        c[k] = COMPOUND[k](c[k]);
    if (zenOld)
        c.temas.zen = 1;
    c.mods = cleanMods(c.mods);
    // Después de cada cambio, los grupos se rehacen desde el orden de las zonas.
    c.grupos = G.normalize(c.grupos, c.mods);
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
    // Los temas que eligió la persona antes de leer ganan: la migración de Zen no los toca.
    if (isObject(cambios) && 'temas' in cambios)
        raw.zenDef = 1;
    // Un config.json de antes del asistente: se suma una vez al principio de la derecha (si no
    // estaba ya en la barra). Los módulos que la persona cambió antes de leer ganan.
    const migrado = raw.iaMig !== 1;
    if (migrado && !(isObject(cambios) && 'mods' in cambios) && isObject(raw.mods)) {
        const m = raw.mods, enBarra = ZONES.some(z => Array.isArray(m[z]) && m[z].indexOf('ia') >= 0);
        if (!enBarra)
            raw.mods = Object.assign({}, m, { der: ['ia'].concat(Array.isArray(m.der) ? m.der : []) });
    }
    raw.iaMig = 1;
    // Tanda 3: las actualizaciones se suman una vez a la derecha, antes del estado o de la isla
    // que comparte (o al final, sin él), como `t3Mig` del prototipo.
    const t3 = raw.t3Mig !== 1;
    if (t3 && !(isObject(cambios) && 'mods' in cambios) && isObject(raw.mods)) {
        const m = raw.mods, enBarra = ZONES.some(z => Array.isArray(m[z]) && m[z].indexOf('upd') >= 0);
        if (!enBarra) {
            const der = Array.isArray(m.der) ? m.der.slice() : [], g = G.groupOf(raw.grupos, 'ctl');
            const i = der.indexOf(g >= 0 ? raw.grupos[g][0] : 'ctl');
            der.splice(i < 0 ? der.length : i, 0, 'upd');
            raw.mods = Object.assign({}, m, { der: der });
        }
    }
    raw.t3Mig = 1;
    // `migrado`: hay que guardar ya las marcas, para que no se vuelva a sumar.
    return { roto: false, c: sanitize(Object.assign(raw, cambios)), migrado: migrado || t3 };
}
