.pragma library

// La pantalla de bloqueo, como `#lock` y `keys()` del prototipo.

// Cuántas formas se ven, como máximo. La contraseña no se corta ahí: una frase larga tiene que entrar.
var MAX = 24;

// El ancho del renglón de `n` formas de lado `size`, hasta `max`. Con medio píxel de más: el
// `Flow` las suma de a una, y por el redondeo la última podía no entrar.
function rowWidth(n, size, spacing, max) {
    return n > 0 ? Math.min(max, Math.ceil(n * size + (n - 1) * spacing + .5)) : 0;
}

// Largo máximo de la contraseña: PAM_MAX_RESP_SIZE.
var PW_MAX = 512;

// El temblor de `no`: en em, a los 25, 50, 75 y 100 % de 400 ms.
var SHAKE = [-1.2, 1, -.5, 0];

// `keys()`: una forma por carácter. Corta la lista a `len` y, mientras sea más corta, suma
// `(i·3 + len) % 7`. Las que ya estaban no cambian.
function grow(shapes, len) {
    const out = shapes.slice(0, len);
    while (out.length < len)
        out.push((out.length * 3 + len) % 7);
    return out;
}

// Una de cada tres formas va en el color terciario.
function tone(i) {
    return i % 3 === 1 ? 'ter' : 'pri';
}

// `clamp(5rem, 16vw, 11rem)`.
function bigSize(w, em) {
    return Math.min(11 * em, Math.max(5 * em, .16 * w));
}

// Lo escrito después de una tecla: 'back' borra el último carácter, 'clear' borra todo y
// 'text' suma `text` sin caracteres de control, hasta PW_MAX.
function edit(pw, key, text) {
    if (key === 'back')
        return pw.slice(0, /[\uDC00-\uDFFF]$/.test(pw) && pw.length > 1 ? -2 : -1);
    if (key === 'clear')
        return '';
    if (key !== 'text')
        return pw;
    const out = (pw + String(text).replace(/[\u0000-\u001f\u007f-\u009f]/g, '')).slice(0, PW_MAX);
    // Si el corte dejó medio carácter, se va.
    return /[\uD800-\uDBFF]$/.test(out) ? out.slice(0, -1) : out;
}
