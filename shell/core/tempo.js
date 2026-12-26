.pragma library
.import "../i18n/i18n.js" as I

// El temporizador y el Pomodoro, como `pLoad`, `pNext`, `tmA`, `tmEnd` y `tmParse` del prototipo.
// Una etapa del Pomodoro es {ph: 'foco'|'corto'|'largo', n: la concentración (de 1 a `ciclos`), run,
// tot y left (segundos)}; el temporizador, {run, tot, left, set (lo elegido, en segundos)}.

// Cuánto dura una etapa, en segundos.
function secs(ph, c) {
    return 60 * (ph === 'foco' ? c.foco : ph === 'corto' ? c.corto : c.largo);
}

// La etapa `ph` de la concentración `n`, en pausa y entera.
function load(ph, n, c) {
    const s = secs(ph, c);
    return { ph: ph, n: n, run: false, tot: s, left: s };
}

// La etapa que sigue, en pausa: después de la concentración, el descanso (el largo tras la
// última); después de un descanso, la concentración siguiente (tras el largo, la primera).
// `rest`: los minutos del descanso que empieza (0 si empieza una concentración).
function next(P, c) {
    if (P.ph === 'foco') {
        const lg = P.n >= c.ciclos;
        return { P: load(lg ? 'largo' : 'corto', P.n, c), rest: lg ? c.largo : c.corto };
    }
    return { P: load('foco', P.ph === 'largo' ? 1 : P.n + 1, c), rest: 0 };
}

function label(P, c, t) {
    const tr = t || I.es;
    return P.ph === 'foco' ? tr('Concentración {0} de {1}', P.n, c.ciclos) : tr(P.ph === 'corto' ? 'Descanso corto' : 'Descanso largo');
}

// Lo que viene después, debajo de los botones.
function after(P, c, t) {
    const tr = t || I.es;
    if (P.ph === 'foco')
        return P.n >= c.ciclos ? tr('Después: descanso largo de {0} min', c.largo) : tr('Después: descanso corto de {0} min', c.corto);
    return tr('Después: concentración {0} de {1}', P.ph === 'largo' ? 1 : P.n + 1, c.ciclos);
}

// Los puntos de los ciclos: 'on' los hechos, 'at' la concentración de ahora.
function dots(P, c) {
    return Array.from({ length: c.ciclos }, (_, i) => i < P.n - 1 || (i === P.n - 1 && P.ph !== 'foco') ? 'on' : i === P.n - 1 ? 'at' : '');
}

// Cuál se ve en la isla: 'P' (Pomodoro), 'T' (temporizador) o ''. Primero el que corre; si no, el
// que quedó en pausa a medias.
function active(P, T) {
    const corre = A => A.tot > 0 && A.run, empezado = A => A.tot > 0 && A.left < A.tot;
    if (corre(P))
        return 'P';
    if (corre(T))
        return 'T';
    return empezado(P) ? 'P' : empezado(T) ? 'T' : '';
}

// «5 minutos», «1 minuto y 30 segundos».
function durText(s, t) {
    const tr = t || I.es, m = Math.floor(s / 60), r = s % 60;
    const mm = m ? (m === 1 ? tr('1 minuto') : tr('{0} minutos', m)) : '';
    const ss = r ? (r === 1 ? tr('1 segundo') : tr('{0} segundos', r)) : '';
    return mm && ss ? tr('{0} y {1}', mm, ss) : mm || ss;
}

// El aviso al terminar: `kind` 'T' (el temporizador, de `set` segundos) o 'P' (la etapa `P` que
// terminó).
function ended(kind, P, c, t, set) {
    const tr = t || I.es;
    if (kind === 'T')
        return { summary: tr('Terminó el temporizador'), body: tr('Pasaron {0}', durText(set, t)) };
    if (P.ph === 'foco') {
        const m = next(P, c).rest;
        return { summary: tr('Terminó la concentración'), body: m === 1 ? tr('Tomate 1 minuto') : tr('Tomate {0} minutos', m) };
    }
    if (P.ph === 'largo')
        return { summary: tr('Terminó el descanso largo'), body: tr('Arrancá otra tanda cuando quieras') };
    return { summary: tr('Terminó el descanso'), body: tr('A concentrarse: {0} de {1}', P.n + 1, c.ciclos) };
}

// «7:30» o «45» (minutos); 0 si no se entiende. Hasta 999 minutos.
function parse(s) {
    const m = /^\s*(\d{1,3})(?:\s*:\s*(\d{1,2}))?\s*$/.exec(String(s));
    if (!m || Number(m[2] || 0) > 59)
        return 0;
    const v = Number(m[1]) * 60 + Number(m[2] || 0);
    return v > 0 && v <= 999 * 60 ? v : 0;
}

// El anillo ondulado del panel, en un cuadro de 100 × 100, hasta `p` (de 0 a 1) desde arriba y en
// sentido horario, como `WAV` del prototipo.
function wave(p) {
    const n = Math.round(Math.max(0, Math.min(1, p)) * 480);
    if (n === 0)
        return '';
    let d = '';
    for (let i = 0; i <= n; i++) {
        const a = i / 480 * Math.PI * 2, q = 43.5 + 1.3 * Math.sin(a * 18);
        d += (i ? 'L' : 'M') + (50 + q * Math.sin(a)).toFixed(2) + ' ' + (50 - q * Math.cos(a)).toFixed(2);
    }
    return d;
}
