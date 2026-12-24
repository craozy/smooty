.pragma library

// Lógica de la barra de islas, sacada del prototipo.

// Clave → [selector del prototipo, archivo].
var MO = {
    run: ['#p-run', 'Run.qml'],
    tags: ['#tags', 'Tags.qml'],
    title: ['#title', 'Title.qml'],
    clock: ['#p-clock', 'Clock.qml'],
    mus: ['#mus', 'Music.qml'],
    sys: ['#p-sys', 'Sys.qml'],
    wea: ['#p-wea', 'Weather.qml'],
    tray: ['#p-tray', 'Tray.qml'],
    lang: ['#p-lang', 'Lang.qml'],
    ctl: ['#p-ctl', 'Status.qml'],
    bell: ['#p-bell', 'Bell.qml'],
    set: ['#p-set', 'SettingsBtn.qml'],
    pow: ['#p-pow', 'Power.qml']
};

// Clave → [nombre, ícono], como `MO` del prototipo: lo que muestra el editor de la barra.
var LABEL = {
    run: ['Launcher', 'apps'],
    tags: ['Espacios', 'workspaces'],
    title: ['Título de ventana', 'title'],
    clock: ['Fecha y hora', 'schedule'],
    mus: ['Música', 'music_note'],
    sys: ['Uso del sistema', 'memory'],
    wea: ['Clima', 'partly_cloudy_day'],
    tray: ['Bandeja', 'widgets'],
    lang: ['Idioma del teclado', 'keyboard'],
    ctl: ['Red, volumen y batería', 'wifi'],
    bell: ['Notificaciones', 'notifications'],
    set: ['Ajustes', 'tune'],
    pow: ['Apagar', 'power_settings_new']
};

// Isla → panel que abre, como el `data-open` del prototipo.
var OPEN = { run: 'run', clock: 'dash', sys: 'dash', mus: 'music', ctl: 'ctl', bell: 'notes', pow: 'pow' };

var ZONES = ['izq', 'cen', 'der'];

// Si no entra todo, se esconde en este orden.
var FIT = ['#title', '#song', '#p-wea', '#p-lang', '#p-tray', '#p-sys', '#volp', '#cdate', '#mus', '#p-run'];

var M3 = ['enero', 'febrero', 'marzo', 'abril', 'mayo', 'junio', 'julio', 'agosto', 'septiembre', 'octubre', 'noviembre', 'diciembre'];
var DD = ['domingo', 'lunes', 'martes', 'miércoles', 'jueves', 'viernes', 'sábado'];

// Tamaño óptico de la fuente de íconos según el tamaño en px, como el
// `font-optical-sizing` de Chrome; el eje `opsz` va de 20 a 48.
function opsz(px) {
    return Math.max(20, Math.min(48, px));
}

function file(key) {
    return MO[key] ? MO[key][1] : '';
}

// En qué zona está la isla `key`: 0, 1 o 2 según ZONES; -1 si no está en la barra.
function zoneIndex(mods, key) {
    return ZONES.findIndex(z => (mods[z] || []).indexOf(key) >= 0);
}

// La máscara cubre toda la pantalla solo con un panel de verdad abierto, así el clic afuera
// lo cierra. Los de paso (OSD, aviso) no cuentan: `current` es solo el panel de verdad.
function fullMask(current) {
    return current !== '';
}

function two(n) {
    return (n < 10 ? '0' : '') + n;
}

// Minutos y segundos, como `mmss` del prototipo.
function mmss(s) {
    const t = Math.max(0, s);
    return Math.floor(t / 60) + ':' + two(Math.floor(t % 60));
}

