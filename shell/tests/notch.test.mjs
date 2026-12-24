import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { load, plain } from './run.mjs';

const N = load(new URL('../notch/notch.js', import.meta.url));

// Los puntos de un path hecho con M, L y C.
const points = d => [...d.matchAll(/[MLC]([^MLCZ]+)/g)].flatMap(m => {
    const n = m[1].split(' ').map(Number);
    assert.ok(n.every(Number.isFinite), d);
    return n.flatMap((v, i) => i % 2 ? [] : [[v, n[i + 1]]]);
});

test('path_matches_the_prototype', () => {
    const html = readFileSync(new URL('../../docs/prototipo/notch-y-fondos.html', import.meta.url), 'utf8');
    const src = html.slice(html.indexOf('function npath('), html.indexOf('function nset('));
    const npath = new Function(src + 'return npath')();
    for (const [L, R] of [[false, false], [true, false], [false, true]]) {
        const a = points(N.path(280, 40, 10, 10, L, R)), b = points(npath(280, 40, 10, 10, L, R));
        assert.equal(a.length, b.length);
        a.forEach((p, i) => p.forEach((v, j) => assert.ok(Math.abs(v - b[i][j]) < .02, `${i}: ${p} != ${b[i]}`)));
    }
});

test('path_stays_in_its_box', () => {
    for (const [w, h, e, b] of [[280, 40, 10, 10], [280, 40, 20, 20], [280, 3, 20, 20], [8, 0, 10, 10], [700, 400, 17.6, 33.6]]) {
        for (const [L, R] of [[false, false], [true, false], [false, true]]) {
            for (const [x, y] of points(N.path(w, h, e, b, L, R))) {
                assert.ok(x >= -.01 && x <= w + 2 * e + .01, `x ${x}`);
                assert.ok(y >= -.01 && y <= h + (L || R ? e : 0) + .01, `y ${y} con h ${h}`);
            }
        }
    }
});

test('path_flush_side_has_no_outward_curve_on_top', () => {
    // El cuerpo empieza en x = e: contra el costado no hay nada antes.
    assert.ok(points(N.path(200, 40, 10, 10, true, false)).every(([x]) => x >= 10));
    assert.ok(points(N.path(200, 40, 10, 10, false, true)).every(([x]) => x <= 210));
});

test('radius_is_the_one_of_the_windows', () => {
    assert.equal(N.radius(16, 100, 40, 10), 10);
    // Sin saberlo, o con ventanas cuadradas, el de Redondez.
    assert.ok(Math.abs(N.radius(16, 100, 40, -1) - 17.6) < 1e-9);
    assert.ok(Math.abs(N.radius(16, 50, 40, 0) - 8.8) < 1e-9);
    // Nunca más que media barra.
    assert.equal(N.radius(16, 100, 30, 40), 15);
});

test('min_width_is_capped', () => {
    assert.equal(N.minWidth(16, 280, 1920), 280);
    assert.equal(N.minWidth(16, 280, 500), 190);
});

test('tabs_reach_the_sides', () => {
    const lay = { order: ['a', 'b', 'c', 'd', 'e'].map(sel => ({ sel })), x: { a: 0, b: 50, c: 400, d: 800, e: 900 }, w: { a: 40, b: 60, c: 100, d: 80, e: 84 } };
    const zone = s => ({ a: 0, b: 0, c: 1, d: 2, e: 2 })[s];
    assert.deepEqual(plain(N.tabs(lay, zone, 8, 1000, 5)), { left: [0, 123], right: [803, 1000] });
    assert.deepEqual(plain(N.tabs({ order: [] }, zone, 8, 1000, 5)), { left: null, right: null });
});
