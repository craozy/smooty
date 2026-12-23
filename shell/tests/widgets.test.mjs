import test from 'node:test';
import assert from 'node:assert/strict';
import { load, plain } from './run.mjs';

const W = load(new URL('../widgets/widgets.js', import.meta.url));

const near = (a, b, msg) => assert.ok(Math.abs(a - b) < 1e-9, `${msg}: ${a} != ${b}`);

test('slider_parts', () => {
    const m = W.sliderParts(50, 400, 16);
    near(m.fill, 192, 'fill');
    near(m.rest, 192, 'rest');
    near(m.handle, 197.6, 'handle');
    const z = W.sliderParts(0, 400, 16);
    near(z.fill, 0, 'fill en 0');
    near(z.rest, 389.6, 'rest en 0');
    near(z.handle, 0, 'handle en 0');
    near(W.sliderParts(100, 400, 16).rest, 0, 'rest en 100');
});

test('slider_value_is_the_inverse_of_the_handle', () => {
    // El centro de la manija cae en el valor.
    for (const p of [0, 25, 50, 100])
        near(W.sliderValue(W.sliderParts(p, 400, 16).handle + .15 * 16, 400, 16), p, `p ${p}`);
    assert.equal(W.sliderValue(-50, 400, 16), 0);
    assert.equal(W.sliderValue(900, 400, 16), 100);
});

test('icon_low_under_12', () => {
    assert.equal(W.iconLow(11.9), true);
    assert.equal(W.iconLow(12), false);
});

test('calendar_december_2026', () => {
    const c = plain(W.calendar(new Date(2026, 11, 23)));
    assert.equal(c.length, 35);
    assert.deepEqual(c[0], { n: 30, kind: 'o' });
    assert.deepEqual(c[1], { n: 1, kind: '' });
    assert.deepEqual(c[23], { n: 23, kind: 'h' });
    assert.deepEqual(c[34], { n: 3, kind: 'o' });
    assert.equal(c.filter(x => x.kind === 'h').length, 1);
});

test('calendar_month_starting_on_monday_has_no_leading_days', () => {
    // Junio de 2026 empieza un lunes: 30 días, 5 semanas.
    const c = plain(W.calendar(new Date(2026, 5, 1)));
    assert.equal(c.length, 35);
    assert.deepEqual(c[0], { n: 1, kind: 'h' });
    assert.deepEqual(c[30], { n: 1, kind: 'o' });
});

test('oklch_red', () => {
    assert.equal(W.oklch(0.627955, 0.257683, 29.2339), '#ff0000');
    assert.equal(W.oklch(1, 0, 0), '#ffffff');
    assert.equal(W.oklch(0, 0, 0), '#000000');
    // Fuera de sRGB se recorta, sin NaN.
    assert.match(W.oklch(.5, .4, 140), /^#[0-9a-f]{6}$/);
});

test('cover_spec_is_stable', () => {
    const a = plain(W.coverSpec('Bohemian Rhapsody'));
    assert.deepEqual(plain(W.coverSpec('Bohemian Rhapsody')), a);
    let hash = 0;
    for (let k = 0; k < 'Bohemian Rhapsody'.length; k++)
        hash = (hash * 31 + 'Bohemian Rhapsody'.charCodeAt(k)) >>> 0;
    const i = hash % 8;
    assert.deepEqual(a, { h: hash % 360, a: (i * 3 + 1) % 8, b: (i + 3) % 8 });
    for (const s of ['', 'x', 'Ña ña', 'una canción muy larga '.repeat(20)]) {
        const c = W.coverSpec(s);
        assert.ok(c.h >= 0 && c.h < 360 && Number.isInteger(c.h), s);
        assert.ok(c.a >= 0 && c.a < 8 && c.b >= 0 && c.b < 8, s);
    }
});

test('gauge_sweep', () => {
    near(W.gaugeSweep(52), 187.2, '52');
    assert.equal(W.gaugeSweep(null), 0);
    assert.equal(W.gaugeSweep(undefined), 0);
    assert.equal(W.gaugeSweep(150), 360);
    assert.equal(W.gaugeSweep(-5), 0);
});

test('seg_layout_wraps_and_grows_each_line', () => {
    // Entran en una fila: cada uno crece lo mismo.
    assert.deepEqual(plain(W.segLayout([50, 70], 200, 4)), {
        items: [{ x: 0, line: 0, w: 88 }, { x: 92, line: 0, w: 108 }], lines: 1
    });
    // No entran: el tercero baja y llena su fila.
    assert.deepEqual(plain(W.segLayout([60, 60, 60], 130, 4)), {
        items: [{ x: 0, line: 0, w: 63 }, { x: 67, line: 0, w: 63 }, { x: 0, line: 1, w: 130 }], lines: 2
    });
    // Uno más ancho que todo queda solo y no se achica.
    assert.deepEqual(plain(W.segLayout([300], 100, 4)), { items: [{ x: 0, line: 0, w: 300 }], lines: 1 });
    assert.deepEqual(plain(W.segLayout([], 100, 4)), { items: [], lines: 0 });
});

test('seg_layout_keeps_its_natural_width_on_one_line', () => {
    // Con números fraccionarios la suma en otro orden se pasa por un ulp (1 + 3.2 + 127.14 da
    // 131.34 y 1 + 127.14 + 3.2, 131.33999999999997): igual tiene que entrar.
    for (const [ws, gap] of [[[1, 127.14], 3.2], [[1.37, 3.65], 3.2], [[1.37, 8.42], 3.2]]) {
        const W0 = ws.reduce((s, w) => s + w, 0) + gap * (ws.length - 1);
        assert.equal(W.segLayout(ws, W0, gap).lines, 1, JSON.stringify(ws));
    }
    // Lo que de verdad no entra sigue bajando.
    assert.equal(W.segLayout([50, 50], 100, 4).lines, 2);
});
