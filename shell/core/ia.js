.pragma library
.import "../panels/tools.js" as T
.import "../panels/launcher.js" as L
.import "../bar/bar.js" as B
.import "../i18n/i18n.js" as I

// Inteligencia artificial en la shell, como `AIS`, `eng`, `aiIntent` y `aiSend` del prototipo:
// los motores, las reglas en castellano que entienden las órdenes comunes sin modelo, el
// esquema de las acciones que puede pedir el modelo y quién las hace (con Deshacer).
//
// El asistente nunca corre comandos libres: solo las acciones de `ACCIONES`, con sus datos
// revisados por `validate`. Apagar y armar el escritorio piden confirmación (`needsConfirm`).

// Modelos locales sugeridos: [nombre en Ollama, nombre, lo que ocupa, memoria que usa].
var LM = [
    ['llama3.2:3b', 'Llama 3.2 3B', '2 GB', '4 GB'],
    ['gemma3:4b', 'Gemma 3 4B', '3,3 GB', '6 GB'],
    ['qwen2.5:7b', 'Qwen 2.5 7B', '4,7 GB', '8 GB']
];

// Proveedores de la nube: clave → [nombre, cómo empieza la clave, [[modelo, nombre]]]. Los ids son
// los del núcleo (`core/src/ai`); el primero de cada uno es su modelo de fábrica, el que usa con
// `modeloNube` vacío.
var PROV = {
    anthropic: ['Anthropic Claude', 'sk-ant-…', [['claude-sonnet-5-6', 'Claude Sonnet 5.6'], ['claude-opus-5-6', 'Claude Opus 5.6'], ['claude-haiku-5-5', 'Claude Haiku 5.5']]],
    openai: ['OpenAI', 'sk-…', [['gpt-6.2-sol', 'GPT-6.2 Sol']]],
    gemini: ['Google Gemini', 'AIza…', [['gemini-4-neon', 'Gemini 4 Neon']]],
    openrouter: ['OpenRouter', 'sk-or-…', [['anthropic/claude-sonnet-5.6', 'Claude Sonnet 5.6'], ['openai/gpt-6.2-sol', 'GPT-6.2 Sol'], ['google/gemini-4-neon', 'Gemini 4 Neon'], ['openrouter/auto', 'El que elija OpenRouter']]]
};
var PROVIDERS = Object.keys(PROV);

var MOTORES = [['local', 'Local'], ['nube', 'Nube'], ['auto', 'Automático']];
var WHISPER = [['base', 'base, rápido'], ['small', 'small, más preciso']];

// Ajustes → Funciones: [clave de `ia.funciones`, nombre, descripción, ícono].
var FUNCS = [
    ['asistente', 'Asistente en la isla', 'Super + A abre el chat; puede cambiar ajustes y abrir apps', 'forum'],
    ['lanzador', 'Lanzador que entiende frases', '«Apagá en 30 minutos», «fondos con montañas»', 'apps'],
    ['captura', 'Preguntar sobre la pantalla', 'Un botón más después de capturar un área', 'screenshot_region'],
    ['clip', 'Acciones en el portapapeles', 'Traducir, resumir, corregir y más formal', 'content_paste'],
    ['dictado', 'Dictado', 'Tocá Super + H, hablá y volvé a tocar; siempre local', 'mic'],
    ['avisos', 'Resumen de avisos', 'Aparece con tres avisos o más', 'notifications'],
    ['crear', 'Fondos generados', 'Pestaña Crear en Apariencia → Fondo', 'wallpaper'],
    ['paleta', 'Paleta por descripción', 'En Apariencia → Color', 'palette'],
    ['terminal', 'Ayuda en la terminal', 'Escribí ? y lo que querés hacer', 'terminal']
];

// Las funciones que nombran su combinación en la descripción: la de fábrica. La acción de Atajos
// se llama como la función.
var FUNC_KEYS = { asistente: 'Super + A', dictado: 'Super + H' };

