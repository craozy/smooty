.pragma library
.import "../panels/tools.js" as T
.import "../core/config.js" as C
.import "../i18n/i18n.js" as I

// La ventana de Ajustes: secciones, búsqueda, tamaño y lugar, como el prototipo.

var VERSION = '0.4';

// Los grupos de la columna, como `SG` del prototipo: [título, [claves]].
var GROUPS = [
    ['Personalización', ['apariencia', 'barra', 'modulos', 'movimiento', 'ventanas']],
    ['Dispositivos', ['pantalla', 'sonido', 'mouse', 'red', 'bluetooth']],
    ['Sistema', ['avisos', 'atajos', 'energia', 'ia', 'apps', 'terminal', 'sistema']]
];

// [clave, título, ícono], como `SEC` del prototipo, más Mouse y Terminal. En el orden de `GROUPS`.
var SEC = [
    ['apariencia', 'Apariencia', 'palette'],
    ['barra', 'Barra superior', 'toolbar'],
    ['modulos', 'Módulos', 'widgets'],
    ['movimiento', 'Movimiento', 'animation'],
    ['ventanas', 'Ventanas', 'select_window'],
    ['pantalla', 'Pantalla', 'desktop_windows'],
    ['sonido', 'Sonido', 'volume_up'],
    ['mouse', 'Mouse', 'mouse'],
    ['red', 'Red', 'wifi'],
    ['bluetooth', 'Bluetooth', 'bluetooth'],
    ['avisos', 'Notificaciones', 'notifications'],
    ['atajos', 'Atajos', 'keyboard'],
    ['energia', 'Energía y bloqueo', 'lock_clock'],
    ['ia', 'Inteligencia artificial', 'auto_awesome'],
    ['apps', 'Apps', 'apps'],
    ['terminal', 'Terminal', 'terminal'],
    ['sistema', 'Sistema', 'info']
];

// Sección → su archivo, relativo a esta carpeta.
var FILES = {
    ventanas: 'sections/Ventanas.qml',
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
    ia: 'sections/IA.qml',
    apps: 'sections/Apps.qml',
    terminal: 'sections/Terminal.qml',
    sistema: 'sections/Sistema.qml'
};

