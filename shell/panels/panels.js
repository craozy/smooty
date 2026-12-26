.pragma library

// Paneles: de qué isla salen y cuánto miden, como el `DF` del prototipo.
// s: isla de origen; w: ancho en rem; a: alineación ('c' centro, 'r' derecha);
// file: el QML del contenido; tr: los de paso, que se cierran solos a los `tr` ms; mid: salen de
// su isla pero se acomodan en el medio de la pantalla.
var DF = {
    dash: { s: '#p-clock', w: 44, a: 'c', file: 'Dash.qml' },
    run: { s: '#p-clock', w: 34, a: 'c', file: 'Launcher.qml' },
    clip: { s: '#p-clock', w: 32, a: 'c', file: 'Clip.qml' },
    fondos: { s: '#p-clock', w: 60, a: 'c', file: '../wallpapers/Selector.qml' },
    osd: { s: '#p-clock', w: 20, a: 'c', file: 'Osd.qml', tr: 1400 },
    music: { s: '#mus', w: 25, a: 'r', file: 'MusicPanel.qml' },
    clima: { s: '#p-wea', w: 34, a: 'r', file: 'WeatherPanel.qml' },
    ctl: { s: '#p-ctl', w: 27, a: 'r', file: 'Control.qml' },
    notes: { s: '#p-bell', w: 26, a: 'r', file: 'Notes.qml' },
    toast: { s: '#p-bell', w: 25, a: 'r', file: 'Toast.qml', tr: 5000 },
    pow: { s: '#p-pow', w: 19, a: 'r', file: 'PowerPanel.qml' },
    ai: { s: '#p-ai', w: 30, a: 'r', file: 'Asistente.qml' },
    // Tanda 3. Actualizar todo, mientras corre, pide 34 (ver `ancho` en UpdatesPanel).
    upd: { s: '#p-upd', w: 30, a: 'r', file: 'UpdatesPanel.qml' },
    net: { s: '#p-net', w: 24, a: 'r', file: 'SpeedPanel.qml' },
    tim: { s: '#p-tim', w: 24, a: 'r', file: 'TempoPanel.qml' },
    // Tanda 4. Alt + Tab pide su ancho según el estilo y cuántas ventanas hay (ver alttab.js).
    // El modo juego sale de su píldora; los emojis, del reloj (la isla `#emo` del prototipo), y
    // el aviso corto (`tip`), también, y dura 1,9 s.
    alt: { s: '#p-clock', w: 40, a: 'c', file: 'CambiarVentana.qml', mid: 1 },
    keys: { s: '#p-clock', w: 60, a: 'c', file: 'Chuleta.qml', mid: 1 },
    game: { s: '#p-game', w: 25, a: 'c', file: 'JuegoPanel.qml' },
    emoji: { s: '#p-clock', w: 25, a: 'c', file: 'EmojiPanel.qml' },
    tip: { s: '#p-clock', w: 20, a: 'c', file: 'Tip.qml', tr: 1900 }
};

// Otros nombres que se aceptan por IPC.
var ALIAS = { energia: 'pow', lanzador: 'run', portapapeles: 'clip', asistente: 'ai', ia: 'ai', ventanas: 'alt', chuleta: 'keys', atajos: 'keys', emojis: 'emoji', juego: 'game' };

function has(o, k) {
    return Object.prototype.hasOwnProperty.call(o, k);
}

// La clave del panel, o '' si no existe.
function resolve(name) {
    const k = has(ALIAS, name) ? ALIAS[name] : name;
    return has(DF, k) ? k : '';
}

// Cuánto se ve un panel de paso, en ms; 0 si se queda hasta que lo cierran.
// El aviso dura lo que diga `tn`, en segundos.
function duration(name, c) {
    const k = resolve(name);
    if (k === 'toast')
        return Number(c.tn) * 1000;
    return k && DF[k].tr ? DF[k].tr : 0;
}

// Los paneles que se abren por atajo y toman el teclado aunque haya una ventana en pantalla
// completa (Alt + Tab, la chuleta y los emojis): con ellos la barra pasa a la capa de arriba de
// todo, porque Sway (y Hyprland y Niri con una de verdad) esconden la capa Top debajo de esa ventana.
function over(name) {
    const k = resolve(name);
    return k === 'alt' || k === 'keys' || k === 'emoji';
}

// Los paneles donde se escribe apenas se abren: con ellos la barra pide todo el teclado.
function typing(name) {
    return name === 'run' || name === 'clip' || name === 'ai' || name === 'emoji';
}