// La descripción de la función `f` (una fila de `FUNCS`), traducida con `t`, con la combinación
// que tiene ahora en Atajos (`rows`: [{id, keys}]); sin saberla, la de fábrica. `keys` muestra una
// combinación con los nombres de las teclas del idioma.
function funcDesc(f, rows, t, keys) {
    const show = keys || (k => k), text = tr0(t)(f[2]), def = FUNC_KEYS[f[0]];
    const r = def ? (rows || []).find(x => x.id === f[0]) : null;
    return r && r.keys ? text.split(show(def)).join(show(r.keys)) : text;
}

// Ajustes → Nunca mandar a la nube: [clave de `ia`, nombre, descripción, ícono, nombre del interruptor].
var PRIV = [
    ['privCaptura', 'Capturas de pantalla', 'Preguntar sobre la pantalla usa el motor local', 'screenshot_region', 'Capturas: solo local'],
    ['privClip', 'Portapapeles', 'Traducir, resumir y corregir usan el motor local', 'content_paste', 'Portapapeles: solo local'],
    ['privAvisos', 'Notificaciones', 'El resumen de avisos usa el motor local', 'notifications', 'Notificaciones: solo local']
];

// "Así queda repartido": [ícono, qué, tipo de pedido para `engine`].
var ROUTE = [
    ['bolt', 'Rápido: comandos y preguntas cortas', 'rapido'],
    ['description', 'Pesado: textos largos y explicaciones', 'pesado'],
    ['wallpaper', 'Crear fondos', 'gen'],
    ['lock', 'Capturas, portapapeles y avisos', 'clip'],
    ['mic', 'Dictado', 'dict']
];

// Sugerencias del chat vacío.
var SUG = ['Poné el modo claro', 'Bajá el brillo al 40', 'Abrí Zen en el escritorio 2', 'Cambiá el fondo', 'Armame el escritorio para programar', '¿Qué es Wayland?', 'Resumime los avisos', 'Apagá en 30 minutos'];

// Cuántos mensajes de la conversación van al modelo, como mucho.
var HISTORY = 12;

function tr0(t) {
    return t || I.es;
}

function motorText(motor, t) {
    return tr0(t)(({ local: 'Motor local', nube: 'Motor en la nube', auto: 'Automático: local y nube' })[motor] || 'Automático: local y nube');
}

function motorDesc(motor, provider, t) {
    const tr = tr0(t);
    if (motor === 'local')
        return tr('Todo corre en tu equipo con Ollama: no sale nada y no cuesta nada. Lo largo tarda más.');
    if (motor === 'nube')
        return tr('Todo va a {0}: más capaz y rápido en lo pesado. Lo marcado en Privacidad sigue siendo local.', provider);
    return tr('Lo rápido y lo privado va al motor local; lo pesado, como textos largos o crear fondos, va a la nube.');
}

function providerName(p) {
    return (PROV[p] || PROV.anthropic)[0];
}

// El nombre del modelo local o de la nube que eligió la persona.
function localName(model) {
    const m = LM.find(x => x[0] === model);
    return m ? m[1] : model;
}

// El modelo de la nube que se usa: el elegido, o el de fábrica del proveedor si está vacío.
function cloudModel(ia) {
    return ia.modeloNube || (PROV[ia.proveedor] || PROV.anthropic)[2][0][0];
}

// Lo que se guarda al elegir `model` del proveedor `p`: vacío si es el de fábrica.
function storedModel(p, model) {
    return (PROV[p] || PROV.anthropic)[2][0][0] === model ? '' : model;
}

function cloudName(ia) {
    const id = cloudModel(ia), m = (PROV[ia.proveedor] || PROV.anthropic)[2].find(x => x[0] === id);
    return m ? m[1] : id;
}

