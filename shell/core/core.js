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
        }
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

// Lo que se le manda al núcleo cada vez que arranca.
function startCommands(c, fondosDir, th, home) {
    return [{ cmd: 'workspace_count', n: c.espacios }, paletteRequest(c, fondosDir, th, home)];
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
    default:
        return state;
    }
}

function outputFor(outputs, screenName) {
    return outputs.find(o => o.output === screenName) || null;
}

// Ruta local de una URL `file://`.
function localPath(url) {
    return decodeURIComponent(String(url).replace(/^file:\/\//, ''));
}