// Lo que encuentra la búsqueda: [texto, sección, tarjeta de Módulos a la que baja (opcional; `web`
// es la pestaña Web del fondo, `fav` sus favoritos, `rot` la rotación automática y `esc` el fondo
// por escritorio, en Apariencia; las `ia…`, los grupos de Inteligencia artificial; `altab`, Alt +
// Tab en Ventanas)].
// El `IDX` del prototipo, lo nuevo de la etapa 4 y lo que el prototipo suma con las tandas 3 y 4.
var IDX = [
    ['Resolución', 'pantalla'], ['Frecuencia, Hz', 'pantalla'], ['Escala', 'pantalla'], ['Rotación', 'pantalla'],
    ['Frecuencia variable, VRR', 'pantalla'], ['Brillo', 'pantalla'], ['Luz cálida', 'pantalla'],
    ['Salida de audio', 'sonido'], ['Volumen por app', 'sonido'], ['Micrófono', 'sonido'], ['Reducción de ruido', 'sonido'],
    ['Orden de los módulos', 'barra'], ['Agrupar módulos', 'barra'], ['Divisor de las islas compartidas', 'barra'],
    ['Módulos y estilos', 'modulos'], ['Estilo de los espacios', 'modulos', 'tags'],
    ['Estilo del reloj', 'modulos', 'clock'], ['Estilo de la música', 'modulos', 'mus'],
    ['Red, volumen y batería', 'modulos', 'ctl'], ['Uso del sistema, CPU y GPU', 'modulos', 'sys'],
    ['Estilo del launcher', 'modulos', 'run'], ['Estilo del título', 'modulos', 'title'],
    ['Estilo del clima', 'modulos', 'wea'], ['Estilo de las notificaciones', 'modulos', 'bell'],
    ['Campanita animada', 'modulos', 'bell'], ['Estilo del botón de apagar', 'modulos', 'pow'],
    ['Estilo de la bandeja', 'modulos', 'tray'], ['Estilo del idioma', 'modulos', 'lang'],
    ['Estilo de Ajustes', 'modulos', 'set'],
    ['Alto de la barra', 'barra'], ['Barra arriba o abajo', 'barra'],
    ['Reloj, fecha y segundos', 'modulos', 'clock'], ['Espacios, números', 'modulos', 'tags'],
    ['Fondo de pantalla', 'apariencia'], ['Fondos de la web', 'apariencia', 'web'],
    ['Rotación de fondos', 'apariencia', 'rot'], ['Cambiar el fondo solo', 'apariencia', 'rot'],
    ['Fondo por escritorio', 'apariencia', 'esc'], ['Un fondo distinto por escritorio', 'apariencia', 'esc'],
    ['Favoritos de la web', 'apariencia', 'fav'], ['Fondos animados', 'apariencia', 'anim'],
    ['Pausar los fondos animados', 'apariencia', 'anim'], ['Wallhaven', 'apariencia', 'web'],
    ['Colores y tema', 'apariencia'], ['Modo claro u oscuro', 'apariencia'],
    ['Redondez', 'apariencia'], ['Opacidad', 'apariencia'], ['Desenfoque', 'apariencia'], ['Letra', 'apariencia'],
    ['Tamaño general', 'apariencia'],
    ['Rebote', 'movimiento'], ['Velocidad de animación', 'movimiento'], ['Movimiento reducido', 'movimiento'],
    ['Wi-Fi', 'red'], ['Auriculares', 'bluetooth'], ['No molestar', 'avisos'], ['Duración de los avisos', 'avisos'],
    ['Combinaciones de teclas', 'atajos'],
    ['Bloqueo automático', 'energia'], ['Apagar pantalla', 'energia'], ['Suspender', 'energia'],
    ['Pantalla de inicio de sesión', 'energia'], ['Sesión predeterminada', 'energia'],
    ['Navegador predeterminado', 'apps'], ['Colores para otras apps', 'apps'],
    ['Ciudad del clima', 'sistema'], ['Restablecer', 'sistema'],
    ['Inteligencia artificial', 'ia'], ['Motor de IA, local o nube', 'ia', 'iamotor'],
    ['Ollama y modelo local', 'ia', 'ialocal'], ['Whisper, dictado', 'ia', 'ialocal'], ['Clave de API', 'ia', 'ianube'],
    ['Proveedor de IA: Claude, OpenAI, Gemini, OpenRouter', 'ia', 'ianube'], ['Privacidad de la IA', 'ia', 'iapriv'],
    ['Nunca mandar a la nube', 'ia', 'iapriv'], ['Asistente, Super + A', 'ia', 'iafun'],
    ['Lanzador que entiende frases', 'ia', 'iafun'], ['Preguntar sobre la pantalla', 'ia', 'iafun'],
    ['Acciones en el portapapeles', 'ia', 'iafun'], ['Dictado por voz', 'ia', 'iafun'], ['Resumen de avisos', 'ia', 'iafun'],
    ['Ordenar ventanas con IA', 'ia', 'iafun'], ['Ayuda en la terminal', 'ia', 'iafun'],
    ['Fondos generados con IA', 'apariencia', 'gen'], ['Crear un fondo con una descripción', 'apariencia', 'gen'],
    ['Paleta por descripción', 'apariencia', 'pal'],
    ['Monitor', 'pantalla'], ['Motor de color, matugen', 'apariencia'], ['Carpeta de fondos', 'apariencia'],
    ['Cantidad de espacios', 'barra'], ['Distribución del teclado', 'atajos'], ['Configuración del compositor', 'atajos'],
    ['Terminal predeterminada', 'apps'], ['Neovim', 'apps'], ['Zen Browser', 'apps'], ['Plantilla propia', 'apps'],
    ['Notificaciones por app', 'avisos'], ['Sin suspender', 'energia'], ['Tapas de discos', 'sistema'],
    ['Copiar la configuración', 'sistema'], ['Idioma de la shell', 'sistema'],
    ['Prompt de la terminal', 'terminal'], ['Letra de la terminal', 'terminal'], ['Tamaño de la letra de la terminal', 'terminal'],
    ['Cursor del mouse', 'mouse'], ['Tamaño del cursor', 'mouse'], ['Sombra del cursor', 'mouse'],
    ['Notch', 'barra'], ['Ancho mínimo del notch', 'barra'], ['Selector de fondos', 'apariencia'],
    ['Actualizaciones del sistema', 'modulos', 'upd'], ['Revisar actualizaciones cada', 'modulos', 'upd'],
    ['Incluir AUR al actualizar', 'modulos', 'upd'], ['Ocultar si no hay actualizaciones', 'modulos', 'upd'],
    ['checkupdates, paru y yay', 'modulos', 'upd'], ['Velocidad de internet', 'modulos', 'net'],
    ['Unidad: MB/s o Mbit/s', 'modulos', 'net'], ['Temporizador', 'modulos', 'tim'],
    ['Pomodoro, concentración y descansos', 'modulos', 'tim'], ['No molestar durante la concentración', 'modulos', 'tim'],
    ['Batería de los auriculares', 'modulos', 'ctl'], ['Auriculares Bluetooth, conectar', 'bluetooth'],
    // Tanda 4: Alt + Tab, los emojis, la chuleta y el modo juego.
    ['Alt + Tab, cambiar de ventana', 'ventanas', 'altab'], ['Vista previa de las ventanas', 'ventanas', 'altab'],
    ['Selector de ventanas: íconos o lista', 'ventanas', 'altab'], ['Solo las ventanas de este escritorio', 'ventanas', 'altab'],
    ['Selector de emojis', 'atajos', 'emo'], ['Emojis: escribir o copiar', 'atajos', 'emo'], ['Tono de piel de los emojis', 'atajos', 'emo'],
    ['Chuleta de atajos', 'atajos'],
    ['Modo juego', 'energia', 'gm'], ['Perfil de energía, rendimiento', 'energia', 'gm'],
    ['Encender el modo juego con Steam', 'energia', 'gm'], ['Ocultar la barra en juegos', 'energia', 'gm']
];