// Lo que va al lado de la etiqueta del motor que contestó (`e`: 'local', 'nube', 'reglas' si lo
// entendió la shell sin modelo, o 'none').
function engineName(e, ia, t) {
    const tr = tr0(t);
    if (e === 'local')
        return tr('{0}, en tu equipo', localName(ia.modeloLocal));
    if (e === 'nube')
        return cloudName(ia);
    return e === 'reglas' ? tr('En tu equipo, sin modelo') : '';
}

// Si `model` corre en la nube de Ollama (`:cloud`, `-cloud`): nunca cuenta como el motor local,
// como en el núcleo.
function isCloudModel(model) {
    const m = String(model || '').trim().toLowerCase(), i = m.indexOf(':');
    const name = i < 0 ? m : m.slice(0, i), tag = i < 0 ? '' : m.slice(i + 1);
    return tag === 'cloud' || tag.endsWith('-cloud') || name.endsWith('-cloud');
}

// Qué motor respondería un pedido de tipo `kind`, como `eng` del prototipo. `st` es el último
// `ai_status` del núcleo. Lo marcado como privado queda local aunque no haya. Un motor elegido a
// mano (Local o Nube) es el único: si no está, ninguno. En Automático lo rápido va al local y lo
// pesado a la nube, y si ese no está, el otro. 'none': ninguno.
function engine(kind, ia, st) {
    const s = st || {}, local = s.ollama === 'ok' && !isCloudModel(ia.modeloLocal), nube = s.cloud === 'ok';
    if (kind === 'dict' || kind === 'dictado')
        return 'local';
    const priv = { captura: 'privCaptura', clip: 'privClip', avisos: 'privAvisos' }[kind];
    if (priv && ia[priv] === 1)
        return local ? 'local' : 'none';
    // Crear fondos: solo en la nube, con un proveedor que haga imágenes.
    if (kind === 'gen')
        return ia.motor !== 'local' && nube && s.images ? 'nube' : 'none';
    if (ia.motor === 'local')
        return local ? 'local' : 'none';
    if (ia.motor === 'nube')
        return nube ? 'nube' : 'none';
    const e = kind === 'pesado' || kind === 'captura' ? 'nube' : 'local';
    if (e === 'nube')
        return nube ? 'nube' : local ? 'local' : 'none';
    return local ? 'local' : nube ? 'nube' : 'none';
}

// El tipo de una pregunta del chat, para mostrar qué motor la contestaría (el núcleo decide).
function kind(text) {
    const n = T.nrm(text);
    if (/aviso|notific/.test(n))
        return 'avisos';
    return /explic|escrib|redact|resum|traduc|compar|codigo|por que|analiz|mail|correo/.test(n) || text.length > 80 ? 'pesado' : 'rapido';
}

// ---------- acciones ----------

// Las acciones que el asistente sabe hacer, con sus datos. Es lo único que se le acepta al modelo.
var ACCIONES = ['modo', 'brillo', 'volumen', 'no_molestar', 'luz_calida', 'fondo', 'buscar_fondos', 'abrir', 'apagar', 'cancelar_apagado', 'escritorio'];

// El esquema para el modelo, una acción por línea.
var ESQUEMA = [
    '{"accion":"modo","valor":"claro"|"oscuro"}',
    '{"accion":"brillo","valor":<5 a 100>}',
    '{"accion":"volumen","valor":<0 a 100>}',
    '{"accion":"no_molestar","valor":true|false}',
    '{"accion":"luz_calida","valor":true|false}',
    '{"accion":"fondo"} (pone el fondo siguiente)',
    '{"accion":"buscar_fondos","texto":"<qué buscar>"}',
    '{"accion":"abrir","app":"<nombre de la app>","espacio":<1 a 10, opcional>}',
    '{"accion":"apagar","minutos":<1 a 1440>}',
    '{"accion":"cancelar_apagado"}',
    '{"accion":"escritorio"} (abre editor, terminal y navegador juntos para programar)'
];

