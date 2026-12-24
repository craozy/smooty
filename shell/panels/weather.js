.pragma library
.import "../bar/bar.js" as B
.import "../i18n/i18n.js" as I
.import "dash.js" as D

// Lo que muestra el panel del tiempo. `w` es el evento `weather` del núcleo; `t` traduce (I18n.t);
// sin él, español. Las horas son las de la ciudad, no las de esta máquina.

var HOUR = 3600 * 1000;
// Desde qué probabilidad se avisa la lluvia, y hasta cuál se da por seco; en %.
var LIKELY = 50;
var DRY = 10;
// Qué forma va detrás de cada ícono (de `shapes.js`); los demás, la 6.
var SHAPE = { clear_day: 3, clear_night: 3, thunderstorm: 0, rainy: 5, weather_snowy: 2, cloud: 1, foggy: 1 };

function shape(icon) {
    return Object.prototype.hasOwnProperty.call(SHAPE, icon) ? SHAPE[icon] : 6;
}

function cap(s) {
    return s === '' ? '' : s[0].toUpperCase() + s.slice(1);
}

// Las 0 de `2026-12-24`, como si allá fuera Greenwich.
function midnight(date) {
    const p = date.split('-').map(Number);
    return Date.UTC(p[0], p[1] - 1, p[2]);
}

// Una hora en punto: `16:00` o `4 p. m.`
function hour(h, formato, t) {
    const n = (h % 24 + 24) % 24;
    if (formato !== '12')
        return B.two(n) + ':00';
    const tr = t || I.es;
    return (n % 12 || 12) + ' ' + tr(n < 12 ? 'a. m.' : 'p. m.');
}

// `19:52` en el formato elegido; una raya si no se sabe.
function clock(hhmm, formato, t) {
    if (!hhmm)
        return '–';
    if (formato !== '12')
        return hhmm;
    const p = hhmm.split(':'), h = Number(p[0]), tr = t || I.es;
    return (h % 12 || 12) + ':' + p[1] + ' ' + tr(h < 12 ? 'a. m.' : 'p. m.');
}

// La temperatura en `h`, que puede caer entre dos horas; en las puntas, la última que hay.
function tempAt(hours, h) {
    const x = B.clamp(h, 0, hours.length - 1), i = Math.min(hours.length - 2, Math.floor(x));
    return i < 0 ? hours[0].temp : hours[i].temp + (hours[i + 1].temp - hours[i].temp) * (x - i);
}

// Las 24 horas desde `start` en un cuadro de W × H: {line, area, y}. `y` son las alturas de las
// ocho columnas, de a tres horas. La curva va de borde a borde, una hora y media de más por lado.
function curve(hours, start, W, H, top, bottom) {
    if (hours.length === 0 || W <= 0)
        return { line: '', area: '', y: [] };
    const off = [-1.5];
    for (let i = -1; i <= 22; i++)
        off.push(i);
    off.push(22.5);
    const T = off.map(o => tempAt(hours, start + o)), max = Math.max(...T), span = Math.max(4, max - Math.min(...T));
    const Y = v => top + (max - v) / span * (H - top - bottom), f = n => n.toFixed(2);
    const p = off.map((o, i) => [(o + 1.5) / 24 * W, Y(T[i])]);
    // Una curva suave que pasa por todos los puntos.
    const ctl = (a, b, k) => k * (b[1] - a[1]) / (b[0] - a[0]);
    const slope = p.map((q, i) => ctl(p[Math.max(0, i - 1)], p[Math.min(p.length - 1, i + 1)], 1));
    let d = 'M' + f(p[0][0]) + ' ' + f(p[0][1]);
    for (let i = 1; i < p.length; i++) {
        const a = p[i - 1], b = p[i], s = (b[0] - a[0]) / 3;
        d += 'C' + [a[0] + s, a[1] + slope[i - 1] * s, b[0] - s, b[1] - slope[i] * s, b[0], b[1]].map(f).join(' ');
    }
    return { line: d, area: d + 'L' + f(W) + ' ' + f(H) + 'L0 ' + f(H) + 'Z', y: [0, 1, 2, 3, 4, 5, 6, 7].map(i => Y(tempAt(hours, start + 3 * i))) };
}

function rainText(p) {
    return p ? p + ' %' : '';
}

