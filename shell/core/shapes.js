.pragma library

// Formas en polares: se transforman unas en otras.
var N = 96;

function pol(f) {
    return Array.from({ length: N }, (_, i) => f(i / N * Math.PI * 2));
}

function ck(n, a) {
    return pol(t => 1 - a + a * Math.cos(n * t));
}

function se(p, ax = 1, rot = 0) {
    return pol(t => {
        t += rot;
        return Math.pow(Math.abs(Math.cos(t)) ** p + Math.abs(Math.sin(t) / ax) ** p, -1 / p) * (p > 3 ? .86 : 1);
    });
}

var SH = [ck(9, .07), ck(4, .13), se(5), ck(12, .09), se(2.6, .62, .8), ck(6, .1), ck(3, .12), pol(() => .95)];

function lerp(a, b, t) {
    return a.map((q, i) => q + (b[i] - q) * t);
}

// Path SVG de los radios `r`, centrado en (s, s).
function path(r, s = 50) {
    return 'M' + r.map((q, i) => {
        const t = i / N * Math.PI * 2 - Math.PI / 2;
        return (s + q * s * Math.cos(t)).toFixed(2) + ' ' + (s + q * s * Math.sin(t)).toFixed(2);
    }).join('L') + 'Z';
}
