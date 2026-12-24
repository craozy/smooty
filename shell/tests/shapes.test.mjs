import test from 'node:test';
import assert from 'node:assert/strict';
import { load } from './run.mjs';

const F = load(new URL('../core/shapes.js', import.meta.url));

test('eight_shapes_of_96_radii', () => {
    assert.equal(F.N, 96);
    assert.equal(F.SH.length, 8);
    for (const s of F.SH) {
        assert.equal(s.length, 96);
        assert.ok(s.every(r => Number.isFinite(r) && r > 0 && r < 1.1));
    }
});

test('path_draws_a_closed_svg_path', () => {
    const d = F.path(F.SH[7], 50);
    assert.ok(d.startsWith('M50.00 2.50L'), d.slice(0, 30));
    assert.ok(d.endsWith('Z'));
    assert.equal(d.split('L').length, 96);
    assert.equal(F.path(F.SH[7]), d);
    assert.ok(F.path(F.SH[7], 10).startsWith('M10.00 0.50L'));
});

test('lerp_blends_point_by_point', () => {
    const m = F.lerp(F.SH[0], F.SH[1], 0.5);
    assert.equal(m.length, 96);
    assert.ok(Math.abs(m[0] - (F.SH[0][0] + F.SH[1][0]) / 2) < 1e-12);
});