// Lo que se le dice al modelo en el chat.
function systemPrompt() {
    return 'Sos el asistente de Smooty, la shell de este escritorio Linux (Wayland). Respondé en castellano rioplatense, ' +
        'corto y claro, en texto plano. Si te piden algo de esta lista, respondé solo con el objeto JSON de la acción, sin ' +
        'nada más:\n' + ESQUEMA.join('\n') + '\nNo hay otras acciones: para cualquier otra cosa contestá con texto. ' +
        'Nunca digas que corriste un comando.';
}

function isInt(v, a, b) {
    return typeof v === 'number' && isFinite(v) && Math.round(v) >= a && Math.round(v) <= b;
}

function clamp(v, a, b) {
    return Math.min(b, Math.max(a, v));
}

// Un texto corto de una línea, o null.
function shortText(v, max) {
    if (typeof v !== 'string')
        return null;
    const s = v.trim();
    return s && s.length <= max && !/[\u0000-\u001f\u007f]/.test(s) ? s : null;
}

// La acción `o` con solo sus datos conocidos y en rango; null si no es una de la lista.
function validate(o) {
    if (!o || typeof o !== 'object' || Array.isArray(o) || typeof o.accion !== 'string' || ACCIONES.indexOf(o.accion) < 0)
        return null;
    const a = o.accion;
    switch (a) {
    case 'modo':
        return o.valor === 'claro' || o.valor === 'oscuro' ? { accion: a, valor: o.valor } : null;
    case 'brillo':
    case 'volumen':
        if (typeof o.valor !== 'number' || !isFinite(o.valor))
            return null;
        return { accion: a, valor: clamp(Math.round(o.valor), a === 'brillo' ? 5 : 0, 100) };
    case 'no_molestar':
    case 'luz_calida':
        return typeof o.valor === 'boolean' ? { accion: a, valor: o.valor } : null;
    case 'buscar_fondos': {
        const t = shortText(o.texto, 100);
        return t ? { accion: a, texto: t } : null;
    }
    case 'abrir': {
        const app = shortText(o.app, 60);
        if (!app)
            return null;
        const r = { accion: a, app: app };
        if (isInt(o.espacio, 1, 10))
            r.espacio = Math.round(o.espacio);
        return r;
    }
    case 'apagar':
        return isInt(o.minutos, 1, 1440) ? { accion: a, minutos: Math.round(o.minutos) } : null;
    default:
        return { accion: a };
    }
}

// El objeto JSON que empieza en `text[i]` (una `{`), como texto, o '' si no cierra.
function objectAt(text, i) {
    let depth = 0, str = false, esc = false;
    for (let j = i; j < text.length; j++) {
        const c = text[j];
        if (str) {
            if (esc)
                esc = false;
            else if (c === '\\')
                esc = true;
            else if (c === '"')
                str = false;
        } else if (c === '"') {
            str = true;
        } else if (c === '{') {
            depth++;
        } else if (c === '}' && --depth === 0) {
            return text.slice(i, j + 1);
        }
    }
    return '';
}

// La respuesta del modelo: si trae un objeto JSON con "accion" (solo, en un bloque ``` o con
// texto alrededor; el primero), {action} con la acción revisada, o null si no es una de la
// lista. Si no, null: la respuesta es el texto, tal cual.
function fromModel(text) {
    const s = String(text || '');
    for (let i = s.indexOf('{'); i >= 0; i = s.indexOf('{', i + 1)) {
        const part = objectAt(s, i);
        if (!part)
            continue;
        let o;
        try {
            o = JSON.parse(part);
        } catch (e) {
            continue;
        }
        if (o && typeof o === 'object' && !Array.isArray(o) && Object.prototype.hasOwnProperty.call(o, 'accion'))
            return { action: validate(o) };
    }
    return null;
}

