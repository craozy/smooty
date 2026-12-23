.pragma library

// Resortes: solución exacta, conserva la velocidad al cambiar de destino.

// Devuelve [z, k]: amortiguación y rigidez según el tipo ('sp', 'fast' o 'fx').
function kin(kind, rebote, velocidad) {
    const sp = (velocidad / 100) ** 2, z = 1 - rebote / 100 * .6;
    return kind === 'fx' ? [1, 1600 * sp] : kind === 'fast' ? [Math.max(.3, z * .8), 800 * sp] : [z, 380 * sp];
}

// Avanza `s = {x, v, t, k}` en `dt` segundos. Devuelve false cuando ya llegó.
function adv(s, dt, rebote, velocidad, still) {
    if (still) {
        s.x = s.t;
        s.v = 0;
        return false;
    }
    const [z, k] = kin(s.k, rebote, velocidad), w = Math.sqrt(k), d = s.x - s.t;
    let n, v;
    if (z < 1) {
        const a = z * w, b = w * Math.sqrt(1 - z * z), e = Math.exp(-a * dt), c = Math.cos(b * dt), q = Math.sin(b * dt), B = (s.v + a * d) / b;
        n = e * (d * c + B * q);
        v = e * ((B * b - a * d) * c - (d * b + a * B) * q);
    } else {
        const B = s.v + w * d, e = Math.exp(-w * dt);
        n = e * (d + B * dt);
        v = e * (s.v - w * B * dt);
    }
    s.x = s.t + n;
    s.v = v;
    if (Math.abs(n) < .002 * Math.max(1, Math.abs(s.t) * .05) && Math.abs(v) < .02) {
        s.x = s.t;
        s.v = 0;
        return false;
    }
    return true;
}

// Muestrea el resorte de 0 a 1 para armar una curva. `duration` va en ms.
function easeCurve(kind, rebote, velocidad, still) {
    const [z, q] = kin(kind, rebote, velocidad), w = Math.sqrt(q), T = 5.5 / (z * w), N = 36;
    const s = { x: 0, v: 0, t: 1, k: kind }, points = [0];
    for (let i = 1; i <= N; i++) {
        adv(s, T / N, rebote, velocidad, still);
        points.push(+s.x.toFixed(4));
    }
    points[N] = 1;
    return { points: points, duration: T * 1000 };
}
