import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const W = load(new URL('../panels/weather.js', import.meta.url));

// Tres días en una ciudad que está tres horas atrás de Greenwich. La temperatura de cada hora es
// la hora; el segundo día llueve de 14 a 20.
const hours = [];
for (let i = 0; i < 72; i++) {
    const llueve = i >= 24 + 14 && i < 24 + 20;
    hours.push({ temp: i % 24, icon: llueve ? 'rainy' : 'cloud', rain: llueve ? 80 : 5 });
}
const day = (date, max, min, more) => ({
    date, icon: 'cloud', desc: 'Nublado', max, min, rain: 0, humidity: 60, wind: 10, uv: 7, sunrise: '06:04', sunset: '19:52', ...more
});
const w = {
    city: ' Tucumán ', temp: 17, max: 30, min: 10, icon: 'partly_cloudy_day', desc: 'Algo nublado', feels: 19, humidity: 58, wind: 12, offset: -10800,
    hours, days: [day('2026-12-24', 30, 10), day('2026-12-25', 25, 15, { icon: 'rainy', desc: 'Lluvia', rain: 80, uv: null }), day('2026-12-26', 20, 0)]
};
// Las 16:35 de allá.
const now = new Date('2026-12-24T19:35:00Z');
const view = (o, sel, formato, at) => plain(W.view({ ...w, ...o }, at || now, sel || 0, formato || '24'));

test('today_uses_the_time_of_the_city', () => {
    const v = view();
    assert.equal(v.start, 16);
    assert.deepEqual([v.icon, v.temp, v.desc, v.title], ['partly_cloudy_day', '17°', 'Algo nublado', 'Tucumán']);
    assert.deepEqual(v.lines, ['Sensación 19°', 'Máx 30° · mín 10°']);
    assert.equal(v.hoursTitle, 'Próximas 24 horas');
    assert.deepEqual(v.columns.map(c => c.hour), ['Ahora', '19:00', '22:00', '01:00', '04:00', '07:00', '10:00', '13:00']);
    // La primera es la de ahora, no la de la hora en punto.
    assert.deepEqual(v.columns[0], { temp: '17°', icon: 'partly_cloudy_day', rain: '5 %', hour: 'Ahora' });
    assert.equal(v.columns[1].temp, '19°');
    assert.deepEqual(v.stats.map(s => s.slice(1)), [['Humedad', '58 %'], ['Viento', '12 km/h'], ['Índice UV', '7 alto'], ['Atardecer', '19:52']]);
});

test('another_day_shows_its_own', () => {
    const v = view({}, 1);
    assert.equal(v.start, 24);
    assert.deepEqual([v.icon, v.temp, v.desc, v.title], ['rainy', '25°', 'Lluvia', 'Mañana']);
    assert.deepEqual(v.lines, ['25 de diciembre', 'Mín 15°']);
    assert.equal(v.hoursTitle, 'Mañana, hora por hora');
    assert.equal(v.columns[0].hour, '00:00');
    assert.equal(v.columns[7].hour, '21:00');
    assert.deepEqual(v.stats.map(s => s[2]), ['60 %', '10 km/h', '–', '06:04']);
    assert.equal(view({}, 2).title, 'Sábado');
    // Un día que ya no está: el último.
    assert.equal(view({}, 9).sel, 2);
});

test('days_share_one_scale', () => {
    const d = view().days;
    assert.deepEqual(d.map(q => q.name), ['Hoy', 'Mañana', 'Sábado']);
    assert.deepEqual(d.map(q => [q.from, q.to]), [[1 / 3, 1], [.5, 25 / 30], [0, 20 / 30]]);
    assert.deepEqual(d.map(q => q.now), [17 / 30, -1, -1]);
    assert.deepEqual(d.map(q => q.rain), ['', '80 %', '']);
});

test('old_data_skips_the_days_that_passed', () => {
    const v = view({}, 0, '24', new Date('2026-12-25T15:00:00Z'));
    assert.equal(v.start, 36);
    assert.deepEqual(v.days.map(q => q.name), ['Hoy', 'Mañana']);
    assert.equal(v.lines[1], 'Máx 25° · mín 15°');
    // Todavía más viejos: lo último que hay, sin romperse.
    const u = view({}, 0, '24', new Date('2027-02-01T00:00:00Z'));
    assert.equal(u.days.length, 1);
    assert.equal(u.columns[1].hour, '');
    // El reloj de la máquina, atrasado.
    assert.equal(view({}, 0, '24', new Date('2026-12-01T00:00:00Z')).start, 0);
});