// Las apps que se reconocen sin modelo: [cómo se nombran, nombre]. Las palabras de rol abren
// la app predeterminada (`ROLES`).
var APPS = [
    ['zen', 'Zen'], ['firefox|navegador|browser|chromium', 'Navegador'], ['terminal|kitty|consola', 'Terminal'],
    ['archivos|thunar|carpeta', 'Archivos'], ['codigo|zed|editor', 'Código'], ['steam|juego', 'Juegos'],
    ['discord|chat', 'Chat'], ['spotify|musica', 'Música'], ['gimp|imagen', 'Imágenes'], ['blender', 'Modelado 3D'],
    ['obs|grabador', 'Grabador'], ['calculadora|qalc', 'Calculadora'], ['btop|monitor', 'Monitor del sistema']
];
// Palabras comunes → la app que buscan.
var WORDS = {
    browser: 'navegador', consola: 'terminal', carpeta: 'archivos', codigo: 'editor', juego: 'steam', chat: 'discord',
    musica: 'spotify', imagen: 'gimp', grabador: 'obs', monitor: 'btop', calculadora: 'qalc'
};
// Las palabras que abren la app predeterminada de Ajustes → Apps.
var ROLES = { navegador: 'nav', terminal: 'ter', archivos: 'arc', editor: 'ed' };

function cap(s) {
    return s.charAt(0).toUpperCase() + s.slice(1);
}

// Las órdenes comunes, en castellano, como `aiIntent` del prototipo: la acción, o null para que
// conteste el modelo. `ctx` tiene el brillo y el volumen de ahora (para "subí"/"bajá").
function intent(text, ctx) {
    const s = String(text || '').trim(), n = T.nrm(s), N = n.match(/\d{1,3}/), num = N ? +N[0] : null;
    // Las preguntas ("¿cómo bajo el brillo?", "explicame…") las contesta el modelo.
    if (s[0] === '¿' || /^(como|que|cual|cuales|cuanto|cuando|donde|quien|por que|porque|explica\w*|decime|sabes)\b/.test(n))
        return null;
    const off = /desactiv|apaga|saca|quita|sin /.test(n);
    const wm = s.match(/^(?:busc\S*\s+)?(?:fondos?|wallpapers?)\s+(?:con|de)\s+(.+)$/i);
    if (wm)
        return validate({ accion: 'buscar_fondos', texto: wm[1] });
    if (/\b(modo|tema) claro\b|\bpone(lo|la)? (en )?claro\b/.test(n))
        return { accion: 'modo', valor: 'claro' };
    if (/\b(modo|tema) oscuro\b|\bpone(lo|la)? (en )?oscuro\b/.test(n))
        return { accion: 'modo', valor: 'oscuro' };
    for (const [k, w] of [['brillo', 'brillo'], ['volumen', 'volumen']]) {
        if (new RegExp('\\b' + w + '\\b').test(n) && (num !== null || /baj|sub|menos|mas/.test(n))) {
            // Solo los verbos: "bajo" o "alto" pueden ser adjetivos ("el brillo está bajo").
            const sube = /\b(subi|subile|subilo|subila|subime|sube|subir|aumenta|aumentale|aumentalo|aumentame|aumentar)\b/.test(n);
            const baja = /\b(baja|bajale|bajalo|bajala|bajame|bajar)\b/.test(n);
            const pone = /\b(pone|ponelo|ponela|poneme|ponele|ponga|deja|dejalo|dejala|dejame|dejale)\b/.test(n);
            const now = ctx && typeof ctx[k] === 'number' ? ctx[k] : 50, down = baja || /\bmenos\b/.test(n);
            // "a un 30" y "al 30" son a cuánto; "en un 40", cuánto más o menos con subir, bajar o
            // aumentar y a cuánto con poner o dejar (que ganan) o sin esos verbos; "un 10" solo,
            // cuánto más o menos.
            const absoluto = /\b(a|al) un \d/.test(n) || /\ben un \d/.test(n) && (pone || !sube && !baja);
            const un = absoluto ? null : n.match(/\bun (\d{1,3})\b/);
            const valor = un ? now + (down ? -1 : 1) * +un[1] : num !== null ? num : now + (down ? -20 : 20);
            return validate({ accion: k, valor: valor });
        }
    }
    if (/no molestar/.test(n))
        return { accion: 'no_molestar', valor: !off };
    if (/luz calida/.test(n))
        return { accion: 'luz_calida', valor: !off };
    if (/\bfondo\b/.test(n) && /cambia|otro|siguiente|nuevo|pone/.test(n))
        return { accion: 'fondo' };
    if (/escritorio para (programar|codear|trabajar)|arma(me)? el escritorio|ordena(me)? (las )?ventanas/.test(n))
        return { accion: 'escritorio' };
    if (/cancela.*apag/.test(n))
        return { accion: 'cancelar_apagado' };
    const sm = n.match(/(\d+)\s*(h|hs|horas?|min|minutos?)\b/);
    if (/\bapag/.test(n) && sm) {
        const min = +sm[1] * (/^h/.test(sm[2]) ? 60 : 1);
        return validate({ accion: 'apagar', minutos: min });
    }
    const om = n.match(/^(abri|abre|abrir|abrime|lanza|ejecuta|inicia|pone)\s+(.+)/);
    if (om) {
        for (const [names] of APPS) {
            const m = om[2].match(new RegExp('\\b(' + names + ')'));
            if (!m)
                continue;
            const r = { accion: 'abrir', app: WORDS[m[1]] || m[1] };
            const ws = om[2].match(/(escritorio|espacio)\s*(\d+)/);
            if (ws && isInt(+ws[2], 1, 10))
                r.espacio = +ws[2];
            return r;
        }
    }
    return null;
}

