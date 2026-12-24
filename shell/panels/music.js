.pragma library
.import "../bar/bar.js" as B

// Cuentas del panel de música, como `music()` y `beat()` del prototipo.

function clamp(v, a, b) {
    return Math.min(b, Math.max(a, v));
}

// El reproductor que se muestra: el primero que suena; si ninguno suena, el primero.
function pickPlayer(players) {
    return players.find(p => p.isPlaying) || players[0] || null;
}

function mmss(s) {
    const t = Math.max(0, Math.floor(s || 0));
    return Math.floor(t / 60) + ':' + String(t % 60).padStart(2, '0');
}

// Sin ceros de más ni restos del punto flotante.
function num(v) {
    return +v.toFixed(2);
}

// La onda de `beat()` en un ancho `w`: `pos` de 0 a 1, `amp` es la altura de las ondas (0 a 1),
// `t` en ms y `k` = em/16. Devuelve los dos paths SVG y dónde va la manija.
function wavePath(w, pos, amp, t, k) {
    const h = 16 * k, x = pos * (w - 10 * k) + 5 * k;
    const y = q => (h + 4 * k * amp * Math.sin(q / (7 * k) - t / 260)).toFixed(2);
    let played = '';
    if (x > 14 * k) {
        played = 'M' + num(3 * k) + ' ' + y(3 * k);
        for (let q = 5 * k; q < x - 9 * k; q += 3 * k)
            played += 'L' + num(q) + ' ' + y(q);
    }
    const rest = x < w - 14 * k ? 'M' + num(x + 10 * k) + ' ' + num(h) + 'L' + num(w - 3 * k) + ' ' + num(h) : '';
    return { played: played, rest: rest, hx: x - 2.5 * k };
}

// Una línea de `cava` en modo ascii ("v;v;v;") a `n` niveles de 0 a 1; null si no son `n`.
function parseCava(line, n) {
    const parts = line.trim().split(';');
    if (parts[parts.length - 1] === '')
        parts.pop();
    if (parts.length !== n || parts.some(p => p === '' || isNaN(p)))
        return null;
    return parts.map(p => clamp(Number(p) / 1000, 0, 1));
}

function cavaConfig(n) {
    return '[general]\nbars = ' + n + '\nframerate = 60\n\n' +
        '[output]\nmethod = raw\nraw_target = /dev/stdout\ndata_format = ascii\nascii_max_range = 1000\n';
}

// `state` es el nombre de MprisLoopState: 'None', 'Playlist' o 'Track'.
function loopIcon(state) {
    return state === 'Track' ? 'repeat_one' : 'repeat';
}

// El botón Repetir rota: nada, la lista, la pista.
function nextLoop(state) {
    return state === 'None' ? 'Playlist' : state === 'Playlist' ? 'Track' : 'None';
}

// Los niveles de `cava`; sin él (null), los de `lvl()` del prototipo.
function vizLevels(cava, t, playing, n) {
    return cava !== null ? cava : Array.from({ length: n }, (_, i) => B.lvl(i, n, t, playing));
}