// Fecha y hora como las escribe `es-AR`. `date` y `day` (sin el mes, para Insignia) quedan
// vacías si `fecha` está apagada.
function clock(d, c) {
    let h = d.getHours(), suf = '';
    if (c.formato === '12') {
        suf = h < 12 ? ' a. m.' : ' p. m.';
        h = h % 12 || 12;
    }
    const time = two(h) + ':' + two(d.getMinutes()) + (c.segundos === 'si' ? ':' + two(d.getSeconds()) : '') + suf;
    const day = c.fecha === 'si' ? DD[d.getDay()].slice(0, 3) + ' ' + d.getDate() : '';
    const date = day && day + ' ' + M3[d.getMonth()].slice(0, 3);
    return { date: date, day: day, time: time };
}

// Milisegundos hasta el próximo segundo, o minuto si no se ven los segundos.
function nextTick(d, seconds) {
    const ms = d.getMilliseconds();
    return seconds ? 1000 - ms : 60000 - d.getSeconds() * 1000 - ms;
}

function clamp(v, a, b) {
    return Math.min(b, Math.max(a, v));
}

// Alto de la barra `i` de `n` del ecualizador en el instante `t` (ms).
function lvl(i, n, t, playing) {
    const b = Math.pow(Math.max(0, Math.sin(t / 240)), 6);
    return playing ? clamp((.35 + .3 * Math.sin(t / 310 + i * 1.7) + .22 * Math.sin(t / 170 + i * 2.9) + b * .35) * (1 - i / n * .45), .06, 1) : .05;
}

// Valor de una curva de `easeCurve` en `p` (de 0 a 1), como `linear()` de CSS.
function sample(points, p) {
    const n = points.length - 1, q = clamp(p, 0, 1) * n, i = Math.min(n - 1, Math.floor(q));
    return points[i] + (points[i + 1] - points[i]) * (q - i);
}

function volPercent(volume) {
    return Math.round(volume * 100);
}

function volIcon(percent, muted) {
    return muted || percent === 0 ? 'volume_off' : percent < 40 ? 'volume_down' : 'volume_up';
}

function volText(percent) {
    return percent + ' %';
}

// Estilo de un módulo: `v` si está en `list`; si no, el de fábrica (el primero).
function styleOf(list, v) {
    return list.indexOf(v) >= 0 ? v : list[0];
}

// Punto de un espacio según el estilo: opacidad y clave de color de Theme.
function dot(occupied, active, look) {
    if (look === 'numeros')
        return active ? { opacity: 1, color: 'onpri' } : { opacity: occupied ? 1 : .45, color: 'on' };
    // En Rastro no hay forma: el activo es un punto del color primario.
    if (look === 'rastro' && active)
        return { opacity: 1, color: 'pri' };
    return { opacity: active ? 0 : occupied ? 1 : .45, color: occupied ? 'on' : 'dim' };
}

// Cuánto se estira el espacio `i` con la marca en `x` (en espacios): 1 justo debajo, 0 a un espacio o más.
function stretch(i, x) {
    return clamp(1 - Math.abs(i - x), 0, 1);
}

// Píldora de un espacio estirado `a`, como `.tg[data-s=pildoras]` del prototipo: ancho del
// espacio y de la píldora en em, y opacidad.
function tagPill(a, occupied) {
    const o = occupied ? 1 : .4;
    return { box: 1.15 + 1.6 * a, w: .5 + 1.6 * a, opacity: o + (1 - o) * a };
}

// Línea de Rastro con la marca en `x` (espacios) a `v` espacios por segundo, con espacios de
// `bw` px: medio espacio quieta, se estira con la velocidad. Devuelve {x, w} en px.
function trail(x, v, bw) {
    const w = bw * .5 + Math.min(bw * 1.3, Math.abs(v) * bw * .16);
    return { x: x * bw + (bw - w) / 2, w: w };
}

// Márgenes del reloj [izquierda, derecha] en em según el estilo y si se ve la fecha.
function clockPads(look, date) {
    if (look === 'pildora')
        return [date ? .85 : .3, .3];
    if (look === 'insignia')
        return [.85, date ? .45 : .85];
    return [.85, .85];
}