// El nombre de una app de la acción `abrir`, como lo muestra el prototipo.
function appLabel(app) {
    const n = T.nrm(app), a = APPS.find(x => new RegExp('^(' + x[0] + ')$').test(n));
    return a ? a[1] : cap(app);
}

// La hora `d` como la muestra el reloj.
function hhmm(d, formato, t) {
    return B.clock(d, { formato: formato, segundos: 'no', fecha: 'no' }, t).time;
}

function inTime(min, t) {
    const tr = tr0(t);
    return min < 60 ? tr('{0} minutos', min) : tr('{0} h', L.fmt(Math.round(min / 6) / 10, t));
}

function needsConfirm(a) {
    return a.accion === 'apagar' || a.accion === 'escritorio';
}

// Cómo se ve la acción `a`: `l` la fila del lanzador, `i` su ícono; las que piden confirmación
// traen `ask` (lo que dice el asistente), `conf` (la tarjeta) y `ok` (el botón). `direct`: el
// lanzador la hace sin pasar por el asistente. `c`: {now, formato, libre (espacio para armar)}.
function describe(a, c, t) {
    const tr = tr0(t), cx = c || {};
    const out = { l: '', i: '', conf: '', ok: '', ask: '', direct: false };
    switch (a.accion) {
    case 'modo':
        return Object.assign(out, a.valor === 'claro' ? { l: tr('Poner el modo claro'), i: 'light_mode' } : { l: tr('Poner el modo oscuro'), i: 'dark_mode' });
    case 'brillo':
        return Object.assign(out, { l: tr('Brillo al {0} %', a.valor), i: 'brightness_6' });
    case 'volumen':
        return Object.assign(out, { l: tr('Volumen al {0} %', a.valor), i: 'volume_up' });
    case 'no_molestar':
        return Object.assign(out, { l: tr(a.valor ? 'Activar No molestar' : 'Desactivar No molestar'), i: 'do_not_disturb_on' });
    case 'luz_calida':
        return Object.assign(out, { l: tr(a.valor ? 'Prender la luz cálida' : 'Apagar la luz cálida'), i: 'nightlight' });
    case 'fondo':
        return Object.assign(out, { l: tr('Cambiar el fondo'), i: 'wallpaper' });
    case 'buscar_fondos':
        return Object.assign(out, { l: tr('Buscar fondos: {0}', a.texto), i: 'travel_explore', direct: true });
    case 'abrir':
        return Object.assign(out, {
            l: a.espacio ? tr('Abrir {0} en el escritorio {1}', tr(appLabel(a.app)), a.espacio) : tr('Abrir {0}', tr(appLabel(a.app))),
            i: 'open_in_new'
        });
    case 'cancelar_apagado':
        return Object.assign(out, { l: tr('Cancelar el apagado'), i: 'schedule' });
    case 'apagar': {
        const at = hhmm(new Date((cx.now || new Date()).getTime() + a.minutos * 60000), cx.formato || '24', t);
        return Object.assign(out, {
            l: tr('Apagar en {0}', inTime(a.minutos, t)), i: 'power_settings_new', ok: tr('Programar'),
            ask: tr('Necesito que lo confirmes: el equipo se apagaría a las {0}.', at),
            conf: tr('Apagar a las {0}, en {1}', at, inTime(a.minutos, t))
        });
    }
    case 'escritorio':
        return Object.assign(out, {
            l: tr('Armar el escritorio para programar'), i: 'dashboard', ok: tr('Armar'),
            ask: tr('Puedo abrirte Código, Terminal y Navegador juntos en un espacio.'),
            conf: tr('Código, Terminal y Navegador en el espacio {0}', cx.libre || 1)
        });
    default:
        return out;
    }
}

