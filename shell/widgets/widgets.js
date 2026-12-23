.pragma library

// Cuentas de las piezas de los paneles, sacadas del CSS y el JS del prototipo.

function clamp(v, a, b) {
    return Math.min(b, Math.max(a, v));
}

// Medidas de `.sl` con el valor `p` (0–100) en un ancho `W`: relleno, resto y dónde va la manija.
function sliderParts(p, W, rem) {
    const track = W - .3 * rem;
    return {
        fill: Math.max(0, p * track / 100 - .35 * rem),
        rest: Math.max(0, (100 - p) * track / 100 - .35 * rem),
        handle: p * track / 100
    };
}

// Valor del deslizador cuando el puntero está en `x`: el centro de la manija cae ahí.
// Va en pasos de 1, como el `input range` del prototipo.
function sliderValue(x, W, rem) {
    return clamp(Math.round((x - .15 * rem) * 100 / (W - .3 * rem)), 0, 100);
}

// Con poco relleno, el ícono no entra en él y pasa al color del resto.
function iconLow(p) {
    return p < 12;
}

// Grados del arco de `.gau` para un valor de 0 a 100.
function gaugeSweep(v) {
    return v === null || v === undefined ? 0 : clamp(v, 0, 100) * 3.6;
}

// La grilla del mes de `dash()`, de lunes a domingo:
// 'o' son días de otro mes y 'h' es hoy.
function calendar(date) {
    const y = date.getFullYear(), m = date.getMonth(), today = date.getDate();
    const first = (new Date(y, m, 1).getDay() + 6) % 7;
    const days = new Date(y, m + 1, 0).getDate(), prev = new Date(y, m, 0).getDate();
    const cells = [];
    for (let i = 0; i < Math.ceil((first + days) / 7) * 7; i++) {
        const k = i - first + 1;
        if (k < 1)
            cells.push({ n: prev + k, kind: 'o' });
        else if (k > days)
            cells.push({ n: k - days, kind: 'o' });
        else
            cells.push({ n: k, kind: k === today ? 'h' : '' });
    }
    return cells;
}

// OKLCH a `#rrggbb`, recortando cada canal a sRGB (la misma cuenta que `color::hex` del núcleo).
function oklch(l, c, h) {
    const t = h * Math.PI / 180, a = c * Math.cos(t), b = c * Math.sin(t);
    const L = (l + .3963377774 * a + .2158037573 * b) ** 3;
    const M = (l - .1055613458 * a - .0638541728 * b) ** 3;
    const S = (l - .0894841775 * a - 1.2914855480 * b) ** 3;
    return '#' + [
        4.0767416621 * L - 3.3077115913 * M + .2309699292 * S,
        -1.2684380046 * L + 2.6097574011 * M - .3413193965 * S,
        -.0041960863 * L - .7034186147 * M + 1.7076147010 * S
    ].map(v => {
        v = v <= .0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - .055;
        return Math.round(clamp(v, 0, 1) * 255).toString(16).padStart(2, '0');
    }).join('');
}

// Tapa de un tema sin imagen, como `cov()`: tono y las dos formas, según el texto `seed`.
function coverSpec(seed) {
    const s = String(seed);
    let hash = 0;
    for (let k = 0; k < s.length; k++)
        hash = (hash * 31 + s.charCodeAt(k)) >>> 0;
    const i = hash % 8;
    return { h: hash % 360, a: (i * 3 + 1) % 8, b: (i + 3) % 8 };
}

// Botones de `.seg` con `flex-wrap: wrap` y `flex: 1 0 auto`: con sus anchos naturales `widths`
// en un ancho `W`, a qué fila va cada uno, dónde empieza y cuánto mide al repartir lo que sobra.
function segLayout(widths, W, gap) {
    const rows = [];
    for (let i = 0; i < widths.length; i++) {
        const row = rows[rows.length - 1];
        // Medio píxel de tolerancia: sumadas en otro orden (como en implicitWidth), las mismas
        // medidas pueden pasarse de W por redondeo y bajar el último botón sin motivo.
        if (row && row.used + gap + widths[i] <= W + .5) {
            row.items.push(i);
            row.used += gap + widths[i];
        } else {
            rows.push({ items: [i], used: widths[i] });
        }
    }
    const items = [];
    rows.forEach((row, line) => {
        const extra = Math.max(0, (W - row.used) / row.items.length);
        let x = 0;
        for (const i of row.items) {
            items.push({ x: x, line: line, w: widths[i] + extra });
            x += widths[i] + extra + gap;
        }
    });
    return { items: items, lines: rows.length };
}