// Ajustes → Módulos, como `ST` del prototipo: módulo → [clave de la config, [[estilo, nombre]],
// título de la tarjeta]. El de fábrica es el primer estilo.
var ST = {
    tags: ['tags', [['formas', 'Formas'], ['pildoras', 'Píldoras'], ['numeros', 'Números'], ['rastro', 'Rastro']], 'Espacios'],
    clock: ['reloj', [['clasico', 'Clásico'], ['pildora', 'Píldora'], ['insignia', 'Insignia']], 'Reloj'],
    mus: ['musica', [['clasico', 'Clásico'], ['mini', 'Mini'], ['ambiente', 'Ambiente']], 'Música'],
    ctl: ['estado', [['iconos', 'Íconos'], ['texto', 'Texto'], ['anillo', 'Anillo']], 'Estado: red, volumen y batería'],
    sys: ['sistema', [['texto', 'Texto'], ['anillo', 'Anillo'], ['onda', 'Onda']], 'Sistema: CPU y GPU'],
    run: ['lanzador', [['icono', 'Ícono'], ['texto', 'Texto'], ['puntos', 'Puntos']], 'Launcher'],
    title: ['titulo', [['texto', 'Texto'], ['icono', 'Con ícono'], ['pildora', 'Píldora']], 'Título de ventana'],
    wea: ['clima', [['clasico', 'Clásico'], ['pildora', 'Píldora'], ['detalle', 'Detalle']], 'Clima'],
    bell: ['avisos', [['insignia', 'Insignia'], ['punto', 'Punto'], ['contador', 'Contador']], 'Notificaciones'],
    pow: ['apagar', [['icono', 'Ícono'], ['acento', 'Acento'], ['texto', 'Texto']], 'Apagar'],
    tray: ['bandeja', [['iconos', 'Íconos'], ['recuadros', 'Recuadros'], ['plegada', 'Plegada']], 'Bandeja'],
    lang: ['idioma', [['texto', 'Texto'], ['icono', 'Con ícono'], ['pildora', 'Píldora']], 'Idioma del teclado'],
    set: ['ajustes', [['icono', 'Ícono'], ['giro', 'Giro'], ['texto', 'Texto']], 'Ajustes'],
    upd: ['actualiz', [['icono', 'Ícono con número'], ['numero', 'Solo número'], ['punto', 'Punto']], 'Actualizaciones'],
    net: ['trafico', [['ambos', 'Bajada y subida'], ['bajada', 'Solo bajada'], ['grafico', 'Gráfico']], 'Velocidad de internet'],
    tim: ['tempo', [['anillo', 'Anillo'], ['texto', 'Texto'], ['pildora', 'Píldora con barra']], 'Temporizador y Pomodoro']
};

// Las opciones de cada tarjeta, debajo de los estilos, como `mrows` del prototipo: interruptores
// de una clave 'si'/'no', botones segmentados con `options`, deslizadores (`range`, con el rango
// de `RANGES` de la config y su `unit`) o filas que solo informan (`info`, con su ícono; la de la
// interfaz nombra la de ahora, ver ModuleCard).
var OPTS = {
    clock: [
        { key: 'fecha', label: 'Mostrar la fecha' },
        { key: 'segundos', label: 'Mostrar los segundos' },
        { key: 'formato', label: 'Formato', options: [['24', '24 h'], ['12', '12 h']] }
    ],
    mus: [{ key: 'cancion', label: 'Mostrar el nombre de la canción' }],
    ctl: [
        { key: 'volnum', label: 'Mostrar el volumen en número' },
        { key: 'bateria', label: 'Mostrar la batería' },
        { key: 'auris', label: 'Auriculares', desc: 'Batería de los auriculares Bluetooth, al lado del volumen', options: [['ambos', 'Ícono y porcentaje'], ['icono', 'Solo ícono'], ['ocultar', 'Ocultar']] }
    ],
    bell: [{ key: 'campana', label: 'Animar la campanita', desc: 'Se mece un poquito cuando llega un aviso y, mientras haya avisos, cada tanto' }],
    upd: [
        { key: 'ocultarAct', label: 'Ocultar si no hay actualizaciones' },
        { key: 'revisar', label: 'Revisar cada', options: [['1', '1 h'], ['6', '6 h'], ['24', '1 día']] },
        { key: 'incAur', label: 'Incluir AUR', desc: 'Al actualizar todo también corre paru o yay -Sua --noconfirm' },
        { key: 'deDonde', label: 'De dónde salen', desc: 'Usa checkupdates (pacman-contrib) y paru o yay', info: true, icon: 'info' }
    ],
    net: [
        { key: 'unidad', label: 'Unidad', options: [['mb', 'MB/s'], ['mbit', 'Mbit/s']] },
        { key: 'interfaz', label: 'Interfaz', desc: 'La que tiene la ruta por defecto', info: true, icon: 'router' }
    ],
    tim: [
        { key: 'foco', label: 'Concentración', range: true, unit: ' min' },
        { key: 'corto', label: 'Descanso', range: true, unit: ' min' },
        { key: 'largo', label: 'Descanso largo', range: true, unit: ' min' },
        { key: 'ciclos', label: 'Ciclos antes del descanso largo', range: true, unit: '' },
        { key: 'pdnd', label: 'No molestar durante la concentración', desc: 'Los avisos se guardan sin mostrarse' }
    ]
};

