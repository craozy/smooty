.pragma library
.import "../panels/tools.js" as T

// La ventana de Ajustes: secciones, búsqueda, tamaño y lugar, como el prototipo.

var VERSION = '0.4';

// [clave, título, ícono], como `SEC` del prototipo, más Mouse y Terminal.
var SEC = [
    ['pantalla', 'Pantalla', 'desktop_windows'],
    ['sonido', 'Sonido', 'volume_up'],
    ['barra', 'Barra superior', 'toolbar'],
    ['modulos', 'Módulos', 'widgets'],
    ['apariencia', 'Apariencia', 'palette'],
    ['movimiento', 'Movimiento', 'animation'],
    ['red', 'Red', 'wifi'],
    ['bluetooth', 'Bluetooth', 'bluetooth'],
    ['avisos', 'Notificaciones', 'notifications'],
    ['atajos', 'Atajos', 'keyboard'],
    ['mouse', 'Mouse', 'mouse'],
    ['energia', 'Energía y bloqueo', 'lock_clock'],
    ['apps', 'Apps', 'apps'],
    ['terminal', 'Terminal', 'terminal'],
    ['sistema', 'Sistema', 'info']
];

// Sección → su archivo, relativo a esta carpeta.
var FILES = {
    pantalla: 'sections/Pantalla.qml',
    sonido: 'sections/Sonido.qml',
    barra: 'sections/Barra.qml',
    modulos: 'sections/Modulos.qml',
    apariencia: 'sections/Apariencia.qml',
    movimiento: 'sections/Movimiento.qml',
    red: 'sections/Red.qml',
    bluetooth: 'sections/Bluetooth.qml',
    avisos: 'sections/Avisos.qml',
    atajos: 'sections/Atajos.qml',
    mouse: 'sections/Mouse.qml',
    energia: 'sections/Energia.qml',
    apps: 'sections/Apps.qml',
    terminal: 'sections/Terminal.qml',
    sistema: 'sections/Sistema.qml'
};

// Lo que encuentra la búsqueda: [texto, sección]. El `IDX` del prototipo y lo nuevo de la etapa 4.
var IDX = [
    ['Resolución', 'pantalla'], ['Frecuencia, Hz', 'pantalla'], ['Escala', 'pantalla'], ['Rotación', 'pantalla'],
    ['Frecuencia variable, VRR', 'pantalla'], ['Brillo', 'pantalla'], ['Luz cálida', 'pantalla'],
    ['Salida de audio', 'sonido'], ['Volumen por app', 'sonido'], ['Micrófono', 'sonido'], ['Reducción de ruido', 'sonido'],
    ['Orden de los módulos', 'barra'], ['Módulos y estilos', 'modulos'], ['Estilo de los espacios', 'modulos'],
    ['Estilo del reloj', 'modulos'], ['Estilo de la música', 'modulos'], ['Red, volumen y batería', 'modulos'],
    ['Uso del sistema, CPU y GPU', 'modulos'], ['Alto de la barra', 'barra'], ['Barra arriba o abajo', 'barra'],
    ['Reloj, fecha y segundos', 'modulos'], ['Espacios, números', 'modulos'],
    ['Fondo de pantalla', 'apariencia'], ['Colores y tema', 'apariencia'], ['Modo claro u oscuro', 'apariencia'],
    ['Redondez', 'apariencia'], ['Opacidad', 'apariencia'], ['Desenfoque', 'apariencia'], ['Letra', 'apariencia'],
    ['Tamaño general', 'apariencia'],
    ['Rebote', 'movimiento'], ['Velocidad de animación', 'movimiento'], ['Movimiento reducido', 'movimiento'],
    ['Wi-Fi', 'red'], ['Auriculares', 'bluetooth'], ['No molestar', 'avisos'], ['Duración de los avisos', 'avisos'],
    ['Combinaciones de teclas', 'atajos'],
    ['Bloqueo automático', 'energia'], ['Apagar pantalla', 'energia'], ['Suspender', 'energia'],
    ['Pantalla de inicio de sesión', 'energia'], ['Sesión predeterminada', 'energia'],
    ['Navegador predeterminado', 'apps'], ['Colores para otras apps', 'apps'],
    ['Ciudad del clima', 'sistema'], ['Restablecer', 'sistema'],
    ['Monitor', 'pantalla'], ['Motor de color, matugen', 'apariencia'], ['Carpeta de fondos', 'apariencia'],
    ['Cantidad de espacios', 'barra'], ['Distribución del teclado', 'atajos'], ['Configuración del compositor', 'atajos'],
    ['Terminal predeterminada', 'apps'], ['Neovim', 'apps'], ['Zen Browser', 'apps'], ['Plantilla propia', 'apps'],
    ['Notificaciones por app', 'avisos'], ['Sin suspender', 'energia'], ['Tapas de discos', 'sistema'],
    ['Copiar la configuración', 'sistema'],
    ['Prompt de la terminal', 'terminal'], ['Letra de la terminal', 'terminal'], ['Tamaño de la letra de la terminal', 'terminal'],
    ['Cursor del mouse', 'mouse'], ['Tamaño del cursor', 'mouse'], ['Sombra del cursor', 'mouse']
];

function section(key) {
    return SEC.find(s => s[0] === key) || null;
}

// Qué abrir para un nombre: una clave de `SEC`, o `fondo` (la parte del fondo de Apariencia).
function resolve(name) {
    if (name === 'fondo')
        return { tab: 'apariencia', jump: 'fondo' };
    return section(name) ? { tab: name, jump: '' } : null;
}

// Los ajustes que coinciden con `q`, sin mayúsculas ni tildes; hasta 10. `short` es la primera
// palabra del título de la sección.
function search(q) {
    const n = T.nrm(q.trim());
    return IDX.filter(x => T.nrm(x[0]).includes(n)).slice(0, 10).map(x => {
        const s = section(x[1]);
        return { label: x[0], tab: x[1], icon: s[2], short: s[1].split(' ')[0] };
    });
}

// Separación y alto de la barra, en px.
function gap(em, c) {
    return c.separacion / 16 * em;
}

function barHeight(em, c) {
    return c.alto / 16 * em;
}

// Tamaño de la ventana en un monitor de W × H.
function size(W, H, em, c) {
    const g = gap(em, c);
    return {
        w: Math.min(66 * em, W - 2 * g),
        h: Math.min(46 * em, H - barHeight(em, c) - 3 * g - 4.2 * em)
    };
}

// Lugar y tamaño maximizada: todo menos la barra.
function maxRect(W, H, em, c) {
    const g = gap(em, c), bar = barHeight(em, c);
    return { x: g, y: c.lugar === 'abajo' ? g : bar + 2 * g, w: W - 2 * g, h: H - bar - 3 * g };
}

function clamp(v, a, b) {
    return Math.min(b, Math.max(a, v));
}

// Siempre queda algo a la vista para agarrarla, como `cfgPos` del prototipo.
function clampPos(x, y, w, W, H, g) {
    return { x: clamp(x, g - w + 160, W - 120), y: clamp(y, g, Math.max(g, H - 90)) };
}

// Centrada en lo que deja la barra, como `center` del prototipo.
function centerPos(W, H, w, h, em, c) {
    const g = gap(em, c), bar = barHeight(em, c);
    return {
        x: (W - w) / 2,
        y: c.lugar === 'abajo' ? 4.2 * em : bar + 2 * g + Math.max(0, (H - bar - 3 * g - 4.2 * em - h) / 2)
    };
}