// Qué se espera de lluvia (o nieve) en las 24 horas desde `start`; vacío si no se sabe.
// Con `today`, `start` es ahora; si no, son las 0 de ese día.
function notice(hours, start, today, formato, t) {
    const tr = t || I.es, next = hours.slice(start, start + 24), rain = next.map(h => h.rain).filter(p => p !== null && p !== undefined);
    if (rain.length === 0)
        return '';
    const a = next.findIndex(h => h.rain >= LIKELY);
    if (a < 0) {
        const p = Math.max(...rain);
        if (p > DRY)
            return tr('Poca probabilidad de lluvia: {0} %', p);
        return today ? tr('Sin lluvia en las próximas 24 horas') : tr('Sin lluvia');
    }
    const what = next[a].icon === 'weather_snowy' ? tr('Nieve') : tr('Lluvia'), at = h => hour(start + h, formato, t);
    if (today) {
        if (a === 0)
            return tr('{0} probable ahora', what);
        const later = Math.floor((start + a) / 24) > Math.floor(start / 24);
        return later ? tr('{0} probable desde las {1} de mañana', what, at(a)) : tr('{0} probable desde las {1}', what, at(a));
    }
    let b = a;
    while (b < next.length && next[b].rain >= LIKELY)
        b++;
    if (b < next.length)
        return tr('{0} probable de {1} a {2}', what, at(a), at(b));
    return a === 0 ? tr('{0} probable todo el día', what) : tr('{0} probable desde las {1}', what, at(a));
}

function uvText(uv, t) {
    if (uv === null || uv === undefined)
        return '–';
    const tr = t || I.es;
    return uv + ' ' + (uv < 3 ? tr('bajo') : uv < 6 ? tr('medio') : uv < 8 ? tr('alto') : uv < 11 ? tr('muy alto') : tr('extremo'));
}

// Todo lo del panel, con el día `sel` elegido (0: hoy); null si no hay pronóstico.
// `now`: la hora de esta máquina.
function view(w, now, sel, formato, t) {
    if (!w || !w.days || !w.hours || w.days.length === 0 || w.hours.length === 0)
        return null;
    const tr = t || I.es, there = now.getTime() + w.offset * 1000, day0 = midnight(w.days[0].date);
    // La hora de ahora en `hours`. Si los datos quedaron viejos, se saltean los días que pasaron.
    const h0 = B.clamp(Math.floor((there - day0) / HOUR), 0, w.hours.length - 1);
    const first = Math.min(w.days.length - 1, Math.floor(h0 / 24)), days = w.days.slice(first);
    const s = B.clamp(sel, 0, days.length - 1), d = days[s], today = s === 0;
    const start = today ? h0 : (first + s) * 24, temp = w.temp + '°';
    const some = (v, unit) => v === null || v === undefined ? '–' : v + unit;
    const name = i => i === 0 ? tr('Hoy') : i === 1 ? tr('Mañana') : cap(tr(D.DD[new Date(midnight(days[i].date)).getUTCDay()]));

    // El próximo amanecer o atardecer; de otro día, su amanecer.
    const time = new Date(there).toISOString().slice(11, 16);
    let sun = ['Amanecer', d.sunrise];
    if (today && time >= d.sunrise && time < d.sunset)
        sun = ['Atardecer', d.sunset];
    else if (today && time >= d.sunset && days.length > 1)
        sun = ['Amanecer', days[1].sunrise];

    const lo = Math.min(...days.map(q => q.min)), hi = Math.max(...days.map(q => q.max)), span = Math.max(1, hi - lo);
    const date = new Date(midnight(d.date));
    const columns = [];
    for (let i = 0; i < 8; i++) {
        const q = w.hours[start + 3 * i], now_ = today && i === 0;
        columns.push(q ? {
            temp: now_ ? temp : Math.round(q.temp) + '°', icon: now_ ? w.icon : q.icon, rain: rainText(q.rain),
            hour: now_ ? cap(tr('ahora')) : hour(start + 3 * i, formato, t)
        } : { temp: '', icon: '', rain: '', hour: '' });
    }
    return {
        sel: s,
        start: start,
        icon: today ? w.icon : d.icon,
        temp: today ? temp : d.max + '°',
        desc: tr(today ? w.desc : d.desc),
        title: today ? w.city.trim() : name(s),
        lines: today ? [w.feels === null || w.feels === undefined ? '' : tr('Sensación {0}°', w.feels), cap(tr('máx {0}°', d.max)) + ' · ' + tr('mín {0}°', d.min)]
            : [tr('{0} de {1}', date.getUTCDate(), tr(D.M3[date.getUTCMonth()])), cap(tr('mín {0}°', d.min))],
        notice: notice(w.hours, start, today, formato, t),
        stats: [
            ['humidity_percentage', tr('Humedad'), some(today ? w.humidity : d.humidity, ' %')],
            ['air', tr('Viento'), some(today ? w.wind : d.wind, ' km/h')],
            ['sunny', tr('Índice UV'), uvText(d.uv, t)],
            ['wb_twilight', tr(sun[0]), clock(sun[1], formato, t)]
        ],
        hoursTitle: today ? tr('Próximas 24 horas') : tr('{0}, hora por hora', name(s)),
        columns: columns,
        // Dónde va cada barra entre la mínima y la máxima de todos los días, de 0 a 1.
        days: days.map((q, i) => ({
            name: name(i), icon: q.icon, rain: rainText(q.rain), min: q.min + '°', max: q.max + '°',
            from: (q.min - lo) / span, to: (q.max - lo) / span,
            now: i === 0 ? B.clamp((w.temp - lo) / span, 0, 1) : -1
        }))
    };
}
