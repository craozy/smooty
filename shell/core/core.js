.pragma library

// Lógica de la conexión con el núcleo: pedidos, eventos y estado.

// Fondos incluidos, en el orden de la clave `fondo`.
var FONDOS = ['cordillera', 'salar', 'quebrada', 'noche'];

// Espera antes de volver a lanzar el núcleo, en ms: se duplica en cada intento
// fallido, hasta 30 s, y vuelve a la primera cuando arranca.
var FIRST_RETRY = 1000;

function nextRetry(ms) {
    return Math.min(30000, ms * 2);
}

// Cómo se lanza el núcleo `core` (vacío: `smooty-core` del PATH). Al cerrar o recargar la
// shell, Quickshell mata con SIGKILL el proceso que lanzó: así ese es `sh`, el núcleo ve que se
// cerró su entrada y para bien lo suyo (la grabación con INT, el vigía del portapapeles). El
// `exit` de después hace falta: sin él, bash (el `sh` de Arch) se reemplaza por el núcleo.
function coreCommand(core) {
    return ['sh', '-c', '"$0" serve; exit $?', core || 'smooty-core'];
}

// Estado antes del primer evento; los colores son los iniciales del prototipo.
function initial() {
    return {
        compositor: '',
        outputs: [],
        windowTitle: '',
        seeds: [],
        colors: {
            surface: '#15121a', s1: '#1e1a24', s2: '#2a2531', s3: '#37313f',
            on: '#eeeeee', dim: '#bbbbbb', pri: '#d0bcff', onpri: '#381e72',
            pric: '#4f378b', onpric: '#eaddff', ter: '#efb8c8', onter: '#492532'
        },
        sys: null,
        net: { available: false, wifi: false, kind: 'none', ssid: '', signal: 0, networks: [] },
        brightness: { available: false, percent: 0 },
        night: { on: false, tool: '' },
        weather: null,
        clip: null,
        rec: { on: false, path: '', tool: '' }
    };
}

// Imagen de fondo: la propia, si hay (con `~/` como la carpeta `home`); si no, la incluida.
function wallpaperPath(c, fondosDir, home) {
    if (!c.fondoPropio)
        return fondosDir + FONDOS[c.fondo] + '.jpg';
    return c.fondoPropio.startsWith('~/') ? home + c.fondoPropio.slice(1) : c.fondoPropio;
}

// Pedido de paleta según la configuración. Con tema fijo no va imagen.
function paletteRequest(c, fondosDir, th, home) {
    const tema = th[c.tema];
    return {
        cmd: 'palette',
        path: c.fuente === 'tema' ? null : wallpaperPath(c, fondosDir, home),
        hue: tema[1],
        chroma: tema[2],
        seed: c.semilla,
        style: c.estilo,
        dark: c.modo === 'oscuro'
    };
}

// Pedido de luz cálida según la configuración.
function nightRequest(c) {
    return { cmd: 'night', on: c.night === 1, warm: c.warm };
}

// Pedido del clima; null sin ciudad: sin ciudad no se consulta.
function weatherRequest(c) {
    return c.city.trim() ? { cmd: 'weather', city: c.city } : null;
}

// Lo que se le manda al núcleo cada vez que arranca. La luz cálida apagada y el clima sin
// ciudad no se mandan.
function startCommands(c, fondosDir, th, home) {
    const cmds = [{ cmd: 'workspace_count', n: c.espacios }, paletteRequest(c, fondosDir, th, home)];
    const weather = weatherRequest(c);
    if (weather)
        cmds.push(weather);
    if (c.night === 1)
        cmds.push(nightRequest(c));
    return cmds;
}

// Cuántos miran cada fuente del núcleo. Se pide `watch` al pasar de 0 a 1 y
// `unwatch` al volver a 0; la cuenta nunca baja de 0.
function watchStep(counts, source, delta) {
    const before = counts[source] || 0, after = Math.max(0, before + delta), next = Object.assign({}, counts);
    next[source] = after;
    let cmd = null;
    if (before === 0 && after > 0)
        cmd = { cmd: 'watch', source: source };
    else if (before > 0 && after === 0)
        cmd = { cmd: 'unwatch', source: source };
    return { counts: next, cmd: cmd };
}

// Al arrancar el núcleo se vuelven a pedir las fuentes que alguien mira.
function watchCommands(counts) {
    return Object.keys(counts).filter(s => counts[s] > 0).map(s => ({ cmd: 'watch', source: s }));
}

// Monitor con el foco; vacío si no se sabe.
function focusedOutput(outputs) {
    const focused = outputs.find(o => o.focused);
    return focused ? focused.output : '';
}

// Una línea del núcleo; null si no es un evento.
function parseLine(line) {
    try {
        const ev = JSON.parse(line);
        return ev && typeof ev.ev === 'string' ? ev : null;
    } catch (e) {
        return null;
    }
}

// Estado nuevo después de un evento. Los errores y lo desconocido no lo cambian.
function reduce(state, event) {
    switch (event.ev) {
    case 'compositor':
        return Object.assign({}, state, { compositor: event.name });
    case 'workspaces':
        return Object.assign({}, state, { outputs: event.outputs });
    case 'window':
        return Object.assign({}, state, { windowTitle: event.title });
    case 'palette':
        return Object.assign({}, state, { seeds: event.seeds, colors: event.colors });
    case 'sys':
    case 'brightness':
    case 'night':
    case 'weather':
    case 'clip':
    case 'rec':
        return withEvent(state, event.ev, event);
    case 'network':
        return withEvent(state, 'net', event);
    default:
        return state;
    }
}

// Guarda el evento sin `ev` en la clave `key`.
function withEvent(state, key, event) {
    const v = Object.assign({}, event), next = Object.assign({}, state);
    delete v.ev;
    next[key] = v;
    return next;
}

function outputFor(outputs, screenName) {
    return outputs.find(o => o.output === screenName) || null;
}

// Ruta local de una URL `file://`.
function localPath(url) {
    return decodeURIComponent(String(url).replace(/^file:\/\//, ''));
}