// Ubica las islas como la grilla `1fr auto 1fr` del prototipo.
// `zones`: {izq, cen, der}, cada una con [{sel, w, min, cede, g}]; `min` < `w` si la isla se achica.
// Las que `cede` (la bandeja plegada abierta, que crece de paso) se achican antes que las demás.
// `g` es el grupo de la isla (-1 o sin `g`: ninguno): pegada a la anterior del mismo grupo, sale
// con `join` y a `gj` de ella (de fábrica, `gi`).
// `gz`: separación entre zonas; `gi`: entre islas. Devuelve [{sel, x, w, join}] en orden.
function place(zones, W, gz, gi, gj) {
    const pegada = (a, i) => i > 0 && a[i].g >= 0 && a[i].g === a[i - 1].g;
    const gap = (a, i) => i === 0 ? 0 : pegada(a, i) ? (gj === undefined ? gi : gj) : gi;
    const total = a => a.reduce((s, e, i) => s + e.w + gap(a, i), 0);
    const C = total(zones.cen), side = Math.max(0, (W - 2 * gz - C) / 2), out = [];
    function lay(items, start, avail, end) {
        let excess = total(items) - avail;
        const ws = items.map(e => e.w);
        for (const first of [true, false]) {
            items.forEach((e, i) => {
                if (!!e.cede !== first)
                    return;
                const cut = Math.max(0, Math.min(excess, e.w - e.min));
                excess -= cut;
                ws[i] -= cut;
            });
        }
        const used = ws.reduce((s, w, i) => s + w + gap(items, i), 0);
        let x = end ? start + avail - used : start;
        items.forEach((e, i) => {
            x += gap(items, i);
            const o = { sel: e.sel, x: x, w: ws[i] };
            if (pegada(items, i))
                o.join = true;
            out.push(o);
            x += ws[i];
        });
    }
    lay(zones.izq, 0, side, false);
    lay(zones.cen, side + gz, Math.min(C, Math.max(0, W - 2 * gz)), false);
    lay(zones.der, W - side, side, true);
    return out;
}

// La condición de `fit()` del prototipo: islas encimadas, fuera de la barra o un título muy angosto.
// Las pegadas a la anterior (`join`) pueden estar a menos de 2 px.
function bad(placed, W) {
    const a = placed.filter(e => e.w > 0), T = a.find(e => e.sel === '#title');
    return a.some((e, i) => i && e.x < a[i - 1].x + a[i - 1].w + (e.join ? -1 : 2)) ||
        a.length > 0 && (a[0].x < 0 || a[a.length - 1].x + a[a.length - 1].w > W + 1) ||
        !!T && T.w < 64;
}

// Esconde en el orden de FIT hasta que todo entre. Cada isla puede tener `parts`:
// {selector: ancho que suma}, y `g`, su grupo (ver `place`). Devuelve {hidden, x, w} con lo
// que queda a la vista.
function fit(zones, W, gz, gi, gj) {
    const hidden = [];
    const present = s => ZONES.some(z => zones[z].some(e => e.sel === s || (e.parts && s in e.parts)));
    function current() {
        const z = {};
        for (const k of ZONES) {
            z[k] = zones[k].filter(e => hidden.indexOf(e.sel) < 0).map(e => {
                let cut = 0;
                for (const p in e.parts || {}) {
                    if (hidden.indexOf(p) >= 0)
                        cut += e.parts[p];
                }
                return { sel: e.sel, w: e.w - cut, min: Math.min(e.min, e.w - cut), cede: !!e.cede, g: e.g };
            });
        }
        const placed = place(z, W, gz, gi, gj);
        if (!bad(placed, W))
            return placed;
        // Lo que cede se cierra antes de esconder algo: en el centro, así le devuelve el lugar a
        // los costados.
        for (const k of ZONES)
            z[k] = z[k].map(e => e.cede ? Object.assign({}, e, { w: e.min }) : e);
        return place(z, W, gz, gi, gj);
    }
    let placed = current();
    for (const s of FIT) {
        if (!bad(placed, W))
            break;
        if (present(s)) {
            hidden.push(s);
            placed = current();
        }
    }
    const x = {}, w = {};
    for (const e of placed) {
        x[e.sel] = e.x;
        w[e.sel] = e.w;
    }
    return { hidden: hidden, x: x, w: w };
}