// Si la opción `key` se ve con el estilo `style`: Mini no muestra la canción y el número del
// volumen es solo de Íconos.
function optShown(key, style) {
    return !(key === 'cancion' && style === 'mini') && !(key === 'volnum' && style !== 'iconos');
}

// La descripción de la opción `o` con el estilo `style`.
function optDesc(o, style) {
    return o.key === 'fecha' && style === 'insignia' ? 'Va en la etiqueta' : o.desc || '';
}

// Las tarjetas de Módulos: primero las de la barra, en su orden; después las demás, en el
// orden de `MO_KEYS`.
function cards(mods) {
    const enBarra = C.ZONES.reduce((a, z) => a.concat(mods[z] || []), []);
    return enBarra.concat(C.MO_KEYS).filter((m, i, a) => m in ST && a.indexOf(m) === i);
}

function section(key) {
    return SEC.find(s => s[0] === key) || null;
}

// Qué abrir para un nombre: una clave de `SEC`, o `fondo` (la parte del fondo de Apariencia).
function resolve(name) {
    if (name === 'fondo')
        return { tab: 'apariencia', jump: 'fondo' };
    return section(name) ? { tab: name, jump: '' } : null;
}

// Las partes de Apariencia que son una función de IA (tarjeta → clave de `ia.funciones`): apagada,
// no se ven.
var IA_CARDS = { gen: 'crear', pal: 'paleta' };

// Los ajustes que coinciden con `q`, sin mayúsculas ni tildes; hasta 12. `short` es la primera
// palabra del título de la sección; `jump`, la tarjeta de Módulos a la que baja, o ''. Con `fn`
// (`ia.funciones`), lo de una función de IA apagada lleva a IA → Funciones, donde se prende.
function search(q, t, fn) {
    const tr = t || I.es;
    const n = T.nrm(q.trim());
    return IDX.filter(x => T.nrm(tr(x[0])).includes(n)).slice(0, 12).map(x => {
        const off = fn && x[2] in IA_CARDS && fn[IA_CARDS[x[2]]] !== 1;
        const tab = off ? 'ia' : x[1], card = off ? 'iafun' : x[2];
        const s = section(tab);
        return { label: tr(x[0]), tab: tab, icon: s[2], short: tr(s[1]).split(' ')[0], jump: card ? 'mc-' + card : '' };
    });
}

// Separación y alto de la barra, en px.
function gap(em, c) {
    return c.separacion / 16 * em;
}

function barHeight(em, c) {
    return c.alto / 16 * em;
}

// Lo que ocupa la barra desde su borde, con la separación de cada lado; el notch va pegado.
function barSpace(em, c) {
    return barHeight(em, c) + (c.barra === 'notch' ? 1 : 2) * gap(em, c);
}

// Tamaño de la ventana en un monitor de W × H.
function size(W, H, em, c) {
    const g = gap(em, c);
    return {
        w: Math.min(66 * em, W - 2 * g),
        h: Math.min(46 * em, H - barSpace(em, c) - g - 4.2 * em)
    };
}

// Lugar y tamaño maximizada: todo menos la barra.
function maxRect(W, H, em, c) {
    const g = gap(em, c), bar = barSpace(em, c);
    return { x: g, y: c.lugar === 'abajo' ? g : bar, w: W - 2 * g, h: H - bar - g };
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
    const g = gap(em, c), bar = barSpace(em, c);
    return {
        x: (W - w) / 2,
        y: c.lugar === 'abajo' ? 4.2 * em : bar + Math.max(0, (H - bar - g - 4.2 * em - h) / 2)
    };
}
