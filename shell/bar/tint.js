.pragma library

// Un ícono ajeno (de la bandeja) con el color de los de la barra.

// Desde qué diferencia de luz (0 a 1) una parte del ícono se dibuja aparte.
var PLANO = .15;
// Cuánto se apaga, como mucho, la parte más distinta.
var APAGA = .7;

function luz(d, i) {
    return (.299 * d[i] + .587 * d[i + 1] + .114 * d[i + 2]) / 255;
}

// Pinta `d` (los RGBA de una imagen, en el lugar) con el color r, g, b (0 a 255). Un ícono de
// un solo tono queda liso. En uno de varios, el tono de la mayor parte va entero y los demás,
// más transparentes cuanto más distintos: el dibujo se sigue viendo.
function tint(d, r, g, b) {
    const cuenta = new Array(256).fill(0);
    let total = 0;
    for (let i = 0; i < d.length; i += 4) {
        if (d[i + 3] > 127) {
            cuenta[Math.round(luz(d, i) * 255)]++;
            total++;
        }
    }
    // El tono de la mayor parte: la mediana.
    let base = 0, van = 0;
    while (base < 255 && (van += cuenta[base]) * 2 < total)
        base++;
    let lejos = 0;
    for (let l = 0; l < 256; l++) {
        if (cuenta[l] > 0)
            lejos = Math.max(lejos, Math.abs(l - base) / 255);
    }
    for (let i = 0; i < d.length; i += 4) {
        if (lejos > PLANO) {
            const distinto = Math.min(1, Math.abs(luz(d, i) - base / 255) / lejos);
            d[i + 3] = Math.round(d[i + 3] * (1 - APAGA * distinto));
        }
        d[i] = r;
        d[i + 1] = g;
        d[i + 2] = b;
    }
}