test('without_forecast_there_is_nothing', () => {
    assert.equal(W.view(null, now, 0, '24'), null);
    // Un núcleo viejo no lo manda.
    assert.equal(W.view({ city: 'x', temp: 1, max: 2, min: 0, icon: 'cloud', desc: 'Nublado' }, now, 0, '24'), null);
    assert.equal(view({ hours: [] }), null);
    assert.equal(view({ days: [] }), null);
    const v = view({ feels: null, humidity: null, wind: null });
    assert.equal(v.lines[0], '');
    assert.deepEqual(v.stats.slice(0, 2).map(s => s[2]), ['–', '–']);
});

test('next_sun', () => {
    const sun = at => view({}, 0, '24', new Date(at)).stats[3].slice(1);
    assert.deepEqual(sun('2026-12-24T06:00:00Z'), ['Amanecer', '06:04']);
    assert.deepEqual(sun('2026-12-24T09:04:00Z'), ['Atardecer', '19:52']);
    // De noche, el de mañana.
    const days = [w.days[0], { ...w.days[1], sunrise: '06:05' }];
    assert.deepEqual(view({ days }, 0, '24', new Date('2026-12-24T23:30:00Z')).stats[3].slice(1), ['Amanecer', '06:05']);
    const none = [{ ...w.days[0], sunrise: '', sunset: '' }];
    assert.equal(view({ days: none }).stats[3][2], '–');
});

test('twelve_hour_clock', () => {
    const v = view({}, 0, '12');
    assert.deepEqual(v.columns.map(c => c.hour).slice(0, 4), ['Ahora', '7 p. m.', '10 p. m.', '1 a. m.']);
    assert.equal(v.stats[3][2], '7:52 p. m.');
    assert.equal(W.hour(24, '12'), '12 a. m.');
    assert.equal(W.hour(12, '12'), '12 p. m.');
    assert.equal(W.clock('00:10', '12'), '12:10 a. m.');
});

test('rain_notice', () => {
    const list = (from, to, icon) => Array.from({ length: 48 }, (_, i) => ({ temp: 1, icon: icon || 'rainy', rain: i >= from && i < to ? 60 : 5 }));
    const n = (h, start, today) => W.notice(h, start, today, '24');
    assert.equal(n(list(18, 20), 16, true), 'Lluvia probable desde las 18:00');
    assert.equal(n(list(30, 40), 16, true), 'Lluvia probable desde las 06:00 de mañana');
    assert.equal(n(list(10, 20), 16, true), 'Lluvia probable ahora');
    assert.equal(n(list(45, 48), 16, true), 'Sin lluvia en las próximas 24 horas');
    assert.equal(n(list(31, 35), 24, false), 'Lluvia probable de 07:00 a 11:00');
    assert.equal(n(list(31, 48), 24, false), 'Lluvia probable desde las 07:00');
    assert.equal(n(list(24, 48), 24, false), 'Lluvia probable todo el día');
    assert.equal(n(list(0, 0), 24, false), 'Sin lluvia');
    assert.equal(n(list(18, 20, 'weather_snowy'), 16, true), 'Nieve probable desde las 18:00');
    // Algo de probabilidad no es "sin lluvia".
    assert.equal(n([{ rain: 40, icon: 'cloud' }], 0, true), 'Poca probabilidad de lluvia: 40 %');
    // Sin ese dato no se promete nada.
    assert.equal(n([{ rain: null, icon: 'cloud' }], 0, true), '');
});

test('uv_scale', () => {
    assert.deepEqual([0, 3, 6, 8, 11].map(u => W.uvText(u)), ['0 bajo', '3 medio', '6 alto', '8 muy alto', '11 extremo']);
});

test('curve_goes_edge_to_edge', () => {
    const c = plain(W.curve(hours, 0, 240, 100, 20, 10));
    assert.match(c.line, /^M0\.00 90\.00C/);
    assert.match(c.line, /240\.00 [\d.]+$/);
    assert.match(c.area, /L240\.00 100\.00L0 100\.00Z$/);
    assert.equal(c.y.length, 8);
    // Más calor, más arriba; siempre dentro del cuadro.
    c.y.forEach((y, i) => assert.ok(y >= 20 && y <= 90 && (i === 0 || y < c.y[i - 1]), String(y)));
    // Una sola hora, o ninguna.
    assert.ok(!/NaN|Infinity/.test(W.curve(hours.slice(0, 1), 0, 240, 100, 20, 10).line));
    assert.deepEqual(plain(W.curve([], 0, 240, 100, 20, 10)), { line: '', area: '', y: [] });
});

test('shapes', () => {
    assert.equal(W.shape('clear_day'), 3);
    assert.equal(W.shape('partly_cloudy_day'), 6);
    assert.equal(W.shape('toString'), 6);
});
