.pragma library
.import "../i18n/i18n.js" as I

// La captura: el rectángulo que se elige y lo que se corre para guardarlo.

// El rectángulo entre dos esquinas cualesquiera.
function rect(a, b) {
    return { x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), w: Math.abs(a.x - b.x), h: Math.abs(a.y - b.y) };
}

// Menos de 8 px es un clic o un temblor, no un área.
function valid(r) {
    return r.w >= 8 && r.h >= 8;
}

function label(r) {
    return Math.round(r.w) + ' × ' + Math.round(r.h);
}

// La geometría para `grim -g`: el rectángulo del monitor, corrido a donde está el monitor.
function geometry(screen, r) {
    return (screen.x + Math.round(r.x)) + ',' + (screen.y + Math.round(r.y)) + ' ' +
        Math.round(r.w) + 'x' + Math.round(r.h);
}

// El código de salida cuando la imagen se guardó pero no se pudo copiar.
var COPY_FAILED = 3;

// $1 carpeta, $2 archivo, $3 y $4 qué capturar. wl-copy queda sirviendo el portapapeles: sin
// soltar sus salidas, el proceso no terminaría.
var SCRIPT = 'mkdir -p "$1" && grim "$3" "$4" "$2" || exit 1; ' +
    'wl-copy -t image/png < "$2" >/dev/null 2>&1 || exit ' + COPY_FAILED;

// `flag` es '-g' (una geometría) o '-o' (un monitor).
function command(flag, value, file, dir) {
    return ['sh', '-c', SCRIPT, 'sh', dir, file, flag, value];
}

// Lo que se espera antes de capturar, para no salir en la imagen: la capa de selección se va
// enseguida; un panel abierto tarda más en cerrarse.
var DELAY = 150;
var DELAY_PANEL = 600;

// Cuánto dura el destello.
var FLASH = 300;

// El cuerpo del aviso cuando falla: la última línea de lo que dijo el programa.
function failBody(stderr, t) {
    const lines = String(stderr).split('\n').map(l => l.trim()).filter(l => l !== '');
    return lines.length ? lines[lines.length - 1] : (t || I.es)('Revisá que estén instalados grim y wl-clipboard.');
}

// Dónde va la tarjeta de "Preguntar a la IA" (`w` × `h`) en un monitor de `W` × `H`, como
// `shotAI` del prototipo: debajo del área `r`, si no entra arriba, y si tampoco, adentro del
// área abajo; centrada y sin salirse de la pantalla.
function cardPos(r, w, h, W, H) {
    const G = 8, clamp = (v, a, b) => Math.min(b, Math.max(a, v));
    let y = r.y + r.h + 12;
    if (y + h > H - G)
        y = r.y - h - 12;
    if (y < G)
        y = clamp(r.y + r.h - h - 12, G, Math.max(G, H - h - G));
    return { x: clamp(r.x + r.w / 2 - w / 2, G, Math.max(G, W - w - G)), y: y };
}