// Las islas compartidas a la vista, como `isl()` y `joinUI()` del prototipo: en cada zona, los
// tramos de módulos visibles (los que tienen lugar en `lay`, de `fit()`) de un mismo grupo; los
// escondidos no cortan el tramo. `grupos` ya normalizados. Devuelve `runs` [{keys, x, w, w0}]
// (lo que cubre cada fondo, y `w0`, el ancho del primero, de donde crece uno nuevo), `edge`
// {clave: 'solo'|'first'|'middle'|'last'} de los agrupados a la vista, y `grouped`, las claves
// agrupadas (las que no tienen fondo propio).
function shared(mods, grupos, lay) {
    const de = new Map(), runs = [], edge = {}, grouped = [];
    grupos.forEach((g, i) => g.forEach(k => {
        de.set(k, i);
        grouped.push(k);
    }));
    for (const z of ZONES) {
        let r = null;
        for (const k of mods[z] || []) {
            const sel = MO[k] ? MO[k][0] : '';
            if (lay.x[sel] === undefined)
                continue;
            const g = de.has(k) ? de.get(k) : -1;
            if (g < 0) {
                r = null;
                continue;
            }
            const fin = lay.x[sel] + lay.w[sel];
            if (r && r.g === g) {
                r.keys.push(k);
                r.w = fin - r.x;
            } else {
                r = { g: g, keys: [k], x: lay.x[sel], w: lay.w[sel], w0: lay.w[sel] };
                runs.push(r);
            }
        }
    }
    for (const r of runs) {
        r.keys.forEach((k, i) => edge[k] = r.keys.length === 1 ? 'solo' : i === 0 ? 'first' : i === r.keys.length - 1 ? 'last' : 'middle');
        delete r.g;
    }
    return { runs: runs, edge: edge, grouped: grouped };
}

// Qué hace un clic en un ícono de la bandeja: 'menu', 'activar' o nada ('').
// El derecho abre el menú; el izquierdo activa, salvo que el ícono solo tenga menú.
function trayAction(right, onlyMenu, hasMenu) {
    if (right || onlyMenu)
        return hasMenu ? 'menu' : '';
    return 'activar';
}

// Lo que define cómo se ve cada módulo: [estilo, opciones que cambian su ancho].
var LOOKS = {
    run: ['lanzador'],
    tags: ['tags', 'espacios'],
    title: ['titulo'],
    clock: ['reloj', 'fecha', 'segundos', 'formato'],
    mus: ['musica', 'cancion'],
    sys: ['sistema'],
    wea: ['clima'],
    tray: ['bandeja'],
    lang: ['idioma'],
    ctl: ['estado', 'volnum', 'bateria'],
    bell: ['avisos'],
    set: ['ajustes'],
    pow: ['apagar']
};

// Los valores de `LOOKS` en la config `c`, por módulo.
function looks(c) {
    const out = {};
    for (const k in MO)
        out[k] = LOOKS[k].map(key => c[key]);
    return out;
}

// Los módulos que cambiaron entre dos `looks()`, en el orden de `MO`: con `pop` si cambió el
// estilo (como `bar(true, pop)` del prototipo); si fue una opción, solo se acomoda.
function restyled(a, b) {
    const out = [];
    for (const k in MO) {
        if (JSON.stringify(a[k]) !== JSON.stringify(b[k]))
            out.push({ key: k, pop: a[k][0] !== b[k][0] });
    }
    return out;
}

// El pop de la isla que cambió de estilo con el avance `a` del resorte: de .72 y .35 de
// opacidad a entera.
function pop(a) {
    return { scale: .72 + .28 * a, opacity: clamp(.35 + .65 * a, 0, 1) };
}