// La fila del lanzador para la acción: qué dice a la derecha.
function rowNote(d, t) {
    const tr = tr0(t);
    return d.direct ? tr('Fondos de la web') : d.conf ? tr('Pide confirmación') : tr('Lo hace el asistente');
}

// Hace la acción `a` con `env` (lo que la shell sabe hacer; ver Ia.qml). Devuelve `t` (lo que
// dice "Hecho: …"; vacío si no se pudo), `say` (lo que contesta el asistente) y `undo` (una
// función que lo vuelve atrás, o null).
function execute(a, env, t) {
    const tr = tr0(t);
    const done = (tt, say, undo) => ({ t: tt, say: say, undo: undo || null });
    switch (a.accion) {
    case 'modo': {
        const prev = env.get('modo');
        env.set({ modo: a.valor });
        return done(tr(a.valor === 'claro' ? 'modo claro' : 'modo oscuro'),
            tr(a.valor === 'claro' ? 'Listo, puse el modo claro. Los colores siguen saliendo del fondo.' : 'Listo, volví al modo oscuro.'),
            () => env.set({ modo: prev }));
    }
    case 'brillo': {
        const prev = env.brightness();
        if (prev < 0)
            return done('', tr('No encontré un brillo que se pueda cambiar en esta pantalla.'));
        env.setBrightness(a.valor);
        return done(tr('brillo al {0} %', a.valor),
            tr(a.valor < prev ? 'Bajé el brillo del monitor al {0} %.' : 'Subí el brillo del monitor al {0} %.', a.valor),
            () => env.setBrightness(prev));
    }
    case 'volumen': {
        const prev = env.volume();
        if (prev < 0)
            return done('', tr('No encontré una salida de audio.'));
        env.setVolume(a.valor);
        return done(tr('volumen al {0} %', a.valor),
            tr(a.valor < prev ? 'Bajé el volumen al {0} %.' : 'Subí el volumen al {0} %.', a.valor),
            () => env.setVolume(prev));
    }
    case 'no_molestar': {
        const prev = env.getDnd();
        env.setDnd(a.valor);
        return done(tr(a.valor ? 'No molestar activado' : 'No molestar desactivado'),
            tr(a.valor ? 'Activé No molestar: los avisos se guardan sin mostrarse.' : 'Desactivé No molestar.'),
            () => env.setDnd(prev));
    }
    case 'luz_calida': {
        const prev = env.get('night');
        env.set({ night: a.valor ? 1 : 0 });
        return done(tr(a.valor ? 'luz cálida prendida' : 'luz cálida apagada'),
            tr(a.valor ? 'Prendí la luz cálida: menos azul para la noche.' : 'Apagué la luz cálida.'),
            () => env.set({ night: prev }));
    }
    case 'fondo': {
        const r = env.nextWall();
        if (!r)
            return done('', tr('No tengo otro fondo para poner.'));
        return done(tr('fondo nuevo'), tr('Puse «{0}». Los colores de la shell ya siguen al fondo nuevo.', r.name), r.undo);
    }
    case 'buscar_fondos':
        env.webSearch(a.texto);
        return done(tr('búsqueda de fondos'), tr('Abrí Fondos → Web con «{0}».', a.texto));
    case 'abrir': {
        const r = env.open(a.app, a.espacio || 0);
        if (!r)
            return done('', tr('No encontré «{0}» entre tus apps.', a.app));
        return done(tr('{0} en el escritorio {1}', r.name, r.ws),
            tr(r.moved ? 'Abrí {0} en el escritorio {1} y te llevé ahí.' : 'Abrí {0} en el escritorio {1}.', r.name, r.ws));
    }
    case 'apagar': {
        const at = hhmm(new Date(env.now().getTime() + a.minutos * 60000), env.formato(), t);
        const undo = env.shutdown(a.minutos);
        return done(tr('apagado a las {0}', at), tr('Listo: el equipo se apaga a las {0}.', at), undo);
    }
    case 'cancelar_apagado': {
        const undo = env.cancelShutdown();
        return undo ? done(tr('apagado cancelado'), tr('Listo, no se apaga.'), undo)
            : done(tr('no había apagado programado'), tr('No había ningún apagado programado.'));
    }
    case 'escritorio': {
        const ws = env.desk();
        return done(tr('escritorio para programar'), tr('Abrí Código, Terminal y Navegador en el espacio {0}.', ws));
    }
    default:
        return done('', tr('No sé hacer eso todavía.'));
    }
}

// ---------- la conversación ----------

// Los mensajes del chat (`{r: 'yo'|'ia', t, st, out}`) como los pide `ai_ask`: los últimos
// `HISTORY`, empezando por uno de la persona, sin las respuestas que todavía no terminaron.
function history(msgs) {
    const out = [];
    for (const m of msgs) {
        if (m.r === 'yo')
            out.push(m.img ? { role: 'user', text: m.t, image: m.img } : { role: 'user', text: m.t });
        else if (m.st === 'done' && m.out)
            out.push({ role: 'assistant', text: m.out });
    }
    let h = out.slice(-HISTORY);
    while (h.length && h[0].role !== 'user')
        h = h.slice(1);
    return h;
}

// Las sugerencias que se ven (en español: se traducen al mostrarlas y se mandan traducidas): sin
// las ya pedidas, ninguna mientras se contesta.
function suggestions(msgs, t) {
    const tr = tr0(t);
    if (msgs.some(m => m.st && m.st !== 'done'))
        return [];
    const used = msgs.filter(m => m.r === 'yo').map(m => T.nrm(m.t));
    return SUG.filter(s => used.indexOf(T.nrm(tr(s))) < 0).slice(0, msgs.length ? 3 : 6);
}

// Lo que hay que pegar en una terminal para tener el motor local.
function ollamaCommands(model, ollama) {
    const lines = ['sudo systemctl enable --now ollama', 'ollama pull ' + model];
    return (ollama === 'sin_ollama' ? ['sudo pacman -S ollama'].concat(lines) : lines).join('\n');
}

// La hora del apagado que tiene programado logind (la salida de `busctl get-property
// org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager
// ScheduledShutdown`, en µs), en ms; 0 si no hay uno por venir.
function scheduled(text, now) {
    const m = String(text || '').match(/\(st\)\s+"([^"]*)"\s+(\d+)/);
    if (!m || !/poweroff$/.test(m[1]))
        return 0;
    const ms = Math.floor(Number(m[2]) / 1000);
    return ms > now ? ms : 0;
}
